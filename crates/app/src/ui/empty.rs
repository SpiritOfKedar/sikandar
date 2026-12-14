//! Empty, no-match and scan-error states.

use egui::{pos2, Align2, Sense, Ui};

use super::{Action, View};
use crate::state::State;
use crate::theme::{font, type_size, Face};

const HINT: &str = "↑↓ select   Enter open   Ctrl+O folder   Ctrl+K kill   Esc hide";

/// Draws the centered message for an empty list.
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

    if let Some(error) = state.scan_error() {
        let message = painter.text(
            pos2(center.x, center.y - 10.0),
            Align2::CENTER_CENTER,
            format!("Couldn't read ports: {error}"),
            primary.clone(),
            muted,
        );
        let retry = painter.text(
            pos2(center.x, message.bottom() + 12.0),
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

    let message = if state.filter().is_empty() {
        "No dev servers running."
    } else {
        "No matches."
    };
    let line = painter.text(
        pos2(center.x, center.y - 10.0),
        Align2::CENTER_CENTER,
        message,
        primary,
        muted,
    );
    painter.text(
        pos2(center.x, line.bottom() + 12.0),
        Align2::CENTER_CENTER,
        HINT,
        font(Face::Ui, type_size::SMALL),
        faint,
    );
}
