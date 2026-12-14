//! One 36px list row: port, kind tag, name, process · pid, and uptime or actions.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Sense, Stroke, StrokeKind, Ui,
};
use egui_phosphor::regular as icon;
use sikandar_core::{format, Kind, PortEntry};

use super::{Action, View};
use crate::state::State;
use crate::theme::{font, metrics, motion, type_size, Face};

/// Width reserved for `:65535`.
const PORT_COLUMN: f32 = 62.0;
/// Width reserved for the kind tag.
const TAG_COLUMN: f32 = 50.0;
/// Gap between text columns.
const GAP: f32 = 12.0;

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

    let y = rect.center().y;
    let x = rect.left() + metrics::PAD_X;
    painter.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        format!(":{}", entry.port),
        font(Face::MonoSemibold, type_size::PORT),
        view.c(|p| p.text),
    );
    if let Some(tag) = entry.kind.tag() {
        draw_tag(&painter, pos2(x + PORT_COLUMN, y), tag, view);
    }

    let zone_right = rect.right() - metrics::PAD_X;
    let zone_left = zone_right - 4.0 * metrics::ICON_BUTTON;
    let secondary = secondary_text(entry, ctx.state, view);
    let secondary_galley = painter.layout_job(secondary);
    let secondary_pos = pos2(
        zone_left - GAP - secondary_galley.size().x,
        y - secondary_galley.size().y / 2.0,
    );
    if entry.needs_elevation {
        painter
            .text(
                pos2(secondary_pos.x - 4.0, y),
                Align2::RIGHT_CENTER,
                icon::SHIELD,
                font(Face::Icon, type_size::SECONDARY),
                view.c(|p| p.muted),
            )
            .on_hover_hint(ui, rect, "Needs admin to kill");
    }
    let name_left = x + PORT_COLUMN + TAG_COLUMN;
    let name_width =
        (secondary_pos.x - GAP - name_left - if entry.needs_elevation { 16.0 } else { 0.0 })
            .max(0.0);
    let name = painter.layout_job(single_line(
        primary_text(entry),
        font(Face::Ui, type_size::PRIMARY),
        view.c(|p| p.text),
        name_width,
    ));
    painter.galley(
        pos2(name_left, y - name.size().y / 2.0),
        name,
        view.c(|p| p.text),
    );
    painter.galley(secondary_pos, secondary_galley, view.c(|p| p.muted));

    let zone = Rect::from_min_max(pos2(zone_left, rect.top()), pos2(zone_right, rect.bottom()));
    if leaving.is_some() {
        uptime(&painter, zone, entry, ctx.now_unix, view);
    } else if ctx.state.is_confirming(key) {
        confirm_pill(ui, &painter, zone, entry, view);
    } else if active && !ctx.state.is_pending(key) {
        action_buttons(ui, &painter, zone, entry, view);
    } else {
        uptime(&painter, zone, entry, ctx.now_unix, view);
    }

    if response.double_clicked() {
        view.actions.push(Action::Open(key));
    }
    response.clicked() || hover_select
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

fn primary_text(entry: &PortEntry) -> String {
    match (&entry.project, entry.kind) {
        (Some(project), _) => project.name.clone(),
        (None, Kind::Unknown) => exe_stem(&entry.process_name),
        (None, kind) => kind.label().to_owned(),
    }
}

fn exe_stem(name: &str) -> String {
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
        .to_owned()
}

fn secondary_text(entry: &PortEntry, state: &State, view: &View<'_>) -> LayoutJob {
    let key = entry.key();
    let ui_font = font(Face::Ui, type_size::SECONDARY);
    let mut job = LayoutJob::default();
    let format = |font_id: FontId, color: Color32| TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    if state.is_pending(key) {
        job.append("Killing…", 0.0, format(ui_font, view.c(|p| p.muted)));
    } else if let Some(error) = state.error(key) {
        job.append(error, 0.0, format(ui_font, view.c(|p| p.danger)));
    } else {
        let muted = view.c(|p| p.muted);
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
    }
    job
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

fn draw_tag(painter: &Painter, left_center: egui::Pos2, tag: &str, view: &View<'_>) {
    let galley = painter.layout_no_wrap(
        tag.to_owned(),
        font(Face::Ui, type_size::SMALL),
        view.c(|p| p.muted),
    );
    let size = vec2(galley.size().x + 10.0, 18.0);
    let rect = Rect::from_min_size(pos2(left_center.x, left_center.y - size.y / 2.0), size);
    painter.rect_filled(rect, 4, view.c(|p| p.surface));
    painter.rect_stroke(
        rect,
        4,
        Stroke::new(1.0, view.c(|p| p.border)),
        StrokeKind::Inside,
    );
    painter.galley(
        pos2(rect.left() + 5.0, rect.center().y - galley.size().y / 2.0),
        galley,
        view.c(|p| p.muted),
    );
}

fn uptime(painter: &Painter, zone: Rect, entry: &PortEntry, now_unix: u64, view: &View<'_>) {
    let text = entry
        .uptime_secs(now_unix)
        .map_or_else(|| "–".to_owned(), format::uptime);
    painter.text(
        pos2(zone.right(), zone.center().y),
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
        "Kill (needs admin)"
    } else {
        "Kill"
    };
    let buttons = [
        (icon::GLOBE, "Open in browser", Action::Open(key)),
        (icon::FOLDER_OPEN, "Open folder", Action::OpenFolder(key)),
        (icon::COPY, "Copy URL", Action::CopyUrl(key)),
        (icon::X, kill_tip, Action::Kill(key)),
    ];
    for (i, (glyph, tip, action)) in buttons.into_iter().enumerate() {
        let left = zone.left() + i as f32 * metrics::ICON_BUTTON;
        let hit = Rect::from_center_size(
            pos2(left + metrics::ICON_BUTTON / 2.0, zone.center().y),
            vec2(metrics::ICON_BUTTON, metrics::ICON_BUTTON),
        );
        let response = ui
            .interact(
                hit,
                ui.scope_id().with(("row-action", key, i)),
                Sense::click(),
            )
            .on_hover_text(tip);
        let color = if response.hovered() {
            view.c(|p| p.text)
        } else {
            view.c(|p| p.muted)
        };
        if response.hovered() {
            painter.rect_filled(hit.shrink(1.0), 4, view.c(|p| p.border));
        }
        painter.text(
            hit.center(),
            Align2::CENTER_CENTER,
            glyph,
            font(Face::Icon, metrics::ICON),
            color,
        );
        if response.clicked() {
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
    let size = vec2(galley.size().x + 16.0, 20.0);
    let pill = Rect::from_min_size(
        pos2(zone.right() - size.x, zone.center().y - size.y / 2.0),
        size,
    );
    let response = ui.interact(
        pill,
        ui.scope_id().with(("confirm", entry.key())),
        Sense::click(),
    );
    painter.rect_filled(pill, CornerRadius::same(10), fill);
    painter.galley(
        pos2(pill.left() + 8.0, pill.center().y - galley.size().y / 2.0),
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
}
