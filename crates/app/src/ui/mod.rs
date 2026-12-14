//! The panel: search bar, grouped list and footer.

mod empty;
mod footer;
mod list;
mod row;
mod search;

use std::time::Instant;

use egui::{
    CentralPanel, Color32, CursorIcon, Event, Frame, Key, Modifiers, Panel, Sense, Stroke,
    StrokeKind, Ui,
};
use sikandar_core::EntryKey;

use crate::state::State;
use crate::theme::{metrics, Palette};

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
    pub actions: Vec<Action>,
}

impl View<'_> {
    pub fn c(&self, pick: impl Fn(&Palette) -> crate::theme::Rgb) -> Color32 {
        pick(self.palette).into()
    }
}

/// Draws the whole panel and returns the actions triggered this frame.
pub fn show(ui: &mut Ui, input: PanelInput<'_>) -> Vec<Action> {
    let PanelInput {
        state,
        palette,
        draw_border,
        focus_search,
        pulse,
        now,
    } = input;
    let mut view = View {
        palette,
        now,
        actions: Vec::new(),
    };
    let scroll_to_selection = handle_keys(ui, state, &mut view);
    let bg = view.c(|p| p.bg);
    let border = view.c(|p| p.border);

    Panel::top("search")
        .exact_size(metrics::SEARCH_HEIGHT)
        .frame(Frame::NONE.fill(bg))
        .show_separator_line(false)
        .resizable(false)
        .show(ui, |ui| search::show(ui, state, &view, focus_search));
    Panel::bottom("footer")
        .exact_size(metrics::FOOTER_HEIGHT)
        .frame(Frame::NONE.fill(bg))
        .show_separator_line(false)
        .resizable(false)
        .show(ui, |ui| footer::show(ui, state, &mut view, pulse));
    CentralPanel::no_frame()
        .frame(Frame::NONE.fill(bg))
        .show(ui, |ui| {
            let top = ui.max_rect().top();
            ui.painter()
                .hline(ui.max_rect().x_range(), top, Stroke::new(1.0, border));
            if state.groups().is_empty() {
                empty::show(ui, state, &mut view);
            } else {
                list::show(ui, state, &mut view, scroll_to_selection);
            }
        });

    let window = ui.ctx().content_rect();
    if draw_border {
        ui.painter()
            .rect_stroke(window, 0, Stroke::new(1.0, border), StrokeKind::Inside);
    }
    resize_handle(ui, window);
    view.actions
}

/// A thin strip along the top edge that resizes the window vertically.
fn resize_handle(ui: &mut Ui, window: egui::Rect) {
    let strip = egui::Rect::from_min_max(window.min, egui::pos2(window.max.x, window.min.y + 4.0));
    let response = ui.interact(strip, ui.scope_id().with("resize-top"), Sense::drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::BeginResize(
                egui::ResizeDirection::North,
            ));
    }
}

/// Keyboard shortcuts. Returns true when the selection moved.
fn handle_keys(ui: &Ui, state: &mut State, view: &mut View<'_>) -> bool {
    let (up, down, enter, open_folder, delete, kill, escape, copy) = ui.ctx().input_mut(|i| {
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
        )
    });
    if escape {
        view.actions.push(Action::Hide);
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
