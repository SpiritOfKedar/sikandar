//! One list row.
//!
//! Compact: port, kind tag, name and uptime; `process · PID` and the actions
//! appear on the hovered or selected row only. Full screen: a table row with
//! every column, and the actions on the hovered or selected row.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Sense, Ui};
use egui_phosphor::regular as icon;
use sikandar_core::{format, PortEntry};

use super::widgets::{self, addresses, exe_stem, primary_text};
use super::{Action, View};
use crate::state::State;
use crate::theme::{font, metrics, motion, type_size, Face};

/// Width of the port column (`:65535`).
const PORT_COLUMN: f32 = 84.0;
/// Width of the kind-tag column.
const TAG_COLUMN: f32 = 72.0;
/// Gap between text and the next element.
const GAP: f32 = 14.0;
/// Width of the four row actions.
const ACTIONS_WIDTH: f32 = 4.0 * metrics::ICON_BUTTON;
/// The name column never shrinks below this; optional columns go first.
const MIN_NAME: f32 = 160.0;

/// A table column in full-screen mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Col {
    Port,
    Kind,
    Name,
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
            Col::Port => "PORT",
            Col::Kind => "KIND",
            Col::Name => "NAME",
            Col::Process => "PROCESS",
            Col::Pid => "PID",
            Col::Address => "ADDRESS",
            Col::Memory => "MEMORY",
            Col::Cpu => "CPU",
            Col::Uptime => "UPTIME",
        }
    }

    /// Fixed width (the name column takes what is left).
    fn width(self) -> f32 {
        match self {
            Col::Port => PORT_COLUMN,
            Col::Kind => TAG_COLUMN,
            Col::Name => MIN_NAME,
            Col::Process => 120.0,
            Col::Pid => 72.0,
            Col::Address => 130.0,
            Col::Memory => 90.0,
            Col::Cpu => 64.0,
            Col::Uptime => 72.0,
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
        Col::Kind,
        Col::Name,
        Col::Process,
        Col::Pid,
        Col::Address,
        Col::Memory,
        Col::Cpu,
        Col::Uptime,
    ];
    let drop_order = [Col::Cpu, Col::Memory, Col::Address, Col::Process, Col::Pid];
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
    let small = font(Face::Ui, type_size::SMALL);
    for column in columns(rect.left() + metrics::PAD_X, rect.right() - metrics::PAD_X) {
        let (x, align) = if column.col.right_aligned() {
            (column.left + column.width, Align2::RIGHT_CENTER)
        } else {
            (column.left, Align2::LEFT_CENTER)
        };
        painter.text(
            pos2(x, rect.center().y),
            align,
            column.col.title(),
            small.clone(),
            view.c(|p| p.faint),
        );
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, view.c(|p| p.border)),
    );
}

/// Read-only inputs shared by all rows in a frame.
pub(super) struct RowContext<'a> {
    pub state: &'a State,
    pub now_unix: u64,
    pub scroll_to: bool,
}

/// Draws a row. Returns true when the row itself was clicked.
pub(super) fn show(
    ui: &mut Ui,
    entry: &PortEntry,
    ctx: &RowContext<'_>,
    view: &mut View<'_>,
) -> bool {
    let key = entry.key();
    let leaving = ctx.state.leaving_for(key, view.now);
    let (opacity, height) = leave_animation(leaving);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if height < 0.5 {
        return false;
    }
    let selected = leaving.is_none() && ctx.state.selected() == Some(key);
    if selected && ctx.scroll_to {
        ui.scroll_to_rect(rect, None);
    }
    let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    let hover_select = leaving.is_none() && response.hovered() && moved && !selected;

    let mut painter = ui.painter_at(rect);
    painter.multiply_opacity(opacity);
    let active = selected || (leaving.is_none() && response.hovered());
    if selected {
        painter.rect_filled(rect, 0, view.c(|p| p.selected));
        let bar = Rect::from_min_size(rect.min, vec2(metrics::ACCENT_BAR, rect.height()));
        painter.rect_filled(bar, 0, view.c(|p| p.accent));
    } else if active {
        painter.rect_filled(rect, 0, view.c(|p| p.surface));
    }

    let zone_right = rect.right() - metrics::PAD_X;
    let zone = Rect::from_min_max(
        pos2(zone_right - ACTIONS_WIDTH, rect.top()),
        pos2(zone_right, rect.bottom()),
    );
    let cells = Cells {
        entry,
        state: ctx.state,
        now_unix: ctx.now_unix,
        y: rect.center().y,
    };
    if view.expanded {
        cells.table(ui, &painter, rect, view);
    } else {
        cells.compact(ui, &painter, rect, zone, active, view);
    }

    if ctx.state.is_confirming(key) && leaving.is_none() {
        confirm_pill(ui, &painter, zone, entry, view);
    } else if active && leaving.is_none() && !ctx.state.is_pending(key) {
        action_buttons(ui, &painter, zone, entry, view);
    } else if !view.expanded {
        uptime(&painter, zone.right(), cells.y, entry, ctx.now_unix, view);
    }

    if response.double_clicked() {
        view.actions.push(Action::Open(key));
    }
    response.clicked() || hover_select
}

