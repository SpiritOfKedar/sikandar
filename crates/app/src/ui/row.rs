//! One list row.
//!
//! Compact: a kind tile, the title over a secondary line, and the port over
//! its uptime on the trailing edge. Full screen: a table row with the same
//! tile and title plus every column. On the selected row the actions fade in
//! beside the trailing edge. The row draws no highlight of its own: the list
//! draws one selection pill that glides between rows.

use egui::{pos2, vec2, Align2, Color32, Id, Painter, Rect, Sense, Ui};
use egui_phosphor::regular as icon;
use sikandar_core::{format, PortEntry};

use super::widgets::{self, addresses, exe_stem, primary_text, subtitle, truncated};
use super::{Action, View};
use crate::state::State;
use crate::theme::{metrics, motion, type_size, Face};

/// Left and right padding of row content: the pill inset plus its padding.
pub(super) const CONTENT_INSET: f32 = metrics::INSET + 12.0;
/// Gap between elements in a row.
const GAP: f32 = 12.0;
/// Gap between the circular actions.
const ACTION_GAP: f32 = 4.0;
/// Width of the four row actions.
const ACTIONS_WIDTH: f32 = 4.0 * metrics::ICON_BUTTON + 3.0 * ACTION_GAP;
/// The name column never shrinks below this; optional columns go first.
const MIN_NAME: f32 = 200.0;

/// A table column in full-screen mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Col {
    Port,
    Name,
    Kind,
    Process,
    Pid,
    Address,
    Memory,
    Cpu,
    Uptime,
}

impl Col {
    fn title(self) -> &'static str {
        match self {
            Col::Port => "Port",
            Col::Name => "Name",
            Col::Kind => "Kind",
            Col::Process => "Process",
            Col::Pid => "PID",
            Col::Address => "Address",
            Col::Memory => "Memory",
            Col::Cpu => "CPU",
            Col::Uptime => "Uptime",
        }
    }

    /// Fixed width (the name column takes what is left).
    fn width(self) -> f32 {
        match self {
            Col::Port => 72.0,
            Col::Name => MIN_NAME,
            Col::Kind => 96.0,
            Col::Process => 110.0,
            Col::Pid => 70.0,
            Col::Address => 120.0,
            Col::Memory => 84.0,
            Col::Cpu => 60.0,
            Col::Uptime => 70.0,
        }
    }

    fn right_aligned(self) -> bool {
        matches!(self, Col::Memory | Col::Cpu | Col::Uptime)
    }
}

/// A positioned column.
#[derive(Debug, Clone, Copy)]
pub(super) struct Column {
    pub col: Col,
    pub left: f32,
    pub width: f32,
}

/// Lays out the table columns across `[left, right)`, leaving room for the
/// actions on the right. Columns that do not fit are dropped, least useful
/// first.
pub(super) fn columns(left: f32, right: f32) -> Vec<Column> {
    let all = [
        Col::Port,
        Col::Name,
        Col::Kind,
        Col::Process,
        Col::Pid,
        Col::Address,
        Col::Memory,
        Col::Cpu,
        Col::Uptime,
    ];
    let drop_order = [
        Col::Cpu,
        Col::Memory,
        Col::Address,
        Col::Process,
        Col::Pid,
        Col::Kind,
    ];
    let available = right - left - ACTIONS_WIDTH - GAP;
    let mut cols: Vec<Col> = all.to_vec();
    let fixed = |cols: &[Col]| -> f32 {
        cols.iter()
            .filter(|c| **c != Col::Name)
            .map(|c| c.width() + GAP)
            .sum()
    };
    for victim in drop_order {
        if available - fixed(&cols) >= MIN_NAME {
            break;
        }
        cols.retain(|c| *c != victim);
    }
    let name_width = (available - fixed(&cols)).max(MIN_NAME);
    let mut x = left;
    cols.into_iter()
        .map(|col| {
            let width = if col == Col::Name {
                name_width
            } else {
                col.width()
            };
            let column = Column {
                col,
                left: x,
                width,
            };
            x += width + GAP;
            column
        })
        .collect()
}

