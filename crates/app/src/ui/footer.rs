//! Footer: a status line (count, or the confirmation of the last action), the
//! appearance button, the system-processes switch and the refresh indicator.

use egui::{pos2, vec2, Align2, Id, Rect, Sense, Ui};
use egui_phosphor::regular as icon;

use super::{widgets, Action, View};
use crate::state::State;
use crate::theme::{metrics, type_size, Appearance, Face};

/// Draws the footer.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>, pulse: f32) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    let y = rect.center().y;
    let left = rect.left() + metrics::PAD_X + 4.0;
    let secondary = view.c(|p| p.secondary);

    // Status: a completed action is confirmed in place, with a check.
    match state.flash_text() {
        Some(flash) => {
            widgets::glyph(
                &painter,
                pos2(left + 7.0, y),
                icon::CHECK_CIRCLE,
                15.0,
                view.c(|p| p.accent),
            );
            widgets::text(
                &painter,
                pos2(left + 20.0, y),
                Align2::LEFT_CENTER,
                flash,
                Face::Ui,
                type_size::SMALL,
                view.c(|p| p.text),
            );
        }
        None => {
            let count = if state.filter().is_empty() {
                format!("{} listening", state.listening())
            } else {
                format!("{} of {} shown", state.shown(), state.listening())
            };
            widgets::text(
                &painter,
                pos2(left, y),
                Align2::LEFT_CENTER,
                count,
                Face::Ui,
                type_size::SMALL,
                secondary,
            );
        }
    }

    // Refresh indicator on the trailing edge: brightens briefly after a scan.
    let right = rect.right() - metrics::PAD_X - 4.0;
    let dot = pos2(right - 3.0, y);
    let color = view
        .c(|p| p.tertiary)
        .lerp_to_gamma(view.c(|p| p.accent), pulse);
    painter.circle_filled(dot, 3.0, color);

    // "System" switch, left of the indicator.
    let switch = Rect::from_min_size(pos2(dot.x - 18.0 - 32.0, y - 9.0), vec2(32.0, 18.0));
    let label = widgets::text(
        &painter,
        pos2(switch.left() - 8.0, y),
        Align2::RIGHT_CENTER,
        "System processes",
        Face::Ui,
        type_size::SMALL,
        secondary,
    );
    let hit = Rect::from_min_max(
        pos2(label.left() - 4.0, rect.top() + 4.0),
        pos2(switch.right() + 4.0, rect.bottom() - 4.0),
    );
    let response = ui
        .interact(hit, Id::NULL.with("show-system"), Sense::click())
        .on_hover_text("Include Windows services and system processes");
    widgets::switch(
        &painter,
        ui,
        switch,
        state.include_system,
        Id::NULL.with("show-system-knob"),
        view,
    );
    if response.clicked() {
        view.actions.push(Action::ToggleSystem);
    }

    // Appearance: one button that cycles System, Light, Dark.
    let glyph = match view.appearance {
        Appearance::System => icon::CIRCLE_HALF,
        Appearance::Light => icon::SUN,
        Appearance::Dark => icon::MOON,
    };
    let tip = format!(
        "Appearance: {}   (click for {})",
        view.appearance.label(),
        view.appearance.next().label()
    );
    let center = pos2(hit.left() - 14.0 - metrics::ICON_BUTTON / 2.0, y);
    if widgets::icon_button(
        ui,
        &painter,
        center,
        glyph,
        &tip,
        Id::NULL.with("appearance"),
        1.0,
        view,
    )
    .clicked()
    {
        view.actions.push(Action::CycleAppearance);
    }
}
