//! The detail pane for the selected port (full screen only): a centred
//! header, a row of action tiles, then what is known about the process in
//! grouped cards.

use egui::{
    pos2, vec2, Align2, Frame, Label, Margin, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
};
use egui_phosphor::regular as icon;
use sikandar_core::{format, PortEntry};

use super::widgets::{self, addresses, display_path, exe_stem, primary_text, ButtonStyle};
use super::{Action, View};
use crate::state::State;
use crate::theme::{font, type_size, Face};

const TILE_GAP: f32 = 8.0;
/// Inner horizontal padding of a card.
const CARD_PAD: f32 = 14.0;
/// Height of a key-value line in a card.
const LINE_HEIGHT: f32 = 40.0;

/// Draws the pane.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>) {
    let rect = ui.max_rect();
    ui.painter().vline(
        rect.left(),
        rect.y_range(),
        Stroke::new(1.0, view.c(|p| p.separator)),
    );
    let Some(entry) = state.selected_entry() else {
        let painter = ui.painter();
        let center = rect.center();
        widgets::glyph(
            painter,
            pos2(center.x, center.y - 30.0),
            icon::CURSOR_CLICK,
            34.0,
            view.c(|p| p.tertiary),
        );
        widgets::text(
            painter,
            pos2(center.x, center.y + 8.0),
            Align2::CENTER_CENTER,
            "No selection",
            Face::UiSemibold,
            type_size::TITLE,
            view.c(|p| p.secondary),
        );
        return;
    };
    Frame::NONE
        .inner_margin(Margin::symmetric(20, 0))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(28.0);
                    heading(ui, entry, view);
                    ui.add_space(20.0);
                    actions(ui, entry, state, view);
                    if let Some(error) = state.error(entry.key()) {
                        ui.add_space(12.0);
                        ui.add(
                            Label::new(
                                RichText::new(error)
                                    .font(font(Face::Ui, type_size::SECONDARY))
                                    .color(view.c(|p| p.danger)),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(28.0);
                    if container_card(ui, entry, view) {
                        ui.add_space(24.0);
                    }
                    process_card(ui, entry, view);
                    ui.add_space(24.0);
                    location_card(ui, entry, view);
                    ui.add_space(24.0);
                });
        });
}

/// Tile, port, title and subtitle, centred.
fn heading(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 150.0), Sense::hover());
    let painter = ui.painter();
    let x = rect.center().x;
    let tile = Rect::from_center_size(pos2(x, rect.top() + 30.0), vec2(60.0, 60.0));
    widgets::tile(painter, tile, entry.kind, view);
    let port = widgets::text(
        painter,
        pos2(x, tile.bottom() + 12.0),
        Align2::CENTER_TOP,
        format!(":{}", entry.port),
        Face::Display,
        type_size::DISPLAY,
        view.c(|p| p.text),
    );
    let title = widgets::paint(
        painter,
        pos2(x, port.bottom() + 2.0),
        Align2::CENTER_TOP,
        widgets::truncated(
            widgets::job(
                primary_text(entry),
                Face::UiSemibold,
                type_size::TITLE,
                view.c(|p| p.text),
            ),
            width,
        ),
    );
    widgets::paint(
        painter,
        pos2(x, title.bottom() + 3.0),
        Align2::CENTER_TOP,
        widgets::truncated(
            widgets::job(
                widgets::subtitle(entry),
                Face::Ui,
                type_size::SECONDARY,
                view.c(|p| p.secondary),
            ),
            width,
        ),
    );
}

fn actions(ui: &mut Ui, entry: &PortEntry, state: &State, view: &mut View<'_>) {
    let key = entry.key();
    let width = ((ui.available_width() - 3.0 * TILE_GAP) / 4.0).floor();
    let (stop_label, stop_style) = if state.is_pending(key) {
        ("Stopping…", ButtonStyle::Disabled)
    } else if state.is_confirming(key) && entry.needs_elevation {
        ("As admin?", ButtonStyle::Prominent)
    } else if state.is_confirming(key) {
        // The tile is narrow: the danger colour carries the meaning.
        let label = if entry.container.is_some() {
            "Stop it?"
        } else {
            "Kill tree?"
        };
        (label, ButtonStyle::Danger)
    } else {
        ("Stop", ButtonStyle::Tonal)
    };
    let tiles = [
        (
            icon::ARROW_SQUARE_OUT,
            "Open",
            ButtonStyle::Prominent,
            Action::Open(key),
            "Open in browser   Enter",
        ),
        (
            icon::FOLDER_OPEN,
            "Folder",
            ButtonStyle::Tonal,
            Action::OpenFolder(key),
            "Open folder   Ctrl+O",
        ),
        (
            icon::LINK_SIMPLE,
            "Copy URL",
            ButtonStyle::Tonal,
            Action::CopyUrl(key),
            "Copy URL   Ctrl+C",
        ),
        (
            icon::STOP,
            stop_label,
            stop_style,
            Action::Kill(key),
            widgets::stop_tip(entry),
        ),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = TILE_GAP;
        for (glyph, label, style, action, tip) in tiles {
            let response = widgets::action_tile(ui, glyph, label, width, style, view);
            if response.on_hover_text(tip).clicked() {
                view.actions.push(action);
            }
        }
    });
}

