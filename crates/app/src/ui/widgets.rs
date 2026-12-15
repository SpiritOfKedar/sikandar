//! Small painted building blocks shared by the rows, the search bar, the footer
//! and the detail pane: tracked text, kind tiles, circular buttons, action
//! tiles, key caps and the switch.

use std::net::IpAddr;
use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, Galley, Painter, Pos2, Rect, Response, Sense,
    Shadow, Ui,
};
use egui_phosphor::regular as icon;
use sikandar_core::{Kind, PortEntry};

use super::View;
use crate::theme::{font, metrics, motion, tracking, type_size, Face};

/// One run of text in `face` at `size`, with the tracking for that size.
pub(super) fn job(text: impl Into<String>, face: Face, size: f32, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    append(&mut job, text, face, size, color);
    job
}

/// Appends a run of tracked text to `job`.
pub(super) fn append(
    job: &mut LayoutJob,
    text: impl Into<String>,
    face: Face,
    size: f32,
    color: Color32,
) {
    let extra_letter_spacing = if face == Face::Icon {
        0.0
    } else {
        tracking(size)
    };
    job.append(
        &text.into(),
        0.0,
        TextFormat {
            font_id: font(face, size),
            color,
            extra_letter_spacing,
            ..Default::default()
        },
    );
}

/// Limits `job` to one line of `max_width`, ending in `…` when cut.
pub(super) fn truncated(mut job: LayoutJob, max_width: f32) -> LayoutJob {
    job.wrap = TextWrapping {
        max_width: max_width.max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    job
}

/// Lays out `job` and paints it anchored at `pos`. Returns its rectangle.
pub(super) fn paint(painter: &Painter, pos: Pos2, align: Align2, job: LayoutJob) -> Rect {
    let galley = painter.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, Color32::PLACEHOLDER);
    rect
}

/// Paints one tracked line anchored at `pos`.
pub(super) fn text(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    value: impl Into<String>,
    face: Face,
    size: f32,
    color: Color32,
) -> Rect {
    paint(painter, pos, align, job(value, face, size, color))
}

/// Paints a Phosphor glyph centred at `center`.
pub(super) fn glyph(painter: &Painter, center: Pos2, glyph: &str, size: f32, color: Color32) {
    painter.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        font(Face::Icon, size),
        color,
    );
}

/// Lays out the label of a [`chip`].
pub(super) fn chip_label(painter: &Painter, text: &str, view: &View<'_>) -> Arc<Galley> {
    painter.layout_job(job(
        text,
        Face::Mono,
        type_size::SMALL,
        view.c(|p| p.secondary),
    ))
}

/// Width of the [`chip`] holding `label`.
pub(super) fn chip_width(label: &Galley) -> f32 {
    label.size().x + 2.0 * metrics::CHIP_PAD
}

/// A capsule holding an example of search syntax, its left edge centred on
/// `left_center`. Returns its rectangle.
pub(super) fn chip(
    painter: &Painter,
    left_center: Pos2,
    label: Arc<Galley>,
    view: &View<'_>,
) -> Rect {
    let size = vec2(chip_width(&label), metrics::CHIP);
    let rect = Align2::LEFT_CENTER.anchor_size(left_center, size);
    painter.rect_filled(rect, metrics::CHIP / 2.0, view.c(|p| p.fill));
    painter.galley(
        rect.center() - label.size() / 2.0,
        label,
        Color32::PLACEHOLDER,
    );
    rect
}

/// The glyph that stands for a kind of server.
pub(super) fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Vite => icon::LIGHTNING,
        Kind::NextJs => icon::TRIANGLE,
        Kind::Angular => icon::SHIELD_CHEVRON,
        Kind::CreateReactApp => icon::ATOM,
        Kind::Webpack => icon::CUBE,
        Kind::Deno => icon::EGG,
        Kind::NodeGeneric => icon::HEXAGON,
        Kind::SpringBoot => icon::LEAF,
        Kind::JavaGeneric => icon::COFFEE,
        Kind::Uvicorn => icon::ROCKET_LAUNCH,
        Kind::Django => icon::STACK,
        Kind::Flask => icon::FLASK,
        Kind::PythonGeneric => icon::FILE_PY,
        Kind::Rails => icon::DIAMOND,
        Kind::Php => icon::BRACKETS_ANGLE,
        Kind::Go => icon::PAW_PRINT,
        Kind::Rust => icon::FILE_RS,
        Kind::DotNet => icon::HASH,
        Kind::Nginx => icon::HARD_DRIVES,
        Kind::Postgres | Kind::MySql | Kind::SqlServer | Kind::Redis | Kind::Mongo => {
            icon::DATABASE
        }
        Kind::Docker => icon::SHIPPING_CONTAINER,
        Kind::Wsl => icon::LINUX_LOGO,
        Kind::System => icon::GEAR_SIX,
        Kind::Unknown => icon::TERMINAL_WINDOW,
    }
}

