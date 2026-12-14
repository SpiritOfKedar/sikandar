//! The search bar: a large field in the manner of Spotlight, a clear button
//! inside it, and the window buttons. Its empty space moves the window.

use egui::{
    pos2, vec2, Align2, Frame, Id, Margin, PointerButton, Rect, RichText, Sense, TextEdit, Ui,
};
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
    // Under everything else in the bar, so only its empty space reacts.
    grip(ui, bar, "move-bar", view);
    let left = bar.left() + metrics::PAD_X + 4.0;
    widgets::glyph(
        &painter,
        pos2(left + 10.0, y),
        icon::MAGNIFYING_GLASS,
        20.0,
        view.c(|p| p.secondary),
    );

    // Window buttons on the trailing edge, in the order Windows uses.
    let (expand_glyph, expand_tip) = if view.expanded {
        (icon::ARROWS_IN_SIMPLE, "Exit full screen   F11")
    } else {
        (icon::ARROWS_OUT_SIMPLE, "Full screen   F11")
    };
    let buttons = [
        (icon::X, "Close to tray   Alt+F4", "close", Action::Hide),
        (expand_glyph, expand_tip, "expand", Action::ToggleExpanded),
        (icon::MINUS, "Minimize", "minimize", Action::Minimize),
    ];
    let mut buttons_left = bar.right() - metrics::PAD_X;
    for (i, (glyph, tip, id, action)) in buttons.into_iter().enumerate() {
        if i > 0 {
            buttons_left -= metrics::WINDOW_BUTTON_GAP;
        }
        let center = pos2(buttons_left - metrics::ICON_BUTTON / 2.0, y);
        buttons_left -= metrics::ICON_BUTTON;
        let id = Id::NULL.with(id);
        if widgets::icon_button(ui, &painter, center, glyph, tip, id, 1.0, view).clicked() {
            view.actions.push(action);
        }
    }

    // Clear: a plain glyph that fades in with the first character.
    let has_text = !state.filter().is_empty();
    let clear_shown = view.spring(
        ui.ctx(),
        Id::NULL.with("clear-shown"),
        f32::from(u8::from(has_text)),
        motion::HOVER,
    );
    let clear_center = pos2(buttons_left - 22.0, y);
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

    // The field keeps the keyboard, so its space past the text can move the
    // window too: all of it while empty.
    let typed = if state.filter().is_empty() {
        0.0
    } else {
        let text = state.filter().to_owned();
        let galley = painter.layout_no_wrap(text, search_font.clone(), view.c(|p| p.text));
        galley.size().x + metrics::PAD_X
    };
    let mut past_text = field;
    past_text.min.x += typed;
    if past_text.is_positive() {
        grip(ui, past_text, "move-field", view);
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

/// Makes `rect` move the window when dragged and toggle full screen when
/// double-clicked, like a title bar.
fn grip(ui: &Ui, rect: Rect, id: &str, view: &mut View<'_>) {
    let response = ui.interact(rect, Id::NULL.with(id), Sense::click_and_drag());
    if response.drag_started_by(PointerButton::Primary) {
        view.actions.push(Action::Move);
    } else if response.double_clicked() {
        view.actions.push(Action::ToggleExpanded);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, Event, Modifiers, Pos2, RawInput};

    use super::*;
    use crate::theme::{self, Appearance, Palette};
    use crate::ui::PanelInput;

    /// A panel without a window, fed one pointer event per frame.
    struct Panel {
        ctx: Context,
        state: State,
        expanded: bool,
        size: egui::Vec2,
        time: f64,
    }

    impl Panel {
        fn new(expanded: bool, filter: &str) -> Self {
            let ctx = Context::default();
            theme::install_fonts(&ctx);
            let mut state = State::default();
            state.set_filter(filter.to_owned());
            let [width, height] = if expanded {
                [1440.0, 850.0]
            } else {
                metrics::MIN_SIZE
            };
            let mut panel = Self {
                ctx,
                state,
                expanded,
                size: vec2(width, height),
                time: 0.0,
            };
            for _ in 0..3 {
                panel.frame(None);
            }
            panel
        }

        fn frame(&mut self, event: Option<Event>) -> Vec<Action> {
            self.time += 0.02;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events: event.into_iter().collect(),
                ..Default::default()
            };
            let mut actions = Vec::new();
            let palette = Palette::new(false, false);
            let output = self.ctx.clone().run_ui(input, |ui| {
                actions.extend(crate::ui::show(
                    ui,
                    PanelInput {
                        state: &mut self.state,
                        palette: &palette,
                        draw_border: false,
                        expanded: self.expanded,
                        motion: false,
                        appearance: Appearance::Dark,
                        focus_search: false,
                        pulse: 0.0,
                        now: std::time::Instant::now(),
                    },
                ));
            });
            output.drop_without_applying_deltas();
            actions
        }

        fn button(&mut self, pos: Pos2, pressed: bool) -> Vec<Action> {
            self.frame(Some(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }))
        }

        fn click(&mut self, pos: Pos2) -> Vec<Action> {
            let mut actions = self.frame(Some(Event::PointerMoved(pos)));
            actions.extend(self.button(pos, true));
            actions.extend(self.button(pos, false));
            actions
        }

        fn drag(&mut self, pos: Pos2) -> Vec<Action> {
            let mut actions = self.frame(Some(Event::PointerMoved(pos)));
            actions.extend(self.button(pos, true));
            for step in 1..4 {
                let to = pos + vec2(12.0 * step as f32, 0.0);
                actions.extend(self.frame(Some(Event::PointerMoved(to))));
            }
            actions.extend(self.button(pos + vec2(36.0, 0.0), false));
            actions
        }

        /// Centre of the window button `index` places from the trailing edge.
        fn window_button(&self, index: f32) -> Pos2 {
            let step = metrics::ICON_BUTTON + metrics::WINDOW_BUTTON_GAP;
            let right = self.size.x - metrics::PAD_X - metrics::ICON_BUTTON / 2.0;
            pos2(right - index * step, metrics::SEARCH_HEIGHT / 2.0)
        }
    }

    const ON_FIELD: Pos2 = pos2(200.0, metrics::SEARCH_HEIGHT / 2.0);
    const ABOVE_FIELD: Pos2 = pos2(200.0, 10.0);

    #[test]
    fn window_buttons_close_toggle_full_screen_and_minimize() {
        for expanded in [false, true] {
            let mut panel = Panel::new(expanded, "");
            let buttons = [Action::Hide, Action::ToggleExpanded, Action::Minimize];
            for (i, action) in buttons.into_iter().enumerate() {
                let pos = panel.window_button(i as f32);
                assert_eq!(panel.click(pos), [action], "expanded: {expanded}");
            }
        }
    }

    #[test]
    fn dragging_empty_space_moves_the_window_once() {
        for expanded in [false, true] {
            for pos in [ON_FIELD, ABOVE_FIELD] {
                let mut panel = Panel::new(expanded, "");
                assert_eq!(panel.drag(pos), [Action::Move], "{pos}, {expanded}");
            }
            // Past the typed text too.
            let mut panel = Panel::new(expanded, "web");
            assert_eq!(panel.drag(ON_FIELD), [Action::Move], "{expanded}");
        }
    }

    #[test]
    fn dragging_typed_text_selects_it_instead_of_moving() {
        let mut panel = Panel::new(false, "a long search query here");
        assert_eq!(panel.drag(pos2(80.0, ON_FIELD.y)), []);
    }

    #[test]
    fn double_click_toggles_full_screen() {
        let mut panel = Panel::new(false, "");
        assert_eq!(panel.click(ON_FIELD), []);
        assert_eq!(panel.click(ON_FIELD), [Action::ToggleExpanded]);
    }
}
