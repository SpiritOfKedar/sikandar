//! Empty, no-match and scan-error states.

use egui::{pos2, Align2, Sense, Ui};

use super::{Action, View};
use crate::state::State;
use crate::theme::{font, type_size, Face};

const KEYS: &str = "↑↓ select   Enter open   Ctrl+O folder   Ctrl+K stop   F11 full screen";
const SYNTAX: [&str; 2] = [
    "kind:vite   p:web   proc:java   pid:1234   cmd:--inspect",
    "3000-3999   >8000   is:dev   is:admin   -node",
];

/// Draws the centred message for an empty list.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>) {
    if !state.has_scanned() {
        return;
    }
    let rect = ui.max_rect();
    let center = rect.center();
    let painter = ui.painter();
    let muted = view.c(|p| p.muted);
    let faint = view.c(|p| p.faint);
    let primary = font(Face::Ui, type_size::PRIMARY);
    let small = font(Face::Ui, type_size::SMALL);

    if let Some(error) = state.scan_error() {
        let message = painter.text(
            pos2(center.x, center.y - 12.0),
            Align2::CENTER_CENTER,
            format!("Couldn't read ports: {error}"),
            primary.clone(),
            muted,
        );
        let retry = painter.text(
            pos2(center.x, message.bottom() + 14.0),
            Align2::CENTER_CENTER,
            "Retry",
            primary,
            view.c(|p| p.text),
        );
        let response = ui.interact(
            retry.expand(4.0),
            ui.scope_id().with("retry"),
            Sense::click(),
        );
        if response.hovered() {
            ui.painter().hline(
                retry.x_range(),
                retry.bottom(),
                egui::Stroke::new(1.0, view.c(|p| p.text)),
            );
        }
        if response.clicked() {
            view.actions.push(Action::Retry);
        }
        return;
    }

    if state.filter().is_empty() {
        let line = painter.text(
            pos2(center.x, center.y - 12.0),
            Align2::CENTER_CENTER,
            "No dev servers running.",
            primary,
            muted,
        );
        painter.text(
            pos2(center.x, line.bottom() + 14.0),
            Align2::CENTER_CENTER,
            KEYS,
            small,
            faint,
        );
        return;
    }

    // No matches: teach the search syntax.
    let line = painter.text(
        pos2(center.x, center.y - 30.0),
        Align2::CENTER_CENTER,
        "No matches.",
        primary,
        muted,
    );
    let mut y = line.bottom() + 18.0;
    painter.text(
        pos2(center.x, y),
        Align2::CENTER_CENTER,
        "Search also understands",
        small.clone(),
        faint,
    );
    for example in SYNTAX {
        y += 22.0;
        painter.text(
            pos2(center.x, y),
            Align2::CENTER_CENTER,
            example,
            font(Face::Mono, type_size::SMALL),
            muted,
        );
    }
}