/// A rounded tile with the kind's glyph: the leading image of a row.
pub(super) fn tile(painter: &Painter, rect: Rect, kind: Kind, view: &View<'_>) {
    let radius = (rect.height() * 0.28).round() as u8;
    painter.rect_filled(rect, radius, view.c(|p| p.fill));
    glyph(
        painter,
        rect.center(),
        kind_icon(kind),
        (rect.height() * 0.5).round(),
        view.c(|p| p.secondary),
    );
}

/// Press feedback for `response`: 1.0 the instant the pointer goes down,
/// springing back to 0.0 after release.
pub(super) fn press(ui: &Ui, response: &Response, view: &View<'_>) -> f32 {
    let id = response.id.with("press");
    if response.is_pointer_button_down_on() {
        crate::motion::reset(ui.ctx(), id, 1.0);
        1.0
    } else {
        view.spring(ui.ctx(), id, 0.0, motion::HOVER)
    }
}

/// A circular icon button centred at `center`. Hover and press tint it; the
/// whole button is drawn at `opacity`, and only reacts when `opacity` is 1.
#[expect(
    clippy::too_many_arguments,
    reason = "a painted widget's full description"
)]
pub(super) fn icon_button(
    ui: &mut Ui,
    painter: &Painter,
    center: Pos2,
    glyph_text: &str,
    tip: &str,
    id: egui::Id,
    opacity: f32,
    view: &View<'_>,
) -> Response {
    let size = metrics::ICON_BUTTON;
    let hit = Rect::from_center_size(center, vec2(size, size));
    let sense = if opacity > 0.99 {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(hit, id, sense);
    let response = if opacity > 0.99 {
        response.on_hover_text(tip)
    } else {
        response
    };
    let hover = view.spring(
        ui.ctx(),
        id.with("hover"),
        f32::from(u8::from(response.hovered())),
        motion::HOVER,
    );
    let pressed = press(ui, &response, view);
    let fill = view
        .c(|p| p.fill)
        .lerp_to_gamma(view.c(|p| p.selected), hover.max(pressed));
    let radius = size / 2.0 - pressed * 1.5;
    painter.circle_filled(center, radius, fill.gamma_multiply(opacity));
    let ink = view
        .c(|p| p.secondary)
        .lerp_to_gamma(view.c(|p| p.text), hover);
    glyph(
        painter,
        center,
        glyph_text,
        16.0,
        ink.gamma_multiply(opacity),
    );
    response
}

/// How an action tile is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ButtonStyle {
    /// The one prominent action: accent fill.
    Prominent,
    /// Neutral translucent fill.
    Tonal,
    /// The kill confirmation.
    Danger,
    /// Visible but inert (e.g. while a kill is running).
    Disabled,
}

/// An action tile: glyph above a short label, `width` wide.
pub(super) fn action_tile(
    ui: &mut Ui,
    glyph_text: &str,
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
    let (rect, response) = ui.allocate_exact_size(vec2(width, 64.0), sense);
    let hover = view.spring(
        ui.ctx(),
        response.id.with("hover"),
        f32::from(u8::from(
            response.hovered() && style != ButtonStyle::Disabled,
        )),
        motion::HOVER,
    );
    let pressed = press(ui, &response, view);
    let (fill, ink) = match style {
        ButtonStyle::Prominent => (view.c(|p| p.accent), view.c(|p| p.on_accent)),
        ButtonStyle::Danger => (view.c(|p| p.danger), view.c(|p| p.on_danger)),
        ButtonStyle::Tonal => (view.c(|p| p.fill), view.c(|p| p.text)),
        ButtonStyle::Disabled => (view.c(|p| p.fill), view.c(|p| p.tertiary)),
    };
    // Hover lifts a tonal tile; pressing dims any tile.
    let fill = match style {
        ButtonStyle::Tonal => fill.lerp_to_gamma(view.c(|p| p.selected), hover),
        _ => fill,
    };
    let fill = fill.gamma_multiply(1.0 - 0.18 * pressed);
    let painter = ui.painter();
    let shrink = pressed * 1.5;
    painter.rect_filled(rect.shrink(shrink), CornerRadius::same(12), fill);
    glyph(
        painter,
        pos2(rect.center().x, rect.top() + 24.0),
        glyph_text,
        20.0,
        ink,
    );
    text(
        painter,
        pos2(rect.center().x, rect.bottom() - 15.0),
        Align2::CENTER_CENTER,
        label,
        Face::Ui,
        type_size::SMALL,
        ink,
    );
    response
}