/// The Docker container behind the port, if any. Returns whether it drew.
fn container_card(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) -> bool {
    let Some(container) = &entry.container else {
        return false;
    };
    section_title(ui, "Container", view);
    card(ui, view, |ui| {
        key_value(ui, "Name", container.name.clone(), Face::Ui, view);
        separator(ui, view);
        key_value(ui, "Image", container.image.clone(), Face::Ui, view);
        separator(ui, view);
        key_value(ui, "ID", container.short_id().to_owned(), Face::Mono, view);
        separator(ui, view);
        key_value(ui, "Stops with", "docker stop".to_owned(), Face::Mono, view);
    });
    true
}

/// Short facts as label-value lines.
fn process_card(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) {
    let now = format::unix_now();
    let mut lines: Vec<(&str, String, Face)> = Vec::new();
    if entry.kind.tag().is_some() {
        lines.push(("Kind", entry.kind.label().to_owned(), Face::Ui));
    }
    lines.push(("Process", exe_stem(&entry.process_name), Face::Ui));
    lines.push(("PID", entry.pid.to_string(), Face::Ui));
    lines.push((
        "Listening on",
        format!(
            "{} · {}",
            addresses(entry),
            entry.protocol.as_str().to_uppercase()
        ),
        Face::Ui,
    ));
    if let Some(secs) = entry.uptime_secs(now) {
        lines.push(("Uptime", format::uptime(secs), Face::Ui));
    }
    lines.push(("Memory", format::bytes(entry.memory_bytes), Face::Ui));
    lines.push(("CPU", format!("{:.1}%", entry.cpu_percent), Face::Ui));
    if entry.needs_elevation {
        lines.push(("Permissions", "Needs admin to stop".to_owned(), Face::Ui));
    }
    section_title(ui, "Process", view);
    card(ui, view, |ui| {
        let count = lines.len();
        for (i, (label, value, face)) in lines.into_iter().enumerate() {
            key_value(ui, label, value, face, view);
            if i + 1 < count {
                separator(ui, view);
            }
        }
    });
}

/// Paths and the command line: label above a wrapping value.
fn location_card(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) {
    let path = |p: &std::path::Path| display_path(p);
    let mut lines: Vec<(&str, String, Face)> = Vec::new();
    if let Some(project) = &entry.project {
        lines.push(("Project", path(&project.root), Face::Ui));
    }
    if let Some(cwd) = &entry.cwd {
        lines.push(("Working directory", path(cwd), Face::Ui));
    }
    if let Some(exe) = &entry.exe {
        lines.push(("Executable", path(exe), Face::Ui));
    }
    if !entry.cmdline.is_empty() {
        lines.push(("Command line", entry.cmdline_string(), Face::Mono));
    }
    if lines.is_empty() {
        return;
    }
    section_title(ui, "Location", view);
    card(ui, view, |ui| {
        let count = lines.len();
        for (i, (label, value, face)) in lines.into_iter().enumerate() {
            ui.add_space(10.0);
            ui.label(
                RichText::new(label)
                    .font(font(Face::Ui, type_size::SMALL))
                    .color(view.c(|p| p.secondary)),
            );
            ui.add_space(3.0);
            ui.add(
                Label::new(
                    RichText::new(value)
                        .font(font(face, type_size::SECONDARY))
                        .color(view.c(|p| p.text)),
                )
                .wrap(),
            );
            ui.add_space(10.0);
            if i + 1 < count {
                separator(ui, view);
            }
        }
    });
}

fn section_title(ui: &mut Ui, title: &str, view: &View<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    widgets::text(
        ui.painter(),
        pos2(rect.left() + CARD_PAD, rect.top() + 8.0),
        Align2::LEFT_CENTER,
        title.to_uppercase(),
        Face::UiSemibold,
        type_size::SMALL - 1.0,
        view.c(|p| p.secondary),
    );
}

/// An inset grouped card.
fn card(ui: &mut Ui, view: &View<'_>, add: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(view.c(|p| p.fill))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(CARD_PAD as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn key_value(ui: &mut Ui, label: &str, value: String, face: Face, view: &View<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::hover());
    let painter = ui.painter();
    let y = rect.center().y;
    let label = widgets::text(
        painter,
        pos2(rect.left(), y),
        Align2::LEFT_CENTER,
        label,
        Face::Ui,
        type_size::SECONDARY,
        view.c(|p| p.secondary),
    );
    widgets::paint(
        painter,
        pos2(rect.right(), y),
        Align2::RIGHT_CENTER,
        widgets::truncated(
            widgets::job(value, face, type_size::SECONDARY, view.c(|p| p.text)),
            rect.right() - label.right() - 16.0,
        ),
    );
}

/// A hairline between lines of a card.
fn separator(ui: &mut Ui, view: &View<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, view.c(|p| p.separator)),
    );
}
