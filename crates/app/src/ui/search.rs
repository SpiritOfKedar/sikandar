//! The search bar: field, clear button and the full-screen toggle.

use egui::{pos2, vec2, Align2, Frame, Margin, Rect, TextEdit, Ui};
use egui_phosphor::regular as icon;

use super::{widgets, Action, View};
use crate::state::State;
use crate::theme::{font, metrics, type_size, Face};

const PLACEHOLDER: &str = "Search ports, projects, kinds…";
const PLACEHOLDER_EXPANDED: &str =
    "Search ports, projects, kinds…   try  kind:vite   p:web   3000-3999   -java   is:admin";

/// Draws the search bar and pushes edits into `state`.
pub(super) fn show(ui: &mut Ui, state: &mut State, view: &mut View<'_>, focus: bool) {
    let bar = ui.max_rect();
    let painter = ui.painter().clone();
    let y = bar.center().y;
    let left = bar.left() + metrics::PAD_X;
    painter.text(
        pos2(left + metrics::ICON / 2.0, y),
        Align2::CENTER_CENTER,
        icon::MAGNIFYING_GLASS,
        font(Face::Icon, metrics::ICON),
        view.c(|p| p.faint),
    );

    // Buttons from the right: full-screen toggle, then clear (when there is text).
    let button = |slot: f32| {
        Rect::from_center_size(
            pos2(
                bar.right() - metrics::PAD_X + 6.0 - metrics::ICON_BUTTON * (slot + 0.5),
                y,
            ),
            vec2(metrics::ICON_BUTTON, metrics::ICON_BUTTON),
        )
    };
    let (expand_glyph, expand_tip) = if view.expanded {
        (icon::CORNERS_IN, "Exit full screen   F11")
    } else {
        (icon::CORNERS_OUT, "Full screen   F11")
    };
    let expand_id = ui.scope_id().with("expand");
    if widgets::icon_button(
        ui,
        &painter,
        button(0.0),
        expand_glyph,
        expand_tip,
        expand_id,
        view,
    )
    .clicked()
    {
        view.actions.push(Action::ToggleExpanded);
    }
    let mut field_right = button(0.0).left() - 4.0;
    if !state.filter().is_empty() {
        let clear_id = ui.scope_id().with("clear");
        if widgets::icon_button(
            ui,
            &painter,
            button(1.0),
            icon::X,
            "Clear   Esc",
            clear_id,
            view,
        )
        .clicked()
        {
            state.set_filter(String::new());
        }
        field_right = button(1.0).left() - 4.0;
    }

    let placeholder = if view.expanded {
        PLACEHOLDER_EXPANDED
    } else {
        PLACEHOLDER
    };
    let mut text = state.filter().to_owned();
    let edit = TextEdit::singleline(&mut text)
        .hint_text(egui::RichText::new(placeholder).color(view.c(|p| p.faint)))
        .font(font(Face::Ui, type_size::PRIMARY))
        .text_color(view.c(|p| p.text))
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(f32::INFINITY);
    // A text-high strip centred in the bar, so the text and the placeholder sit
    // on the same line whether or not the field has focus.
    let half = (type_size::PRIMARY * 1.6 / 2.0).round();
    let field = Rect::from_min_max(
        pos2(left + metrics::ICON + 12.0, y - half),
        pos2(field_right, y + half),
    );
    let response = ui.put(field, edit);
    if focus || !response.has_focus() {
        response.request_focus();
    }
    if response.changed() {
        state.set_filter(text);
    }
}