/// A keyboard key cap with `key` in it, its left edge at `left_center`.
/// Returns its rectangle.
pub(super) fn keycap(painter: &Painter, left_center: Pos2, key: &str, view: &View<'_>) -> Rect {
    let label = job(key, Face::Ui, type_size::SMALL, view.c(|p| p.secondary));
    let galley = painter.layout_job(label);
    let size = vec2((galley.size().x + 12.0).max(22.0), 22.0);
    let rect = Rect::from_min_size(pos2(left_center.x, left_center.y - size.y / 2.0), size);
    painter.rect_filled(rect, 6, view.c(|p| p.fill));
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        Color32::PLACEHOLDER,
    );
    rect
}

/// A switch: a capsule track that fills with the accent when `on`, and a
/// knob that springs between the ends. `id` keys its animation.
pub(super) fn switch(
    painter: &Painter,
    ui: &Ui,
    rect: Rect,
    on: bool,
    id: egui::Id,
    view: &View<'_>,
) {
    let t = view.spring(ui.ctx(), id, f32::from(u8::from(on)), motion::SWITCH);
    let track = view.c(|p| p.fill).lerp_to_gamma(view.c(|p| p.accent), t);
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, track);
    let knob_radius = radius - 2.0;
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob = pos2(x, rect.center().y);
    let shadow = Shadow {
        offset: [0, 1],
        blur: 3,
        spread: 0,
        color: Color32::from_black_alpha(60),
    };
    painter.add(shadow.as_shape(
        Rect::from_center_size(knob, vec2(knob_radius, knob_radius) * 2.0),
        knob_radius,
    ));
    painter.circle_filled(knob, knob_radius, Color32::WHITE);
}

/// The main name of a row: the container, else the project, else the
/// recognised kind, else the executable.
pub(super) fn primary_text(entry: &PortEntry) -> String {
    if let Some(container) = &entry.container {
        return container.name.clone();
    }
    match (&entry.project, entry.kind) {
        (Some(project), _) => project.name.clone(),
        (None, Kind::Unknown) => exe_stem(&entry.process_name),
        (None, kind) => kind.label().to_owned(),
    }
}

/// The second line of a row: what the title does not already say, among
/// kind, executable and PID; for a container, its image.
pub(super) fn subtitle(entry: &PortEntry) -> String {
    if let Some(container) = &entry.container {
        return format!("{}  ·  Docker container", container.image);
    }
    let title = primary_text(entry);
    let mut parts = Vec::new();
    if entry.kind != Kind::Unknown && entry.kind.label() != title {
        parts.push(entry.kind.label().to_owned());
    }
    let stem = exe_stem(&entry.process_name);
    if stem != title {
        parts.push(stem);
    }
    parts.push(format!("PID {}", entry.pid));
    parts.join("  ·  ")
}

/// The second-press label of Stop: what will actually happen.
pub(super) fn confirm_label(entry: &PortEntry) -> &'static str {
    if entry.container.is_some() {
        "Stop container?"
    } else {
        "Kill tree?"
    }
}

/// Tooltip of the Stop action.
pub(super) fn stop_tip(entry: &PortEntry) -> &'static str {
    if entry.container.is_some() {
        "Stop container (docker stop)   Ctrl+K"
    } else if entry.needs_elevation {
        "Stop (needs admin)   Ctrl+K"
    } else {
        "Stop   Ctrl+K"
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

    use sikandar_core::{Manifest, Project, Protocol};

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
            container: None,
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

    #[test]
    fn subtitle_skips_what_the_title_already_says() {
        let mut e = with_addresses(Vec::new());
        e.pid = 42;
        assert_eq!(subtitle(&e), "PID 42");
        e.kind = Kind::Vite;
        assert_eq!(subtitle(&e), "node  ·  PID 42");
        e.project = Some(Project {
            name: "web".to_owned(),
            root: std::path::PathBuf::from("C:/web"),
            manifest: Manifest::PackageJson,
        });
        assert_eq!(subtitle(&e), "Vite  ·  node  ·  PID 42");
    }
}