/// Draws the column titles of the full-screen table.
pub(super) fn table_header(ui: &mut Ui, view: &View<'_>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, metrics::TABLE_HEADER), Sense::hover());
    let painter = ui.painter_at(rect);
    let y = rect.center().y + 2.0;
    for column in columns(rect.left() + CONTENT_INSET, rect.right() - CONTENT_INSET) {
        let (x, align) = match column.col {
            c if c.right_aligned() => (column.left + column.width, Align2::RIGHT_CENTER),
            Col::Name => (column.left + metrics::TILE_SMALL + GAP, Align2::LEFT_CENTER),
            _ => (column.left, Align2::LEFT_CENTER),
        };
        widgets::text(
            &painter,
            pos2(x, y),
            align,
            column.col.title(),
            Face::UiSemibold,
            type_size::SMALL,
            view.c(|p| p.tertiary),
        );
    }
}

/// Read-only inputs shared by all rows in a frame.
pub(super) struct RowContext<'a> {
    pub state: &'a State,
    pub now_unix: u64,
    pub scroll_to: bool,
}

/// What happened to a row this frame.
pub(super) struct Outcome {
    /// The row itself was clicked (or hovered with a moving pointer).
    pub clicked: bool,
    /// The row's rectangle, when it is the selected row.
    pub selected: Option<Rect>,
}

fn row_height(view: &View<'_>) -> f32 {
    if view.expanded {
        metrics::TABLE_ROW_HEIGHT
    } else {
        metrics::ROW_HEIGHT
    }
}

/// Draws a row.
pub(super) fn show(
    ui: &mut Ui,
    entry: &PortEntry,
    ctx: &RowContext<'_>,
    view: &mut View<'_>,
) -> Outcome {
    let key = entry.key();
    let leaving = ctx.state.leaving_for(key, view.now);
    let (opacity, height) = leave_animation(leaving, row_height(view));
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if height < 0.5 {
        return Outcome {
            clicked: false,
            selected: None,
        };
    }
    let selected = leaving.is_none() && ctx.state.selected() == Some(key);
    if selected && ctx.scroll_to {
        ui.scroll_to_rect(rect.expand2(vec2(0.0, 6.0)), None);
    }
    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let hover_select = leaving.is_none() && response.hovered() && moved && !selected;

    let mut painter = ui.painter_at(rect);
    painter.multiply_opacity(opacity);

    // Press: the pill darkens the instant the pointer goes down.
    let pressed = widgets::press(ui, &response, view);
    if pressed > 0.01 {
        let pill = rect.shrink2(vec2(metrics::INSET, 2.0));
        painter.rect_filled(
            pill,
            metrics::RADIUS,
            view.c(|p| p.hover).gamma_multiply(pressed),
        );
    }

    let confirming = ctx.state.is_confirming(key) && leaving.is_none();
    if !confirming {
        // So the confirmation grows in again next time.
        crate::motion::reset(ui.ctx(), Id::NULL.with(("confirm", key)), 0.0);
    }
    let reveal_target = selected && !confirming && !ctx.state.is_pending(key);
    let reveal = view.spring(
        ui.ctx(),
        Id::NULL.with(("reveal", key, view.expanded)),
        f32::from(u8::from(reveal_target)),
        motion::HOVER,
    );

    let cells = Cells {
        entry,
        state: ctx.state,
        now_unix: ctx.now_unix,
        y: rect.center().y,
    };
    let inner_right = rect.right() - CONTENT_INSET;
    let actions_right = if view.expanded {
        inner_right
    } else {
        cells.trailing(&painter, inner_right, view) - GAP
    };
    let zone = Rect::from_min_max(
        pos2(actions_right - ACTIONS_WIDTH, rect.top()),
        pos2(actions_right, rect.bottom()),
    );
    if view.expanded {
        cells.table(ui, &painter, rect, view);
    } else {
        let text_right = if reveal > 0.01 || confirming {
            zone.left() - GAP
        } else {
            actions_right
        };
        cells.compact(ui, &painter, rect, text_right, view);
    }

    if confirming {
        confirm_pill(ui, &painter, zone, entry, view);
    } else if reveal > 0.01 {
        action_buttons(ui, &painter, zone, entry, reveal, view);
    }

    if response.double_clicked() {
        view.actions.push(Action::Open(key));
    }
    Outcome {
        clicked: response.clicked() || hover_select,
        selected: selected.then_some(rect),
    }
}

