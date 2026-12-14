//! Empty, no-match and scan-error states: a glyph, a title, one line of
//! explanation and, where it helps, what to do next.

use egui::{pos2, vec2, Align2, Id, Pos2, Rect, Sense, Ui};
use egui_phosphor::regular as icon;

use super::{widgets, Action, View};
use crate::state::State;
use crate::theme::{type_size, Face};

/// Keyboard shortcuts, taught where the list is empty.
const KEYS: [(&str, &str); 4] = [
    ("↑↓", "Select"),
    ("Enter", "Open"),
    ("Ctrl K", "Stop"),
    ("F11", "Full screen"),
];
/// Search filters, taught when nothing matches.
const SYNTAX: [&str; 6] = [
    "kind:vite",
    "p:web",
    "3000-3999",
    ">8000",
    "is:admin",
    "-node",
];

/// Draws the centred message for an empty list.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>) {
    if !state.has_scanned() {
        return;
    }
    let center = ui.max_rect().center() - vec2(0.0, 20.0);

    if let Some(error) = state.scan_error() {
        let bottom = message(
            ui,
            center,
            icon::WARNING_CIRCLE,
            "Couldn't read ports",
            error,
            view,
        );
        retry(ui, pos2(center.x, bottom + 26.0), view);
        return;
    }

    if state.filter().is_empty() {
        let bottom = message(
            ui,
            center,
            icon::PLUGS,
            "No dev servers running",
            "Servers appear here as soon as they start listening.",
            view,
        );
        key_hints(ui, pos2(center.x, bottom + 30.0), view);
        return;
    }

    let bottom = message(
        ui,
        center,
        icon::MAGNIFYING_GLASS,
        "No matches",
        "Search also understands filters:",
        view,
    );
    let painter = ui.painter();
    let jobs: Vec<_> = SYNTAX
        .iter()
        .map(|s| {
            painter.layout_job(widgets::job(
                *s,
                Face::Mono,
                type_size::SMALL,
                view.c(|p| p.secondary),
            ))
        })
        .collect();
    let gap = 6.0;
    let total: f32 = jobs.iter().map(|g| g.size().x + 16.0 + gap).sum::<f32>() - gap;
    let mut x = center.x - total / 2.0;
    let y = bottom + 26.0;
    for galley in jobs {
        let chip = Rect::from_min_size(pos2(x, y - 12.0), vec2(galley.size().x + 16.0, 24.0));
        painter.rect_filled(chip, 12, view.c(|p| p.fill));
        painter.galley(
            chip.center() - galley.size() / 2.0,
            galley,
            egui::Color32::PLACEHOLDER,
        );
        x = chip.right() + gap;
    }
}

/// Glyph, title and body centred on `center`. Returns the bottom of the body.
fn message(ui: &Ui, center: Pos2, glyph: &str, title: &str, body: &str, view: &View<'_>) -> f32 {
    let painter = ui.painter();
    widgets::glyph(
        painter,
        pos2(center.x, center.y - 46.0),
        glyph,
        40.0,
        view.c(|p| p.tertiary),
    );
    let title = widgets::text(
        painter,
        pos2(center.x, center.y),
        Align2::CENTER_CENTER,
        title,
        Face::UiSemibold,
        type_size::TITLE,
        view.c(|p| p.text),
    );
    let body = widgets::paint(
        painter,
        pos2(center.x, title.bottom() + 6.0),
        Align2::CENTER_TOP,
        widgets::truncated(
            widgets::job(
                body,
                Face::Ui,
                type_size::SECONDARY,
                view.c(|p| p.secondary),
            ),
            ui.max_rect().width() - 48.0,
        ),
    );
    body.bottom()
}

/// Key caps with their meaning, in one centred line.
fn key_hints(ui: &Ui, center: Pos2, view: &View<'_>) {
    let painter = ui.painter();
    let measure = |text: &str, face: Face| {
        painter
            .layout_job(widgets::job(
                text,
                face,
                type_size::SMALL,
                view.c(|p| p.tertiary),
            ))
            .size()
            .x
    };
    let cap_width = |key: &str| (measure(key, Face::Ui) + 12.0).max(22.0);
    let item = |(key, label): (&str, &str)| cap_width(key) + 6.0 + measure(label, Face::Ui);
    let spacing = 18.0;
    let total: f32 = KEYS.iter().map(|k| item(*k) + spacing).sum::<f32>() - spacing;
    let mut x = center.x - total / 2.0;
    for (key, label) in KEYS {
        let cap = widgets::keycap(painter, pos2(x, center.y), key, view);
        let text = widgets::text(
            painter,
            pos2(cap.right() + 6.0, center.y),
            Align2::LEFT_CENTER,
            label,
            Face::Ui,
            type_size::SMALL,
            view.c(|p| p.tertiary),
        );
        x = text.right() + spacing;
    }
}

/// A tonal capsule button that retries the scan.
fn retry(ui: &mut Ui, center: Pos2, view: &mut View<'_>) {
    let label = ui.painter().layout_job(widgets::job(
        "Try again",
        Face::UiSemibold,
        type_size::SECONDARY,
        view.c(|p| p.text),
    ));
    let rect = Rect::from_center_size(center, vec2(label.size().x + 28.0, 32.0));
    let response = ui.interact(rect, Id::NULL.with("retry"), Sense::click());
    let pressed = widgets::press(ui, &response, view);
    let fill = if response.hovered() {
        view.c(|p| p.selected)
    } else {
        view.c(|p| p.fill)
    };
    let painter = ui.painter();
    painter.rect_filled(rect.shrink(pressed * 1.5), 16, fill);
    painter.galley(
        rect.center() - label.size() / 2.0,
        label,
        egui::Color32::PLACEHOLDER,
    );
    if response.clicked() {
        view.actions.push(Action::Retry);
    }
}
