//! Sikandar tray panel: lists dev servers by port and kills them in one click.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hotkey;
mod motion;
mod platform;
mod query;
mod state;
mod theme;
mod tray;
mod ui;
mod worker;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use eframe::egui;
use sikandar_core::EntryKey;

use platform::{Backdrop, PhysicalRect, Window};
use state::{KillStep, State};
use theme::{metrics, Appearance, Palette};
use ui::Action;
use worker::{Command, Update, Worker};

/// Events from the tray, its menu and the global hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    /// Tray left-click (with the icon rectangle) or hotkey (without).
    Toggle(Option<PhysicalRect>),
    /// Menu: Open.
    Show,
    /// Sikandar was launched, or launched again, such as from a shortcut.
    Launch,
    /// Menu: Show system processes.
    ToggleSystem,
    /// Menu: Start with Windows.
    ToggleAutostart,
    /// Menu: Appearance.
    SetAppearance(Appearance),
    /// Menu: Quit.
    Quit,
}

/// A tray click right after the panel hid on focus loss is the same click that
/// caused the focus loss; it must not reopen the panel.
const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(300);

/// Focus lost this soon after the panel showed was taken by another window
/// settling (such as Explorer after a double-click), not by the user leaving:
/// the panel takes it back.
const FOCUS_GRACE: Duration = Duration::from_millis(500);

/// Where the compact panel opens.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Next to the tray icon, whose rectangle may be known, as a popup.
    Tray(Option<PhysicalRect>),
    /// In the middle of the screen, as an ordinary window.
    Center,
}