/// What a row draws, independent of the mode.
struct Cells<'a> {
    entry: &'a PortEntry,
    state: &'a State,
    now_unix: u64,
    y: f32,
}

impl Cells<'_> {
    fn compact(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        rect: Rect,
        zone: Rect,
        active: bool,
        view: &View<'_>,
    ) {
        let x = rect.left() + metrics::PAD_X;
        self.port(painter, x, view);
        if let Some(tag) = self.entry.kind.tag() {
            widgets::tag(painter, pos2(x + PORT_COLUMN, self.y), tag, view);
        }
        // Process · PID only where it helps: on the active row, or a status.
        let status = self.status(view);
        let secondary = status.or_else(|| active.then(|| self.process_and_pid(view)));
        let name_left = x + PORT_COLUMN + TAG_COLUMN;
        let mut name_right = zone.left() - GAP;
        if let Some(job) = secondary {
            let galley = painter.layout_job(job);
            let left = zone.left() - GAP - galley.size().x;
            painter.galley(
                pos2(left, self.y - galley.size().y / 2.0),
                galley,
                view.c(|p| p.muted),
            );
            name_right = left - GAP;
        }
        self.name(ui, painter, name_left, name_right, rect, view);
    }

    fn table(&self, ui: &mut Ui, painter: &Painter, rect: Rect, view: &View<'_>) {
        let entry = self.entry;
        let mono = font(Face::Mono, type_size::SECONDARY);
        let ui_font = font(Face::Ui, type_size::SECONDARY);
        for column in columns(rect.left() + metrics::PAD_X, rect.right() - metrics::PAD_X) {
            let right = column.left + column.width;
            let text = |text: String, font_id: FontId| {
                let job = single_line(text, font_id, view.c(|p| p.muted), column.width);
                let galley = painter.layout_job(job);
                let x = if column.col.right_aligned() {
                    right - galley.size().x
                } else {
                    column.left
                };
                painter.galley(
                    pos2(x, self.y - galley.size().y / 2.0),
                    galley,
                    view.c(|p| p.muted),
                );
            };
            match column.col {
                Col::Port => self.port(painter, column.left, view),
                Col::Kind => {
                    if let Some(tag) = entry.kind.tag() {
                        widgets::tag(painter, pos2(column.left, self.y), tag, view);
                    }
                }
                Col::Name => {
                    let mut name_right = right;
                    if let Some(job) = self.status(view) {
                        let galley = painter.layout_job(job);
                        let left = right - galley.size().x;
                        painter.galley(
                            pos2(left, self.y - galley.size().y / 2.0),
                            galley,
                            view.c(|p| p.muted),
                        );
                        name_right = left - GAP;
                    }
                    self.name(ui, painter, column.left, name_right, rect, view);
                }
                Col::Process => text(exe_stem(&entry.process_name), ui_font.clone()),
                Col::Pid => text(entry.pid.to_string(), mono.clone()),
                Col::Address => text(addresses(entry), ui_font.clone()),
                Col::Memory => text(format::bytes(entry.memory_bytes), mono.clone()),
                Col::Cpu => text(format!("{:.1}%", entry.cpu_percent), mono.clone()),
                Col::Uptime => uptime(painter, right, self.y, entry, self.now_unix, view),
            }
        }
    }

    fn port(&self, painter: &Painter, x: f32, view: &View<'_>) {
        painter.text(
            pos2(x, self.y),
            Align2::LEFT_CENTER,
            format!(":{}", self.entry.port),
            font(Face::MonoSemibold, type_size::PORT),
            view.c(|p| p.text),
        );
    }

    /// The name, truncated to `[left, right)`, then a shield if killing needs
    /// elevation.
    fn name(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        left: f32,
        right: f32,
        row: Rect,
        view: &View<'_>,
    ) {
        let shield = if self.entry.needs_elevation {
            22.0
        } else {
            0.0
        };
        let galley = painter.layout_job(single_line(
            primary_text(self.entry),
            font(Face::Ui, type_size::PRIMARY),
            view.c(|p| p.text),
            (right - left - shield).max(0.0),
        ));
        let name_right = left + galley.size().x;
        painter.galley(
            pos2(left, self.y - galley.size().y / 2.0),
            galley,
            view.c(|p| p.text),
        );
        if self.entry.needs_elevation {
            painter
                .text(
                    pos2(name_right + 8.0, self.y),
                    Align2::LEFT_CENTER,
                    icon::SHIELD_WARNING,
                    font(Face::Icon, type_size::SECONDARY + 1.0),
                    view.c(|p| p.muted),
                )
                .on_hover_hint(ui, row, "Needs admin to kill");
        }
    }

    /// `Killing…` or an inline error, if any.
    fn status(&self, view: &View<'_>) -> Option<LayoutJob> {
        let key = self.entry.key();
        let ui_font = font(Face::Ui, type_size::SECONDARY);
        if self.state.is_pending(key) {
            Some(LayoutJob::simple_singleline(
                "Killing…".to_owned(),
                ui_font,
                view.c(|p| p.muted),
            ))
        } else {
            self.state.error(key).map(|error| {
                LayoutJob::simple_singleline(error.to_owned(), ui_font, view.c(|p| p.danger))
            })
        }
    }

    fn process_and_pid(&self, view: &View<'_>) -> LayoutJob {
        let entry = self.entry;
        let muted = view.c(|p| p.muted);
        let ui_font = font(Face::Ui, type_size::SECONDARY);
        let format = |font_id: FontId, color: Color32| TextFormat {
            font_id,
            color,
            ..Default::default()
        };
        let mut job = LayoutJob::default();
        let stem = exe_stem(&entry.process_name);
        // The name column already shows the executable for unrecognised processes.
        if stem != primary_text(entry) {
            job.append(&stem, 0.0, format(ui_font.clone(), muted));
            job.append(" · ", 0.0, format(ui_font, view.c(|p| p.faint)));
        }
        job.append(
            &entry.pid.to_string(),
            0.0,
            format(font(Face::Mono, type_size::SECONDARY), muted),
        );
        job
    }
}

