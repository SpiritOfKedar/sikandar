//! The scrollable list. One selection pill glides between rows on a spring
//! instead of each row drawing its own highlight.

use egui::layers::ShapeIdx;
use egui::{pos2, Id, Rect, ScrollArea, Shape, Ui};

use super::{row, ScrollEdges, View};
use crate::state::State;
use crate::theme::{metrics, motion};

/// Space above the first and below the last row.
const END_PADDING: f32 = 6.0;

/// Draws all groups. Clicking a row selects it. Returns where the content is
/// scrolled, for the bars' edge lines.
pub(super) fn show(
    ui: &mut Ui,
    state: &mut State,
    view: &mut View<'_>,
    scroll_to_selection: bool,
) -> ScrollEdges {
    let mut clicked = None;
    if view.expanded {
        row::table_header(ui, view);
    }
    let output = ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let origin = ui.min_rect().top();
            let pill = ui.painter().add(Shape::Noop);
            ui.add_space(END_PADDING);
            let now_unix = sikandar_core::format::unix_now();
            let mut selected = None;
            // A flat list in both modes: rows are sorted by project and show
            // the project as their title.
            for group in state.groups() {
                for entry in &group.rows {
                    let ctx = row::RowContext {
                        state,
                        now_unix,
                        scroll_to: scroll_to_selection,
                    };
                    let outcome = row::show(ui, entry, &ctx, view);
                    if outcome.clicked {
                        clicked = Some(entry.key());
                    }
                    selected = outcome.selected.or(selected);
                }
            }
            ui.add_space(END_PADDING);
            selection_pill(ui, pill, origin, selected, view);
        });
    if let Some(key) = clicked {
        state.select(key);
    }
    let offset = output.state.clamped_offset().y;
    ScrollEdges {
        under_top: offset > 0.5,
        under_bottom: offset + output.inner_rect.height() < output.content_size.y - 0.5,
    }
}

/// Paints the selection pill into the slot reserved under the rows. Its top
/// and bottom spring towards the selected row (in content coordinates, so
/// scrolling does not animate it); it fades out where the selection disappears
/// and fades in, without travelling, where one appears.
fn selection_pill(ui: &Ui, slot: ShapeIdx, origin: f32, target: Option<Rect>, view: &View<'_>) {
    let ctx = ui.ctx();
    let id = Id::NULL.with(("selection", view.expanded));
    let shown = view.spring(
        ctx,
        id.with("shown"),
        f32::from(u8::from(target.is_some())),
        motion::HOVER,
    );
    let goal = match target {
        Some(rect) => {
            let goal = (rect.top() - origin, rect.bottom() - origin);
            ctx.data_mut(|d| d.insert_temp(id.with("last"), goal));
            if shown < 0.05 {
                crate::motion::reset(ctx, id.with("top"), goal.0);
                crate::motion::reset(ctx, id.with("bottom"), goal.1);
            }
            goal
        }
        None => match ctx.data(|d| d.get_temp::<(f32, f32)>(id.with("last"))) {
            Some(last) => last,
            None => return,
        },
    };
    if shown < 0.01 {
        return;
    }
    let top = view.spring(ctx, id.with("top"), goal.0, motion::SELECT);
    let bottom = view.spring(ctx, id.with("bottom"), goal.1, motion::SELECT);
    let x = ui.max_rect().x_range();
    let rect = Rect::from_min_max(
        pos2(x.min + metrics::INSET, origin + top + 2.0),
        pos2(x.max - metrics::INSET, origin + bottom - 2.0),
    );
    let fill = view.c(|p| p.selected).gamma_multiply(shown);
    ui.painter()
        .set(slot, Shape::rect_filled(rect, metrics::RADIUS, fill));
}