struct App {
    state: State,
    worker: Worker,
    events: Receiver<AppEvent>,
    tray: tray::Tray,
    _hotkey: Option<hotkey::Hotkey>,
    window: Option<Window>,
    palette: Palette,
    native_border: bool,
    visible: bool,
    focused_since_show: bool,
    shown_at: Option<Instant>,
    hidden_at: Option<Instant>,
    focus_search: bool,
    bring_to_front: bool,
    refreshed_at: Option<Instant>,
    quitting: bool,
    /// Full-screen mode: the panel fills the work area and stays open.
    expanded: bool,
    /// The compact panel was launched from outside the tray or dragged away from
    /// it: it stays where it is, and open, until closed.
    floating: bool,
    /// Where the compact panel was before going full screen.
    compact_rect: Option<PhysicalRect>,
    /// The compact panel as last seen on screen. Hiding a minimised window
    /// leaves it title-bar sized, so showing it again needs the real size.
    last_compact: Option<PhysicalRect>,
    /// Whether the window has keyboard focus.
    focused: bool,
    /// Whether Windows animations are on.
    motion: bool,
    /// Light, dark, or follow Windows.
    appearance: Appearance,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        show_on_start: bool,
        show_signal: Option<platform::ShowSignal>,
    ) -> Result<Self> {
        let ctx = cc.egui_ctx.clone();
        let window = Window::from_handle(cc);
        let appearance = platform::read_setting(APPEARANCE_SETTING)
            .map_or(Appearance::System, |s| Appearance::from_key(&s));
        let palette = look(window, false, appearance);
        theme::install_fonts(&ctx);
        theme::apply(&ctx, &palette);
        let native_border = window.is_some_and(|w| w.apply_chrome(palette.frame));

        let (tx, events) = mpsc::channel();
        let wake = {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        let tray = tray::Tray::new(tx.clone(), wake.clone(), appearance)?;
        // A taken hotkey is not fatal: the tray still works.
        let hotkey = hotkey::Hotkey::register(tx.clone(), wake.clone()).ok();
        if let Some(signal) = show_signal {
            listen_for_launches(signal, tx.clone(), wake.clone())
                .map_err(|e| anyhow!("starting launch listener: {e}"))?;
        }
        let worker = Worker::spawn(wake).map_err(|e| anyhow!("starting scanner thread: {e}"))?;
        if show_on_start {
            let _ = tx.send(AppEvent::Launch);
        }
        Ok(Self {
            state: State::default(),
            worker,
            events,
            tray,
            _hotkey: hotkey,
            window,
            palette,
            native_border,
            visible: false,
            focused_since_show: false,
            shown_at: None,
            hidden_at: None,
            focus_search: false,
            bring_to_front: false,
            refreshed_at: None,
            quitting: false,
            expanded: false,
            floating: false,
            compact_rect: None,
            last_compact: None,
            focused: false,
            motion: platform::animations_enabled(),
            appearance,
        })
    }

    fn show(&mut self, ctx: &egui::Context, place: Place) {
        self.refresh_look(ctx);
        self.motion = platform::animations_enabled();
        ui::begin_appear(ctx);
        self.bring_back();
        if let Some(w) = self.window.filter(|_| !self.expanded && !self.floating) {
            if let Some(rect) = self.last_compact {
                w.set_rect(rect);
            }
            match place {
                Place::Tray(anchor) => w.place_near_tray(anchor.or_else(|| self.tray.anchor())),
                Place::Center => {
                    w.place_center();
                    w.raise();
                    self.floating = true;
                }
            }
            self.apply_level(ctx);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.visible = true;
        self.shown_at = Some(Instant::now());
        self.focused_since_show = false;
        self.focus_search = true;
        self.bring_to_front = true;
        self.worker.send(Command::SetVisible(true));
    }

    /// Makes the window reachable again if it was minimised or, when it stays
    /// open, is behind other windows. Nothing is drawn while it is minimised, so
    /// this cannot wait for the next frame.
    fn bring_back(&self) {
        if let Some(w) = self.window {
            w.restore();
            if self.expanded {
                // Hiding a minimised window loses its size; fill the screen again.
                if let Some(work) = w.work_area() {
                    w.set_rect(work);
                }
            }
            if self.stays_open() {
                w.raise();
            }
        }
    }

    /// Whether the window behaves like an ordinary one, staying open behind
    /// others, rather than like a tray popup.
    fn stays_open(&self) -> bool {
        self.expanded || self.floating
    }

    fn is_minimized(&self) -> bool {
        self.window.is_some_and(Window::is_minimized)
    }

    /// The tray popup stays above other windows; everything else does not.
    fn apply_level(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.stays_open() {
            egui::WindowLevel::Normal
        } else {
            egui::WindowLevel::AlwaysOnTop
        }));
    }

    /// The window rectangle, unless it is the stub Windows shrinks a minimised
    /// window to (which outlives the minimised state once the window is hidden).
    fn usable_rect(&self) -> Option<PhysicalRect> {
        let [min_width, min_height] = metrics::MIN_SIZE;
        self.window?
            .rect()
            .filter(|r| r.width as f32 >= min_width && r.height as f32 >= min_height)
    }

    /// Re-reads the system theme and re-applies the material for the current
    /// mode, updating the palette when either changed.
    fn refresh_look(&mut self, ctx: &egui::Context) {
        let palette = look(self.window, self.expanded, self.appearance);
        if palette != self.palette {
            self.palette = palette;
            theme::apply(ctx, &palette);
            if let Some(w) = self.window {
                self.native_border = w.set_border_color(palette.frame);
            }
        }
    }

    fn hide(&mut self, ctx: &egui::Context) {
        if !self.visible {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.visible = false;
        // Next time it opens at the tray again.
        self.floating = false;
        self.apply_level(ctx);
        self.hidden_at = Some(Instant::now());
        self.state.reset_transient();
        self.worker.send(Command::SetVisible(false));
    }

    fn handle_event(&mut self, ctx: &egui::Context, event: AppEvent) {
        match event {
            AppEvent::Toggle(anchor) => {
                let just_hidden = self
                    .hidden_at
                    .is_some_and(|t| t.elapsed() < TOGGLE_DEBOUNCE);
                let behind = self.stays_open() && !self.focused;
                if self.visible && (behind || self.is_minimized()) {
                    self.bring_back();
                    self.bring_to_front = true;
                    self.focus_search = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                } else if self.visible {
                    self.hide(ctx);
                } else if !just_hidden {
                    self.show(ctx, Place::Tray(anchor));
                }
            }
            AppEvent::Show => self.show(ctx, Place::Tray(None)),
            AppEvent::Launch => self.show(ctx, Place::Center),
            AppEvent::ToggleSystem => self.toggle_system(),
            AppEvent::SetAppearance(appearance) => self.set_appearance(ctx, appearance),
            AppEvent::ToggleAutostart => {
                let enable = !platform::autostart_enabled();
                platform::set_autostart(enable);
                self.tray.set_autostart(platform::autostart_enabled());
            }
            AppEvent::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Switches light/dark mode, remembers the choice and re-applies the look.
    fn set_appearance(&mut self, ctx: &egui::Context, appearance: Appearance) {
        self.appearance = appearance;
        platform::write_setting(APPEARANCE_SETTING, appearance.key());
        self.tray.set_appearance(appearance);
        self.refresh_look(ctx);
    }

    fn toggle_system(&mut self) {
        self.state.include_system = !self.state.include_system;
        self.tray.set_include_system(self.state.include_system);
        self.worker
            .send(Command::SetIncludeSystem(self.state.include_system));
    }

    fn handle_update(&mut self, update: Update) {
        match update {
            Update::Scanned(result) => {
                self.state.apply_scan(result);
                self.refreshed_at = Some(Instant::now());
                self.tray.set_count(self.state.listening());
            }
            Update::Killed { key, result } => {
                // TODO(v2): toast when a kill finishes while the panel is hidden.
                self.state.kill_finished(key, result, Instant::now());
            }
        }
    }

    fn entry_url(&self, key: EntryKey) -> String {
        format!("http://localhost:{}", key.port)
    }

    fn folder_for(&self, key: EntryKey) -> Option<PathBuf> {
        let entry = self
            .state
            .groups()
            .into_iter()
            .flat_map(|g| g.rows)
            .find(|e| e.key() == key)?;
        entry
            .project
            .as_ref()
            .map(|p| p.root.clone())
            .or_else(|| entry.cwd.clone())
            .or_else(|| {
                entry
                    .exe
                    .as_ref()
                    .and_then(|e| e.parent().map(PathBuf::from))
            })
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        let now = Instant::now();
        match action {
            Action::Open(key) => {
                platform::shell_open(&self.entry_url(key));
                self.hide(ctx);
            }
            Action::OpenFolder(key) => {
                if let Some(folder) = self.folder_for(key) {
                    platform::shell_open(&folder.to_string_lossy());
                    self.hide(ctx);
                }
            }
            Action::CopyUrl(key) => {
                let url = self.entry_url(key);
                ctx.copy_text(url.clone());
                self.state.flash(format!("Copied {url}"), now);
            }
            Action::Kill(key) => {
                let Some(entry) = self
                    .state
                    .groups()
                    .into_iter()
                    .flat_map(|g| g.rows)
                    .find(|e| e.key() == key)
                    .cloned()
                else {
                    return;
                };
                self.state.select(key);
                match self.state.press_kill(&entry, now) {
                    KillStep::Armed | KillStep::Refused => {}
                    KillStep::Execute => self.worker.send(Command::Kill(Box::new(entry))),
                    KillStep::RelaunchAsAdmin => {
                        if platform::relaunch_as_admin() {
                            self.quitting = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
            }
            Action::Retry => self.worker.send(Command::Refresh),
            Action::ToggleSystem => self.toggle_system(),
            Action::Move => {
                self.floating = true;
                if self.expanded {
                    // Like a maximised window: pulling it off the edge shrinks it.
                    self.set_expanded(ctx, false);
                    if let Some(w) = self.window {
                        w.place_under_cursor(metrics::SEARCH_HEIGHT / 2.0);
                    }
                }
                self.apply_level(ctx);
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            Action::Minimize => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Action::Hide => self.hide(ctx),
            Action::ToggleExpanded => self.set_expanded(ctx, !self.expanded),
            Action::CycleAppearance => self.set_appearance(ctx, self.appearance.next()),
        }
    }

    /// Switches between the compact tray panel and full screen (the work area
    /// of the current monitor, which keeps the taskbar and tray reachable).
    fn set_expanded(&mut self, ctx: &egui::Context, expanded: bool) {
        let Some(w) = self.window else {
            return;
        };
        if expanded == self.expanded {
            return;
        }
        if expanded {
            let Some(work) = w.work_area() else {
                return;
            };
            self.compact_rect = self.usable_rect().or(self.last_compact);
            w.set_rounded(false);
            w.set_rect(work);
        } else {
            w.set_rounded(true);
            if let Some(rect) = self.compact_rect.take().or(self.last_compact) {
                w.set_rect(rect);
            }
            if !self.floating {
                w.place_near_tray(self.tray.anchor());
            }
        }
        self.expanded = expanded;
        self.apply_level(ctx);
        self.focus_search = true;
        self.refresh_look(ctx);
        ui::begin_appear(ctx);
    }

    fn pulse(&self) -> f32 {
        self.refreshed_at.map_or(0.0, |t| {
            let progress = (t.elapsed().as_secs_f32() / theme::motion::PULSE).min(1.0);
            1.0 - progress * progress
        })
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.events.try_recv() {
            self.handle_event(ctx, event);
        }
        let updates: Vec<Update> = self.worker.poll().collect();
        for update in updates {
            self.handle_update(update);
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide(ctx);
        }
        if self.visible && !self.expanded {
            self.last_compact = self.usable_rect().or(self.last_compact);
        }
        if self.visible {
            let focused = ctx.input(|i| i.viewport().focused);
            self.focused = focused == Some(true);
            match focused {
                Some(true) => self.focused_since_show = true,
                Some(false) if self.focused_since_show && !self.is_minimized() => {
                    let just_shown = self.shown_at.is_some_and(|t| t.elapsed() < FOCUS_GRACE);
                    if just_shown {
                        self.focused_since_show = false;
                        self.bring_to_front = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    } else if !self.stays_open() {
                        self.hide(ctx);
                    }
                }
                _ => {}
            }
        }

        let now = Instant::now();
        self.state.tick(now);
        if self.visible && (self.state.is_animating() || self.pulse() > 0.0) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.bring_to_front {
            if let Some(w) = self.window {
                w.bring_to_front();
            }
            self.bring_to_front = false;
        }
        let pulse = self.pulse();
        let actions = ui::show(
            ui,
            ui::PanelInput {
                state: &mut self.state,
                palette: &self.palette,
                draw_border: !self.native_border && !self.expanded,
                expanded: self.expanded,
                motion: self.motion,
                appearance: self.appearance,
                focus_search: std::mem::take(&mut self.focus_search),
                pulse,
                now: Instant::now(),
            },
        );
        for action in actions {
            self.perform(ui.ctx(), action);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.palette.translucent() {
            // Let the system material show through; the UI paints the tint.
            [0.0; 4]
        } else {
            egui::Color32::from(self.palette.window).to_normalized_gamma_f32()
        }
    }
}

/// Registry value holding the [`Appearance`] choice.
const APPEARANCE_SETTING: &str = "Appearance";

/// The palette for `appearance`, putting the matching material behind
/// `window`: Acrylic for the panel, Mica in full screen.
fn look(window: Option<Window>, expanded: bool, appearance: Appearance) -> Palette {
    let light = appearance.is_light(platform::apps_use_light_theme());
    let backdrop = if expanded {
        Backdrop::Mica
    } else {
        Backdrop::Acrylic
    };
    let material = window.is_some_and(|w| w.set_backdrop(backdrop, !light));
    Palette::new(light, material)
}

// TODO(v2): MSI installer, code signing and auto-update.
fn main() -> Result<()> {
    let has_arg = |name: &str| std::env::args().any(|a| a == name);
    let relaunched = has_arg(platform::RELAUNCH_ARG);
    let show_on_start = relaunched || has_arg(platform::SHOW_ON_START_ARG);
    let Some(_lock) = acquire_instance_lock(relaunched) else {
        if platform::show_running_instance() {
            return Ok(());
        }
        return Err(anyhow!("Sikandar is already running"));
    };
    // Not fatal if missing: the tray and hotkey still open the panel.
    let show_signal = platform::ShowSignal::create();

    let [width, height] = metrics::WINDOW_SIZE;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Sikandar")
            .with_icon(window_icon()?)
            .with_inner_size([width, height])
            .with_min_inner_size(metrics::MIN_SIZE)
            .with_decorations(false)
            .with_resizable(true)
            .with_always_on_top()
            .with_transparent(true)
            .with_visible(false),
        ..Default::default()
    };
    eframe::run_native(
        "Sikandar",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, show_on_start, show_signal)?))),
    )
    .map_err(|e| anyhow!("{e}"))
}

/// The icon Windows shows for the window, such as in Alt+Tab.
fn window_icon() -> Result<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icons/sikandar-window.png"))
        .map_err(|e| anyhow!("decoding window icon: {e}"))
}

/// Opens the panel whenever Sikandar is launched again while running.
fn listen_for_launches(
    signal: platform::ShowSignal,
    events: mpsc::Sender<AppEvent>,
    wake: impl Fn() + Send + 'static,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("sikandar-launches".into())
        .spawn(move || {
            while signal.wait() && events.send(AppEvent::Launch).is_ok() {
                wake();
            }
        })?;
    Ok(())
}

/// Takes the single-instance lock; `None` if another instance keeps it. A
/// relaunched (elevated) instance waits for the previous one to exit first.
fn acquire_instance_lock(wait: bool) -> Option<platform::InstanceLock> {
    let deadline = Instant::now() + Duration::from_secs(if wait { 5 } else { 0 });
    loop {
        if let Some(lock) = platform::single_instance() {
            return Some(lock);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icon_decodes() -> Result<()> {
        let icon = window_icon()?;
        assert_eq!((icon.width, icon.height), (256, 256));
        Ok(())
    }
}
