//! Small painted building blocks shared by the rows, the search bar and the
//! detail pane.

use std::net::IpAddr;

use egui::{
    pos2, vec2, Align2, CornerRadius, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui,
};
use sikandar_core::{Kind, PortEntry};

use super::View;
use crate::theme::{font, metrics, type_size, Face};

/// Draws a kind tag (e.g. `VITE`) with its left edge at `left_center`.
/// Returns the tag rectangle.
pub(super) fn tag(painter: &Painter, left_center: egui::Pos2, text: &str, view: &View<'_>) -> Rect {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        font(Face::Ui, type_size::SMALL),
        view.c(|p| p.muted),
    );
    let size = vec2(galley.size().x + 12.0, 22.0);
    let rect = Rect::from_min_size(pos2(left_center.x, left_center.y - size.y / 2.0), size);
    painter.rect_filled(rect, 5, view.c(|p| p.surface));
    painter.rect_stroke(
        rect,
        5,
        Stroke::new(1.0, view.c(|p| p.border)),
        StrokeKind::Inside,
    );
    painter.galley(
        pos2(rect.left() + 6.0, rect.center().y - galley.size().y / 2.0),
        galley,
        view.c(|p| p.muted),
    );
    rect
}

/// A square icon button centred in `hit`. Hover shows a soft background.
pub(super) fn icon_button(
    ui: &mut Ui,
    painter: &Painter,
    hit: Rect,
    glyph: &str,
    tip: &str,
    id: egui::Id,
    view: &View<'_>,
) -> Response {
    let response = ui.interact(hit, id, Sense::click()).on_hover_text(tip);
    let color = if response.hovered() {
        view.c(|p| p.text)
    } else {
        view.c(|p| p.muted)
    };
    if response.hovered() {
        painter.rect_filled(hit.shrink(2.0), 6, view.c(|p| p.border));
    }
    painter.text(
        hit.center(),
        Align2::CENTER_CENTER,
        glyph,
        font(Face::Icon, metrics::ICON),
        color,
    );
    response
}

/// How a labelled button is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ButtonStyle {
    /// Outline; surface fill on hover.
    Plain,
    /// The kill confirmation.
    Danger,
    /// The relaunch-as-admin confirmation.
    Accent,
    /// Visible but inert (e.g. while a kill is running).
    Disabled,
}

/// A labelled button with a leading icon, `width` wide.
pub(super) fn button(
    ui: &mut Ui,
    glyph: &str,
    label: &str,
    width: f32,
    style: ButtonStyle,
    view: &View<'_>,
) -> Response {
    let sense = if style == ButtonStyle::Disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, metrics::BUTTON_HEIGHT), sense);
    let painter = ui.painter();
    let hovered = response.hovered() && style != ButtonStyle::Disabled;
    let (fill, ink) = match style {
        ButtonStyle::Danger => (Some(view.c(|p| p.danger)), view.c(|p| p.on_danger)),
        ButtonStyle::Accent => (Some(view.c(|p| p.accent)), view.c(|p| p.on_accent)),
        ButtonStyle::Disabled => (None, view.c(|p| p.faint)),
        ButtonStyle::Plain if hovered => (Some(view.c(|p| p.surface)), view.c(|p| p.text)),
        ButtonStyle::Plain => (None, view.c(|p| p.text)),
    };
    let radius = CornerRadius::same(7);
    if let Some(fill) = fill {
        painter.rect_filled(rect, radius, fill);
    }
    if matches!(style, ButtonStyle::Plain | ButtonStyle::Disabled) {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, view.c(|p| p.border)),
            StrokeKind::Inside,
        );
    }
    let label_galley =
        painter.layout_no_wrap(label.to_owned(), font(Face::Ui, type_size::SECONDARY), ink);
    let icon_width = metrics::ICON + 8.0;
    let content = icon_width + label_galley.size().x;
    let left = rect.center().x - content / 2.0;
    painter.text(
        pos2(left + metrics::ICON / 2.0, rect.center().y),
        Align2::CENTER_CENTER,
        glyph,
        font(Face::Icon, metrics::ICON),
        ink,
    );
    painter.galley(
        pos2(
            left + icon_width,
            rect.center().y - label_galley.size().y / 2.0,
        ),
        label_galley,
        ink,
    );
    response
}

/// The main name of a row: the project, else the recognised kind, else the
/// executable.
pub(super) fn primary_text(entry: &PortEntry) -> String {
    match (&entry.project, entry.kind) {
        (Some(project), _) => project.name.clone(),
        (None, Kind::Unknown) => exe_stem(&entry.process_name),
        (None, kind) => kind.label().to_owned(),
    }
}

/// `node.exe` → `node`.
pub(super) fn exe_stem(name: &str) -> String {
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
        .to_owned()
}

/// Bound addresses in words: `All interfaces`, `Localhost`, or the addresses.
pub(super) fn addresses(entry: &PortEntry) -> String {
    let all = |ip: &IpAddr| ip.is_unspecified();
    if entry.addresses.iter().any(all) {
        "All interfaces".to_owned()
    } else if !entry.addresses.is_empty() && entry.addresses.iter().all(IpAddr::is_loopback) {
        "Localhost".to_owned()
    } else {
        entry
            .addresses
            .iter()
            .map(IpAddr::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Abbreviates the user's home directory to `~`.
pub(super) fn display_path(path: &std::path::Path) -> String {
    let path = path.display().to_string();
    match std::env::var("USERPROFILE") {
        Ok(home) if !home.is_empty() && path.to_lowercase().starts_with(&home.to_lowercase()) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    use sikandar_core::Protocol;

    fn with_addresses(addresses: Vec<IpAddr>) -> PortEntry {
        PortEntry {
            port: 1,
            protocol: Protocol::Tcp,
            addresses,
            pid: 1,
            start_time: 1,
            process_name: "node.exe".to_owned(),
            exe: None,
            cmdline: Vec::new(),
            cwd: None,
            kind: Kind::Unknown,
            project: None,
            is_system: false,
            needs_elevation: false,
            memory_bytes: 0,
            cpu_percent: 0.0,
        }
    }

    #[test]
    fn addresses_are_described_in_words() {
        let any4 = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
        let any6 = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
        let lo4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let lo6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
        let lan = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 5));
        assert_eq!(
            addresses(&with_addresses(vec![any4, any6])),
            "All interfaces"
        );
        assert_eq!(addresses(&with_addresses(vec![lo4, lo6])), "Localhost");
        assert_eq!(
            addresses(&with_addresses(vec![lan, lo4])),
            "192.168.1.5, 127.0.0.1"
        );
    }

    #[test]
    fn primary_text_prefers_project_then_kind_then_exe() {
        let mut e = with_addresses(Vec::new());
        assert_eq!(primary_text(&e), "node");
        e.kind = Kind::Vite;
        assert_eq!(primary_text(&e), "Vite");
    }
}
