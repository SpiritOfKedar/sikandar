//! The panel: search bar, list, footer and, in full screen, the detail pane for
//! the selected port.
//!
//! Everything sits on one tinted layer over the system material. Bars do not
//! draw permanent dividers: a hairline appears under the search bar (and above
//! the footer) only while content scrolls beneath it.

mod detail;
mod empty;
mod footer;
mod list;
mod row;
mod search;
mod widgets;

use std::time::Instant;

use egui::{
    CentralPanel, Color32, Context, CursorIcon, Event, Frame, Id, Key, Modifiers, Panel,
    ResizeDirection, Sense, Stroke, StrokeKind, Ui,
};
use sikandar_core::EntryKey;

use crate::state::State;
use crate::theme::{metrics, motion, Appearance, Palette, Rgba};

/// Something the user asked for, executed by the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Open `http://localhost:<port>`.
    Open(EntryKey),
    /// Open the project (or working) directory.
    OpenFolder(EntryKey),
    /// Copy `http://localhost:<port>`.
    CopyUrl(EntryKey),
    /// Press Kill (arms, confirms or relaunches; see [`crate::state::KillStep`]).
    Kill(EntryKey),
    /// Retry a failed scan.
    Retry,
    /// Toggle system processes.
    ToggleSystem,
    /// Switch between the compact panel and full screen.
    ToggleExpanded,
    /// Next appearance: System, Light, Dark.
    CycleAppearance,
    /// Start moving the window with the pointer.
    Move,
    /// Minimise to the taskbar.
    Minimize,
    /// Hide the panel.
    Hide,
}

/// Inputs for one frame of the panel.
pub struct PanelInput<'a> {
    /// Panel state.
    pub state: &'a mut State,
    /// Colours.
    pub palette: &'a Palette,
    /// Draw a 1px border ourselves (when DWM does not).
    pub draw_border: bool,
    /// Full-screen layout: table columns and the detail pane.
    pub expanded: bool,
    /// Animate (false when Windows animations are off).
    pub motion: bool,
    /// The current appearance choice.
    pub appearance: Appearance,
    /// Give the search field keyboard focus this frame.
    pub focus_search: bool,
    /// 1.0 right after a refresh, decaying to 0.0.
    pub pulse: f32,
    /// Frame time.
    pub now: Instant,
}

/// Shared per-frame context for the sub-views.
pub(crate) struct View<'a> {
    pub palette: &'a Palette,
    pub now: Instant,
    pub expanded: bool,
    pub motion: bool,
    pub appearance: Appearance,
    pub actions: Vec<Action>,
}

impl View<'_> {
    /// A palette colour.
    pub fn c(&self, pick: impl Fn(&Palette) -> Rgba) -> Color32 {
        pick(self.palette).into()
    }

    /// Springs the value under `id` towards `target`; see [`crate::motion`].
    pub fn spring(&self, ctx: &Context, id: Id, target: f32, response: f32) -> f32 {
        crate::motion::animate(ctx, id, target, response, self.motion)
    }
}

/// Scroll position of the list, published for the bars above and below it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ScrollEdges {
    /// Content is scrolled up under the search bar.
    pub under_top: bool,
    /// More content below, under the footer.
    pub under_bottom: bool,
}

fn edges_id() -> Id {
    Id::NULL.with("scroll-edges")
}

fn appear_id() -> Id {
    Id::NULL.with("appear")
}

/// Starts the content's entrance: called when the panel shows or changes mode.
pub fn begin_appear(ctx: &Context) {
    crate::motion::reset(ctx, appear_id(), 0.0);
}

/// A bar's edge hairline, faded in only while content scrolls beneath it.
fn edge_line(ui: &Ui, y: f32, visible: bool, salt: &str, view: &View<'_>) {
    let t = view.spring(
        ui.ctx(),
        Id::NULL.with(("edge", salt)),
        f32::from(u8::from(visible)),
        motion::HOVER,
    );
    if t > 0.01 {
        let color = view.c(|p| p.separator).gamma_multiply(t);
        ui.painter()
            .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, color));
    }
}

