//! The detail pane for the selected port (full screen only): actions and
//! everything known about the process.

use egui::{pos2, vec2, Align2, Frame, Label, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use egui_phosphor::regular as icon;
use sikandar_core::{format, PortEntry};

use super::widgets::{self, addresses, display_path, exe_stem, primary_text, ButtonStyle};
use super::{Action, View};
use crate::state::State;
use crate::theme::{font, type_size, Face};

const BUTTON_GAP: f32 = 10.0;

/// Draws the pane.
pub(super) fn show(ui: &mut Ui, state: &State, view: &mut View<'_>) {
    let rect = ui.max_rect();
    ui.painter().vline(
        rect.left(),
        rect.y_range(),
        Stroke::new(1.0, view.c(|p| p.border)),
    );
    let Some(entry) = state.selected_entry() else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Select a port to see its details.",
            font(Face::Ui, type_size::SECONDARY),
            view.c(|p| p.faint),
        );
        return;
    };
    Frame::NONE
        .inner_margin(Margin::symmetric(24, 20))
        .show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    heading(ui, entry, view);
                    ui.add_space(18.0);
                    actions(ui, entry, state, view);
                    if let Some(error) = state.error(entry.key()) {
                        ui.add_space(10.0);
                        ui.label(text(error, Face::Ui, view.c(|p| p.danger)));
                    }
                    ui.add_space(24.0);
                    facts(ui, entry, view);
                });
        });
}

fn text(value: &str, face: Face, color: egui::Color32) -> RichText {
    RichText::new(value)
        .font(font(face, type_size::SECONDARY))
        .color(color)
}

fn heading(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let painter = ui.painter();
    let port = painter.text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        format!(":{}", entry.port),
        font(Face::MonoSemibold, type_size::TITLE),
        view.c(|p| p.text),
    );
    if let Some(tag) = entry.kind.tag() {
        widgets::tag(
            painter,
            pos2(port.right() + 12.0, rect.center().y),
            tag,
            view,
        );
    }
    ui.add_space(6.0);
    ui.add(Label::new(
        RichText::new(primary_text(entry))
            .font(font(Face::Ui, type_size::PRIMARY))
            .color(view.c(|p| p.text)),
    ));
    ui.add_space(2.0);
    ui.label(text(
        &format!("{} · PID {}", exe_stem(&entry.process_name), entry.pid),
        Face::Ui,
        view.c(|p| p.muted),
    ));
}

fn actions(ui: &mut Ui, entry: &PortEntry, state: &State, view: &mut View<'_>) {
    let key = entry.key();
    let width = ((ui.available_width() - BUTTON_GAP) / 2.0).floor();
    let (stop_label, stop_style) = if state.is_pending(key) {
        ("Stopping…", ButtonStyle::Disabled)
    } else if state.is_confirming(key) && entry.needs_elevation {
        ("Relaunch as admin", ButtonStyle::Accent)
    } else if state.is_confirming(key) {
        ("Kill tree?", ButtonStyle::Danger)
    } else {
        ("Stop", ButtonStyle::Plain)
    };
    let buttons = [
        [
            (
                icon::ARROW_SQUARE_OUT,
                "Open in browser",
                ButtonStyle::Plain,
                Action::Open(key),
            ),
            (
                icon::FOLDER_OPEN,
                "Open folder",
                ButtonStyle::Plain,
                Action::OpenFolder(key),
            ),
        ],
        [
            (
                icon::LINK_SIMPLE,
                "Copy URL",
                ButtonStyle::Plain,
                Action::CopyUrl(key),
            ),
            (icon::STOP_CIRCLE, stop_label, stop_style, Action::Kill(key)),
        ],
    ];
    for (i, pair) in buttons.into_iter().enumerate() {
        if i > 0 {
            ui.add_space(BUTTON_GAP);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BUTTON_GAP;
            for (glyph, label, style, action) in pair {
                if widgets::button(ui, glyph, label, width, style, view).clicked() {
                    view.actions.push(action);
                }
            }
        });
    }
}

fn facts(ui: &mut Ui, entry: &PortEntry, view: &View<'_>) {
    let now = format::unix_now();
    let path = |p: &std::path::Path| display_path(p);
    let mut rows: Vec<(&str, String, Face)> = Vec::new();
    if let Some(project) = &entry.project {
        rows.push(("Project", path(&project.root), Face::Ui));
    }
    if entry.kind.tag().is_some() {
        rows.push(("Kind", entry.kind.label().to_owned(), Face::Ui));
    }
    rows.push((
        "Listening on",
        format!(
            "{} · {}",
            addresses(entry),
            entry.protocol.as_str().to_uppercase()
        ),
        Face::Ui,
    ));
    if let Some(secs) = entry.uptime_secs(now) {
        rows.push(("Uptime", format::uptime(secs), Face::Mono));
    }
    rows.push((
        "Memory · CPU",
        format!(
            "{} · {:.1}%",
            format::bytes(entry.memory_bytes),
            entry.cpu_percent
        ),
        Face::Mono,
    ));
    if let Some(exe) = &entry.exe {
        rows.push(("Executable", path(exe), Face::Ui));
    }
    if let Some(cwd) = &entry.cwd {
        rows.push(("Working directory", path(cwd), Face::Ui));
    }
    if !entry.cmdline.is_empty() {
        rows.push(("Command line", entry.cmdline_string(), Face::Mono));
    }
    if entry.needs_elevation {
        rows.push(("Permissions", "Needs admin to stop".to_owned(), Face::Ui));
    }
    for (i, (label, value, face)) in rows.into_iter().enumerate() {
        if i > 0 {
            ui.add_space(14.0);
        }
        ui.label(
            RichText::new(label)
                .font(font(Face::Ui, type_size::SMALL))
                .color(view.c(|p| p.faint)),
        );
        ui.add_space(3.0);
        ui.add(Label::new(text(&value, face, view.c(|p| p.text))).wrap());
    }
}