/// Opacity and height of a row that is fading out and collapsing.
fn leave_animation(leaving: Option<f32>) -> (f32, f32) {
    let Some(t) = leaving else {
        return (1.0, metrics::ROW_HEIGHT);
    };
    let fade = ease_out((t / motion::FADE).min(1.0));
    let collapse = ease_out(((t - motion::FADE) / motion::COLLAPSE).clamp(0.0, 1.0));
    (1.0 - fade, metrics::ROW_HEIGHT * (1.0 - collapse))
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn single_line(text: String, font_id: FontId, color: Color32, max_width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(
        text,
        TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job
}

fn uptime(
    painter: &Painter,
    right: f32,
    y: f32,
    entry: &PortEntry,
    now_unix: u64,
    view: &View<'_>,
) {
    let text = entry
        .uptime_secs(now_unix)
        .map_or_else(|| "–".to_owned(), format::uptime);
    painter.text(
        pos2(right, y),
        Align2::RIGHT_CENTER,
        text,
        font(Face::Mono, type_size::SECONDARY),
        view.c(|p| p.faint),
    );
}

fn action_buttons(
    ui: &mut Ui,
    painter: &Painter,
    zone: Rect,
    entry: &PortEntry,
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
        (icon::STOP_CIRCLE, kill_tip, Action::Kill(key)),
    ];
    for (i, (glyph, tip, action)) in buttons.into_iter().enumerate() {
        let left = zone.left() + i as f32 * metrics::ICON_BUTTON;
        let hit = Rect::from_center_size(
            pos2(left + metrics::ICON_BUTTON / 2.0, zone.center().y),
            vec2(metrics::ICON_BUTTON, metrics::ICON_BUTTON),
        );
        let id = ui.scope_id().with(("row-action", key, i));
        if widgets::icon_button(ui, painter, hit, glyph, tip, id, view).clicked() {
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
    let (label, fill, ink) = if entry.needs_elevation {
        (
            "Relaunch as admin",
            view.c(|p| p.accent),
            view.c(|p| p.on_accent),
        )
    } else {
        ("Kill tree?", view.c(|p| p.danger), view.c(|p| p.on_danger))
    };
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        font(Face::UiSemibold, type_size::SMALL),
        ink,
    );
    let size = vec2(galley.size().x + 20.0, 26.0);
    let pill = Rect::from_min_size(
        pos2(zone.right() - size.x, zone.center().y - size.y / 2.0),
        size,
    );
    let response = ui.interact(
        pill,
        ui.scope_id().with(("confirm", entry.key())),
        Sense::click(),
    );
    painter.rect_filled(pill, CornerRadius::same(13), fill);
    painter.galley(
        pos2(pill.left() + 10.0, pill.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    if response.clicked() {
        view.actions.push(Action::Kill(entry.key()));
    }
}

/// Shows a tooltip for a painted (non-widget) area.
trait HoverHint {
    fn on_hover_hint(self, ui: &mut Ui, row: Rect, text: &str);
}

impl HoverHint for Rect {
    fn on_hover_hint(self, ui: &mut Ui, row: Rect, text: &str) {
        let area = self.intersect(row).expand(2.0);
        let _ = ui
            .interact(
                area,
                ui.scope_id()
                    .with(("hint", area.min.x.to_bits(), area.min.y.to_bits())),
                Sense::hover(),
            )
            .on_hover_text(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leave_animation_fades_then_collapses() {
        assert_eq!(leave_animation(None), (1.0, metrics::ROW_HEIGHT));
        let (opacity, height) = leave_animation(Some(motion::FADE));
        assert!(opacity.abs() < 1e-6);
        assert!((height - metrics::ROW_HEIGHT).abs() < 1e-6);
        let (_, gone) = leave_animation(Some(motion::FADE + motion::COLLAPSE));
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