/// What a row draws, independent of the mode.
struct Cells<'a> {
    entry: &'a PortEntry,
    state: &'a State,
    now_unix: u64,
    y: f32,
}

impl Cells<'_> {
    /// Port over uptime, right-aligned at `right`. Returns the block's left edge.
    fn trailing(&self, painter: &Painter, right: f32, view: &View<'_>) -> f32 {
        let port = widgets::text(
            painter,
            pos2(right, self.y - 9.5),
            Align2::RIGHT_CENTER,
            format!(":{}", self.entry.port),
            Face::Ui,
            type_size::PRIMARY,
            view.c(|p| p.text),
        );
        let uptime = widgets::text(
            painter,
            pos2(right, self.y + 10.5),
            Align2::RIGHT_CENTER,
            self.uptime(),
            Face::Ui,
            type_size::SMALL,
            view.c(|p| p.tertiary),
        );
        port.left().min(uptime.left())
    }

    fn compact(&self, ui: &mut Ui, painter: &Painter, rect: Rect, right: f32, view: &View<'_>) {
        let left = rect.left() + CONTENT_INSET;
        let tile = Rect::from_center_size(
            pos2(left + metrics::TILE / 2.0, self.y),
            vec2(metrics::TILE, metrics::TILE),
        );
        widgets::tile(painter, tile, self.entry.kind, view);
        let text_left = tile.right() + GAP;
        self.title(
            ui,
            painter,
            text_left,
            right,
            self.y - 9.5,
            type_size::PRIMARY,
            rect,
            view,
        );
        let second = self.status(view).unwrap_or_else(|| {
            widgets::job(
                subtitle(self.entry),
                Face::Ui,
                type_size::SECONDARY,
                view.c(|p| p.secondary),
            )
        });
        widgets::paint(
            painter,
            pos2(text_left, self.y + 10.5),
            Align2::LEFT_CENTER,
            truncated(second, right - text_left),
        );
    }

    fn table(&self, ui: &mut Ui, painter: &Painter, rect: Rect, view: &View<'_>) {
        let entry = self.entry;
        let secondary = view.c(|p| p.secondary);
        for column in columns(rect.left() + CONTENT_INSET, rect.right() - CONTENT_INSET) {
            let right = column.left + column.width;
            let cell = |value: String, face: Face, color: Color32| {
                let job = truncated(
                    widgets::job(value, face, type_size::SECONDARY, color),
                    column.width,
                );
                let (x, align) = if column.col.right_aligned() {
                    (right, Align2::RIGHT_CENTER)
                } else {
                    (column.left, Align2::LEFT_CENTER)
                };
                widgets::paint(painter, pos2(x, self.y), align, job);
            };
            match column.col {
                Col::Port => {
                    widgets::text(
                        painter,
                        pos2(column.left, self.y),
                        Align2::LEFT_CENTER,
                        format!(":{}", entry.port),
                        Face::Ui,
                        type_size::PRIMARY,
                        view.c(|p| p.text),
                    );
                }
                Col::Name => {
                    let tile = Rect::from_center_size(
                        pos2(column.left + metrics::TILE_SMALL / 2.0, self.y),
                        vec2(metrics::TILE_SMALL, metrics::TILE_SMALL),
                    );
                    widgets::tile(painter, tile, entry.kind, view);
                    let left = tile.right() + GAP;
                    let mut name_right = right;
                    if let Some(job) = self.status(view) {
                        let status = widgets::paint(
                            painter,
                            pos2(right, self.y),
                            Align2::RIGHT_CENTER,
                            truncated(job, (right - left) / 2.0),
                        );
                        name_right = status.left() - GAP;
                    }
                    self.title(
                        ui,
                        painter,
                        left,
                        name_right,
                        self.y,
                        type_size::PRIMARY,
                        rect,
                        view,
                    );
                }
                Col::Kind => match entry.kind.tag() {
                    Some(_) => cell(entry.kind.label().to_owned(), Face::Ui, secondary),
                    None => cell("–".to_owned(), Face::Ui, view.c(|p| p.tertiary)),
                },
                Col::Process => cell(exe_stem(&entry.process_name), Face::Ui, secondary),
                Col::Pid => cell(entry.pid.to_string(), Face::Ui, secondary),
                Col::Address => cell(addresses(entry), Face::Ui, secondary),
                Col::Memory => cell(format::bytes(entry.memory_bytes), Face::Ui, secondary),
                Col::Cpu => cell(format!("{:.1}%", entry.cpu_percent), Face::Ui, secondary),
                Col::Uptime => cell(self.uptime(), Face::Ui, view.c(|p| p.tertiary)),
            }
        }
    }

    /// The title, truncated to `[left, right)` and centred on `y`, then a
    /// shield when stopping it needs elevation.
    #[expect(clippy::too_many_arguments, reason = "layout inputs of one line")]
    fn title(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        left: f32,
        right: f32,
        y: f32,
        size: f32,
        row: Rect,
        view: &View<'_>,
    ) {
        let shield = if self.entry.needs_elevation {
            22.0
        } else {
            0.0
        };
        let title = widgets::paint(
            painter,
            pos2(left, y),
            Align2::LEFT_CENTER,
            truncated(
                widgets::job(
                    primary_text(self.entry),
                    Face::UiSemibold,
                    size,
                    view.c(|p| p.text),
                ),
                right - left - shield,
            ),
        );
        if self.entry.needs_elevation {
            let center = pos2(title.right() + 12.0, y);
            widgets::glyph(
                painter,
                center,
                icon::SHIELD_WARNING,
                14.0,
                view.c(|p| p.tertiary),
            );
            let area = Rect::from_center_size(center, vec2(18.0, 18.0)).intersect(row);
            let _ = ui
                .interact(
                    area,
                    Id::NULL.with(("shield", self.entry.key())),
                    Sense::hover(),
                )
                .on_hover_text("Needs admin to stop");
        }
    }

    /// `Stopping…` or an inline error, if any.
    fn status(&self, view: &View<'_>) -> Option<egui::text::LayoutJob> {
        let key = self.entry.key();
        if self.state.is_pending(key) {
            Some(widgets::job(
                "Stopping…",
                Face::Ui,
                type_size::SECONDARY,
                view.c(|p| p.secondary),
            ))
        } else {
            self.state.error(key).map(|error| {
                widgets::job(error, Face::Ui, type_size::SECONDARY, view.c(|p| p.danger))
            })
        }
    }

    fn uptime(&self) -> String {
        self.entry
            .uptime_secs(self.now_unix)
            .map_or_else(|| "–".to_owned(), format::uptime)
    }
}