/// Draws the whole panel and returns the actions triggered this frame.
pub fn show(ui: &mut Ui, input: PanelInput<'_>) -> Vec<Action> {
    let PanelInput {
        state,
        palette,
        draw_border,
        expanded,
        motion: animate,
        appearance,
        focus_search,
        pulse,
        now,
    } = input;
    let mut view = View {
        palette,
        now,
        expanded,
        motion: animate,
        appearance,
        actions: Vec::new(),
    };
    let scroll_to_selection = handle_keys(ui, state, &mut view);
    let window = ui.ctx().content_rect();
    // The tint over the system material (or the opaque background without one).
    ui.painter().rect_filled(window, 0, view.c(|p| p.window));
    // Content fades in on show; the material and tint are there at once.
    let appear = view.spring(ui.ctx(), appear_id(), 1.0, motion::APPEAR);
    let edges: ScrollEdges = ui
        .ctx()
        .data(|d| d.get_temp(edges_id()))
        .unwrap_or_default();

    Panel::top("search")
        .exact_size(metrics::SEARCH_HEIGHT)
        .frame(Frame::NONE)
        .show_separator_line(false)
        .resizable(false)
        .show(ui, |ui| {
            ui.multiply_opacity(appear);
            search::show(ui, state, &mut view, focus_search);
            let bottom = ui.max_rect().bottom();
            edge_line(ui, bottom, edges.under_top || expanded, "top", &view);
        });
    Panel::bottom("footer")
        .exact_size(metrics::FOOTER_HEIGHT)
        .frame(Frame::NONE)
        .show_separator_line(false)
        .resizable(false)
        .show(ui, |ui| {
            ui.multiply_opacity(appear);
            let top = ui.max_rect().top();
            edge_line(ui, top, edges.under_bottom || expanded, "bottom", &view);
            footer::show(ui, state, &mut view, pulse);
        });
    if expanded {
        Panel::right("detail")
            .exact_size(metrics::DETAIL_WIDTH)
            .frame(Frame::NONE)
            .show_separator_line(false)
            .resizable(false)
            .show(ui, |ui| {
                ui.multiply_opacity(appear);
                detail::show(ui, state, &mut view);
            });
    }
    let mut new_edges = ScrollEdges::default();
    CentralPanel::no_frame().frame(Frame::NONE).show(ui, |ui| {
        ui.multiply_opacity(appear);
        if state.groups().is_empty() {
            empty::show(ui, state, &mut view);
        } else {
            new_edges = list::show(ui, state, &mut view, scroll_to_selection);
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(edges_id(), new_edges));

    if draw_border {
        ui.painter().rect_stroke(
            window,
            0,
            Stroke::new(1.0, Color32::from(palette.frame)),
            StrokeKind::Inside,
        );
    }
    if !expanded {
        resize_handles(ui, window);
    }
    view.actions
}

/// Thin strips along the top and left edges (the ones away from the tray) that
/// resize the compact panel.
fn resize_handles(ui: &mut Ui, window: egui::Rect) {
    const EDGE: f32 = 5.0;
    let top = egui::Rect::from_min_max(window.min, egui::pos2(window.max.x, window.min.y + EDGE));
    let left = egui::Rect::from_min_max(window.min, egui::pos2(window.min.x + EDGE, window.max.y));
    let corner = egui::Rect::from_min_size(window.min, egui::vec2(EDGE * 2.0, EDGE * 2.0));
    let handles = [
        (corner, ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (top, ResizeDirection::North, CursorIcon::ResizeVertical),
        (left, ResizeDirection::West, CursorIcon::ResizeHorizontal),
    ];
    for (i, (strip, direction, cursor)) in handles.into_iter().enumerate() {
        let response = ui.interact(strip, ui.scope_id().with(("resize", i)), Sense::drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if response.drag_started() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}

/// Keyboard shortcuts. Returns true when the selection moved.
fn handle_keys(ui: &Ui, state: &mut State, view: &mut View<'_>) -> bool {
    let (up, down, enter, open_folder, delete, kill, escape, copy, full_screen) =
        ui.ctx().input_mut(|i| {
            let copy_event = i.events.iter().any(|e| matches!(e, Event::Copy));
            if copy_event {
                i.events.retain(|e| !matches!(e, Event::Copy));
            }
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::COMMAND, Key::O),
                i.consume_key(Modifiers::NONE, Key::Delete),
                i.consume_key(Modifiers::COMMAND, Key::K),
                i.consume_key(Modifiers::NONE, Key::Escape),
                copy_event || i.consume_key(Modifiers::COMMAND, Key::C),
                i.consume_key(Modifiers::NONE, Key::F11),
            )
        });
    // Esc steps back: clear the search, then leave full screen, then hide.
    if escape {
        if !state.filter().is_empty() {
            state.set_filter(String::new());
        } else if view.expanded {
            view.actions.push(Action::ToggleExpanded);
        } else {
            view.actions.push(Action::Hide);
        }
    }
    if full_screen {
        view.actions.push(Action::ToggleExpanded);
    }
    if up || down {
        state.move_selection(if up { -1 } else { 1 });
    }
    if let Some(key) = state.selected_entry().map(|e| e.key()) {
        let shortcuts = [
            (enter, Action::Open(key)),
            (open_folder, Action::OpenFolder(key)),
            (copy, Action::CopyUrl(key)),
            (delete || kill, Action::Kill(key)),
        ];
        view.actions.extend(
            shortcuts
                .into_iter()
                .filter(|(pressed, _)| *pressed)
                .map(|(_, a)| a),
        );
    }
    up || down
}
