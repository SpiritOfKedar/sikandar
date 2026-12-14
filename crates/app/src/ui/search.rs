//! The search bar: a large field in the manner of Spotlight, a clear button
//! inside it, and the full-screen toggle.

use egui::{pos2, vec2, Align2, Frame, Id, Margin, Rect, RichText, Sense, TextEdit, Ui};
use egui_phosphor::regular as icon;

use super::{widgets, Action, View};
use crate::state::State;
use crate::theme::{font, metrics, motion, type_size, Face};

const PLACEHOLDER: &str = "Search ports and projects";
/// Example filters shown as chips beside the placeholder in full screen.
const EXAMPLES: [&str; 5] = ["kind:vite", "p:web", "3000-3999", "-java", "is:admin"];

/// Draws the search bar and pushes edits into `state`.
pub(super) fn show(ui: &mut Ui, state: &mut State, view: &mut View<'_>, focus: bool) {
    let bar = ui.max_rect();
    let painter = ui.painter().clone();
    let y = bar.center().y;
    let left = bar.left() + metrics::PAD_X + 4.0;
    widgets::glyph(
        &painter,
        pos2(left + 10.0, y),
        icon::MAGNIFYING_GLASS,
        20.0,
        view.c(|p| p.secondary),
    );

    // Full-screen toggle on the trailing edge.
    let (expand_glyph, expand_tip) = if view.expanded {
        (icon::ARROWS_IN_SIMPLE, "Exit full screen   F11")
    } else {
        (icon::ARROWS_OUT_SIMPLE, "Full screen   F11")
    };
    let expand_center = pos2(bar.right() - metrics::PAD_X - metrics::ICON_BUTTON / 2.0, y);
    if widgets::icon_button(
        ui,
        &painter,
        expand_center,
        expand_glyph,
        expand_tip,
        Id::NULL.with("expand"),
        1.0,
        view,
    )
    .clicked()
    {
        view.actions.push(Action::ToggleExpanded);
    }

    // Clear: a plain glyph that fades in with the first character.
    let has_text = !state.filter().is_empty();
    let clear_shown = view.spring(
        ui.ctx(),
        Id::NULL.with("clear-shown"),
        f32::from(u8::from(has_text)),
        motion::HOVER,
    );
    let clear_center = pos2(expand_center.x - metrics::ICON_BUTTON / 2.0 - 22.0, y);
    let field_right = clear_center.x - 16.0;
    if clear_shown > 0.01 {
        let hit = Rect::from_center_size(clear_center, vec2(28.0, 28.0));
        let sense = if has_text {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(hit, Id::NULL.with("clear"), sense);
        let color = if response.hovered() {
            view.c(|p| p.secondary)
        } else {
            view.c(|p| p.tertiary)
        };
        let size = 17.0 + 2.0 * clear_shown;
        painter.text(
            clear_center,
            Align2::CENTER_CENTER,
            icon::X_CIRCLE,
            font(Face::Icon, size),
            color.gamma_multiply(clear_shown),
        );
        if response.on_hover_text("Clear   Esc").clicked() {
            state.set_filter(String::new());
        }
    }

    let mut text = state.filter().to_owned();
    let search_font = font(Face::Ui, type_size::SEARCH);
    // The hint takes the font of the typed text, so nothing shifts on typing.
    let hint = RichText::new(PLACEHOLDER)
        .font(search_font.clone())
        .color(view.c(|p| p.tertiary));
    let edit = TextEdit::singleline(&mut text)
        .hint_text(hint)
        .font(search_font.clone())
        .align(Align2::LEFT_CENTER)
        .text_color(view.c(|p| p.text))
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(f32::INFINITY);
    // A text-high strip centred in the bar, so the text and the placeholder sit
    // on the same line whether or not the field has focus.
    let half = (type_size::SEARCH * 1.4 / 2.0).round();
    let field = Rect::from_min_max(pos2(left + 32.0, y - half), pos2(field_right, y + half));
    let response = ui.put(field, edit);
    if focus || !response.has_focus() {
        response.request_focus();
    }
    if response.changed() {
        state.set_filter(text);
    }

    if view.expanded && state.filter().is_empty() {
        let hint =
            painter.layout_no_wrap(PLACEHOLDER.to_owned(), search_font, view.c(|p| p.tertiary));
        let mut x = field.left() + hint.size().x + metrics::PAD_X;
        for example in EXAMPLES {
            let galley = widgets::chip_label(&painter, example, view);
            // Show only the chips that fit whole.
            if x + widgets::chip_width(&galley) > field.right() {
                break;
            }
            x = widgets::chip(&painter, pos2(x, y), galley, view).right() + metrics::CHIP_GAP;
        }
    }
}