/// Opacity and height of a row of `full` height that is fading out and
/// collapsing.
fn leave_animation(leaving: Option<f32>, full: f32) -> (f32, f32) {
    let Some(t) = leaving else {
        return (1.0, full);
    };
    let fade = ease_out((t / motion::FADE).min(1.0));
    let collapse = ease_out(((t - motion::FADE) / motion::COLLAPSE).clamp(0.0, 1.0));
    (1.0 - fade, full * (1.0 - collapse))
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn action_buttons(
    ui: &mut Ui,
    painter: &Painter,
    zone: Rect,
    entry: &PortEntry,
    reveal: f32,
    view: &mut View<'_>,
) {
    let key = entry.key();
    let kill_tip = if entry.needs_elevation {
        "Stop (needs admin)   Ctrl+K"
    } else {
        "Stop   Ctrl+K"
    };
    let buttons = [
        (
            icon::ARROW_SQUARE_OUT,
            "Open in browser   Enter",
            Action::Open(key),
        ),
        (
            icon::FOLDER_OPEN,
            "Open folder   Ctrl+O",
            Action::OpenFolder(key),
        ),
        (icon::LINK_SIMPLE, "Copy URL   Ctrl+C", Action::CopyUrl(key)),
        (icon::STOP, kill_tip, Action::Kill(key)),
    ];
    // The buttons slide in a few points from the trailing edge as they fade.
    let slide = (1.0 - reveal) * 8.0;
    for (i, (glyph, tip, action)) in buttons.into_iter().enumerate() {
        let x = zone.left()
            + slide
            + metrics::ICON_BUTTON / 2.0
            + i as f32 * (metrics::ICON_BUTTON + ACTION_GAP);
        let id = Id::NULL.with(("row-action", key, i));
        let center = pos2(x, zone.center().y);
        if widgets::icon_button(ui, painter, center, glyph, tip, id, reveal, view).clicked() {
            view.actions.push(action);
        }
    }
}

fn confirm_pill(
    ui: &mut Ui,
    painter: &Painter,
    zone: Rect,
    entry: &PortEntry,
    view: &mut View<'_>,
) {
    let key = entry.key();
    let (label, fill, ink) = if entry.needs_elevation {
        (
            "Relaunch as admin",
            view.c(|p| p.accent),
            view.c(|p| p.on_accent),
        )
    } else {
        ("Kill tree?", view.c(|p| p.danger), view.c(|p| p.on_danger))
    };
    // Grows in from the trailing edge on a spring.
    let grow = view.spring(
        ui.ctx(),
        Id::NULL.with(("confirm", key)),
        1.0,
        motion::HOVER,
    );
    let galley = painter.layout_job(widgets::job(
        label,
        Face::UiSemibold,
        type_size::SECONDARY,
        ink.gamma_multiply(grow),
    ));
    let size = vec2(galley.size().x + 24.0, 30.0);
    let pill = Rect::from_min_size(
        pos2(zone.right() - size.x, zone.center().y - size.y / 2.0),
        size,
    );
    let shown = Rect::from_min_max(
        pos2(egui::lerp(pill.right()..=pill.left(), grow), pill.top()),
        pill.max,
    );
    let response = ui.interact(pill, Id::NULL.with(("confirm-hit", key)), Sense::click());
    let pressed = widgets::press(ui, &response, view);
    painter.rect_filled(
        shown,
        size.y / 2.0,
        fill.gamma_multiply(grow * (1.0 - 0.15 * pressed)),
    );
    painter.galley(
        pos2(pill.left() + 12.0, pill.center().y - galley.size().y / 2.0),
        galley,
        Color32::PLACEHOLDER,
    );
    if response.clicked() {
        view.actions.push(Action::Kill(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leave_animation_fades_then_collapses() {
        let full = metrics::ROW_HEIGHT;
        assert_eq!(leave_animation(None, full), (1.0, full));
        let (opacity, height) = leave_animation(Some(motion::FADE), full);
        assert!(opacity.abs() < 1e-6);
        assert!((height - full).abs() < 1e-6);
        let (_, gone) = leave_animation(Some(motion::FADE + motion::COLLAPSE), full);
        assert!(gone.abs() < 1e-6);
    }

    #[test]
    fn narrow_tables_drop_optional_columns_first() {
        let wide: Vec<Col> = columns(0.0, 2000.0).iter().map(|c| c.col).collect();
        assert_eq!(wide.len(), 9);
        let narrow: Vec<Col> = columns(0.0, 700.0).iter().map(|c| c.col).collect();
        assert!(narrow.contains(&Col::Port) && narrow.contains(&Col::Name));
        assert!(!narrow.contains(&Col::Cpu));
        let name = columns(0.0, 700.0)
            .into_iter()
            .find(|c| c.col == Col::Name)
            .map(|c| c.width);
        assert!(name.is_some_and(|w| w >= MIN_NAME));
    }
}
