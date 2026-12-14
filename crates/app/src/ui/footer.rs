//! Footer: listening count, the system toggle and the refresh indicator.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, StrokeKind, Ui};

use super::{Action, View};
use crate::state::State;
use crate::theme::{font, metrics, type_size, Face};

/// Draws the footer.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>, pulse: f32) {
    let rect = ui.max_rect();
    let painter = ui.painter().clone();
    painter.hline(
        rect.x_range(),
        rect.top(),
        Stroke::new(1.0, view.c(|p| p.border)),
    );
    let y = rect.center().y;
    let small = font(Face::Ui, type_size::SMALL);
    let muted = view.c(|p| p.muted);
    let faint = view.c(|p| p.faint);
    let text = view.c(|p| p.text);

    let left = match state.flash_text() {
        Some(flash) => flash.to_owned(),
        None if state.filter().is_empty() => format!("{} listening", state.listening()),
        None => format!("{} of {} shown", state.shown(), state.listening()),
    };
    let count_rect = painter.text(
        pos2(rect.left() + metrics::PAD_X, y),
        Align2::LEFT_CENTER,
        left,
        small.clone(),
        muted,
    );
    let dot = painter.text(
        pos2(count_rect.right() + 8.0, y),
        Align2::LEFT_CENTER,
        "·",
        small.clone(),
        faint,
    );

    // "Show system" toggle: a small switch followed by its label.
    let switch = Rect::from_center_size(pos2(dot.right() + 10.0 + 13.0, y), vec2(26.0, 14.0));
    let label_galley = painter.layout_no_wrap("Show system".to_owned(), small, muted);
    let hit = Rect::from_min_max(
        pos2(switch.left() - 2.0, rect.top()),
        pos2(
            switch.right() + 6.0 + label_galley.size().x + 2.0,
            rect.bottom(),
        ),
    );
    let response = ui
        .interact(hit, ui.scope_id().with("show-system"), Sense::click())
        .on_hover_text("Include Windows services and system processes");
    let on = state.include_system;
    let track = if on { text } else { faint };
    painter.rect_stroke(switch, 6, Stroke::new(1.0, track), StrokeKind::Inside);
    let knob_x = if on {
        switch.right() - 7.0
    } else {
        switch.left() + 7.0
    };
    painter.circle_filled(pos2(knob_x, y), 4.0, track);
    let label_color = if on || response.hovered() {
        text
    } else {
        muted
    };
    painter.galley(
        pos2(switch.right() + 6.0, y - label_galley.size().y / 2.0),
        label_galley,
        label_color,
    );
    if response.clicked() {
        view.actions.push(Action::ToggleSystem);
    }

    // Refresh indicator: faint at rest, briefly brighter after each scan.
    let center = pos2(rect.right() - metrics::PAD_X - 3.0, y);
    let color = lerp_color(faint, muted, pulse);
    painter.circle_filled(center, 3.0, color);
}

fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
