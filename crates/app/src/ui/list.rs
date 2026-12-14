//! The scrollable list of rows, grouped by project.

use egui::{pos2, vec2, Align2, ScrollArea, Sense, Ui};
use sikandar_core::format::truncate_middle;

use super::widgets::display_path;
use super::{row, View};
use crate::state::{Group, State};
use crate::theme::{font, metrics, type_size, Face};

/// Draws all groups. Clicking a row selects it.
pub(super) fn show(ui: &mut Ui, state: &mut State, view: &mut View<'_>, scroll_to_selection: bool) {
    let mut clicked = None;
    if view.expanded {
        row::table_header(ui, view);
    }
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let now_unix = sikandar_core::format::unix_now();
            for group in state.groups() {
                // The compact panel is a flat list: rows are already sorted by
                // project and show the project as their name.
                if view.expanded {
                    header(ui, &group, view);
                }
                for entry in &group.rows {
                    let ctx = row::RowContext {
                        state,
                        now_unix,
                        scroll_to: scroll_to_selection,
                    };
                    if row::show(ui, entry, &ctx, view) {
                        clicked = Some(entry.key());
                    }
                }
            }
        });
    if let Some(key) = clicked {
        state.select(key);
    }
}

/// Group title and project path (full screen only).
fn header(ui: &mut Ui, group: &Group<'_>, view: &View<'_>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, metrics::GROUP_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);
    let baseline = rect.bottom() - 8.0;
    let title = painter.text(
        pos2(rect.left() + metrics::PAD_X, baseline),
        Align2::LEFT_BOTTOM,
        group.title,
        font(Face::UiSemibold, type_size::SECONDARY),
        view.c(|p| p.muted),
    );
    let Some(root) = group.root else {
        return;
    };
    let path = display_path(root);
    let path_font = font(Face::Ui, type_size::SECONDARY);
    let left = title.right() + 10.0;
    let available = rect.right() - metrics::PAD_X - left;
    let full_width = painter
        .layout_no_wrap(path.clone(), path_font.clone(), view.c(|p| p.faint))
        .size()
        .x;
    let text = if full_width <= available || full_width <= 0.0 {
        path
    } else {
        let chars = path.chars().count() as f32;
        truncate_middle(
            &path,
            (chars * available / full_width).floor().max(4.0) as usize,
        )
    };
    painter.text(
        pos2(left, baseline),
        Align2::LEFT_BOTTOM,
        text,
        path_font,
        view.c(|p| p.faint),
    );
}
