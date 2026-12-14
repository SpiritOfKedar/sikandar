//! Design tokens (colours, sizes) and font setup. Colours are defined here and
//! nowhere else.

use std::sync::Arc;

use egui::epaint::text::{Blob, VariationCoords};
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak,
    Shadow, Stroke, Visuals,
};

/// An opaque sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

const fn hex(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

impl From<Rgb> for Color32 {
    fn from(c: Rgb) -> Self {
        Color32::from_rgb(c.r, c.g, c.b)
    }
}

/// Every colour the UI uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Dark or light.
    pub dark: bool,
    /// Window background.
    pub bg: Rgb,
    /// Hover background and tag fill.
    pub surface: Rgb,
    /// Selected-row background.
    pub selected: Rgb,
    /// Hairlines and the window border.
    pub border: Rgb,
    /// Primary text.
    pub text: Rgb,
    /// Secondary text and icons.
    pub muted: Rgb,
    /// Tertiary text (uptime, paths, hints).
    pub faint: Rgb,
    /// The single accent: focus, selection bar, primary action.
    pub accent: Rgb,
    /// Kill confirmation and errors only.
    pub danger: Rgb,
    /// Text on an accent fill.
    pub on_accent: Rgb,
    /// Text on a danger fill.
    pub on_danger: Rgb,
}

const ACCENT: Rgb = hex(0xE8912D);
const DANGER: Rgb = hex(0xE5484D);
const ON_ACCENT: Rgb = hex(0x141414);
const ON_DANGER: Rgb = hex(0xFFFFFF);

/// Dark theme.
pub const DARK: Palette = Palette {
    dark: true,
    bg: hex(0x141414),
    surface: hex(0x1E1E1E),
    selected: hex(0x262626),
    border: hex(0x2A2A2A),
    text: hex(0xEDEDED),
    muted: hex(0x8A8A8A),
    faint: hex(0x5C5C5C),
    accent: ACCENT,
    danger: DANGER,
    on_accent: ON_ACCENT,
    on_danger: ON_DANGER,
};

/// Light theme.
pub const LIGHT: Palette = Palette {
    dark: false,
    bg: hex(0xFAFAF9),
    surface: hex(0xF0F0EE),
    selected: hex(0xE8E8E5),
    border: hex(0xE2E2DF),
    text: hex(0x1A1A1A),
    muted: hex(0x6B6B6B),
    faint: hex(0x9C9C9C),
    accent: ACCENT,
    danger: DANGER,
    on_accent: ON_ACCENT,
    on_danger: ON_DANGER,
};

impl Palette {
    /// The palette for the given system setting.
    pub fn for_light_mode(light: bool) -> Self {
        if light {
            LIGHT
        } else {
            DARK
        }
    }
}

/// Layout metrics in logical pixels.
pub mod metrics {
    /// Search bar height.
    pub const SEARCH_HEIGHT: f32 = 52.0;
    /// Footer height.
    pub const FOOTER_HEIGHT: f32 = 34.0;
    /// List row height.
    pub const ROW_HEIGHT: f32 = 48.0;
    /// Group header height.
    pub const GROUP_HEIGHT: f32 = 34.0;
    /// Column header height (full screen only).
    pub const TABLE_HEADER: f32 = 32.0;
    /// Horizontal padding inside rows, header and footer.
    pub const PAD_X: f32 = 16.0;
    /// Width of the selection bar on the left edge of a row.
    pub const ACCENT_BAR: f32 = 3.0;
    /// Icon size.
    pub const ICON: f32 = 18.0;
    /// Hit box of an icon button.
    pub const ICON_BUTTON: f32 = 34.0;
    /// Height of a labelled button in the detail pane.
    pub const BUTTON_HEIGHT: f32 = 34.0;
    /// Width of the detail pane (full screen only).
    pub const DETAIL_WIDTH: f32 = 360.0;
    /// Initial size of the compact panel.
    pub const WINDOW_SIZE: [f32; 2] = [580.0, 720.0];
    /// Smallest size the compact panel can be resized to.
    pub const MIN_SIZE: [f32; 2] = [460.0, 360.0];
}

/// Font sizes in logical pixels.
pub mod type_size {
    /// Heading in the detail pane.
    pub const TITLE: f32 = 22.0;
    /// Port numbers.
    pub const PORT: f32 = 17.0;
    /// Primary text and the search field.
    pub const PRIMARY: f32 = 15.0;
    /// Secondary text.
    pub const SECONDARY: f32 = 13.0;
    /// Footer, column headers and kind tags.
    pub const SMALL: f32 = 12.0;
}

/// Durations of the only animations the UI has.
pub mod motion {
    /// Row fade-out after a kill.
    pub const FADE: f32 = 0.150;
    /// Row collapse after the fade.
    pub const COLLAPSE: f32 = 0.120;
    /// Refresh indicator pulse.
    pub const PULSE: f32 = 0.150;
    /// How long the `Kill tree?` confirmation stays armed.
    pub const CONFIRM_SECS: f32 = 3.0;
}

const UI_SEMIBOLD: &str = "ui-semibold";
const MONO_SEMIBOLD: &str = "mono-semibold";
const ICONS: &str = "phosphor";

/// A font face used by the UI. There are two weights: regular and semibold.
#[derive(Debug, Clone, Copy)]
pub enum Face {
    /// UI text, regular.
    Ui,
    /// UI text, semibold.
    UiSemibold,
    /// Numbers, regular.
    Mono,
    /// Numbers, semibold.
    MonoSemibold,
    /// Phosphor icons.
    Icon,
}

/// A font id for `face` at `size`.
pub fn font(face: Face, size: f32) -> FontId {
    let family = match face {
        Face::Ui => FontFamily::Proportional,
        Face::UiSemibold => FontFamily::Name(UI_SEMIBOLD.into()),
        Face::Mono => FontFamily::Monospace,
        Face::MonoSemibold => FontFamily::Name(MONO_SEMIBOLD.into()),
        Face::Icon => FontFamily::Name(ICONS.into()),
    };
    FontId::new(size, family)
}

/// Inter (SIL OFL 1.1), bundled as the UI text fallback.
static INTER: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");
/// JetBrains Mono (SIL OFL 1.1), bundled as the numbers fallback.
static JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Variable.ttf");

fn weighted(bytes: Blob, weight: f32) -> FontData {
    FontData::from_blob(bytes, 0).tweak(FontTweak {
        coords: VariationCoords::new([(*b"wght", weight)]),
        ..Default::default()
    })
}

fn system_font(file: &str) -> Option<Blob> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let bytes = std::fs::read(std::path::Path::new(&root).join("Fonts").join(file)).ok()?;
    Some(Arc::new(bytes))
}

/// A regular and a semibold face: from a system variable font, else its two
/// static files (when given), else the bundled variable font.
fn font_pair(
    variable: &str,
    statics: Option<[&str; 2]>,
    bundled: &'static [u8],
) -> (FontData, FontData) {
    if let Some(var) = system_font(variable) {
        return (weighted(var.clone(), 400.0), weighted(var, 600.0));
    }
    if let Some([Some(regular), Some(semibold)]) = statics.map(|files| files.map(system_font)) {
        return (
            FontData::from_blob(regular, 0),
            FontData::from_blob(semibold, 0),
        );
    }
    let bundled: Blob = Arc::new(bundled);
    (weighted(bundled.clone(), 400.0), weighted(bundled, 600.0))
}

/// Installs the UI fonts: Segoe UI Variable for text and Cascadia Mono for
/// numbers, falling back to the bundled Inter and JetBrains Mono; Phosphor for
/// icons. egui's built-in fonts stay last in each chain for missing glyphs.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let builtin = |fonts: &FontDefinitions, family: FontFamily| {
        fonts.families.get(&family).cloned().unwrap_or_default()
    };
    let text_fallbacks = builtin(&fonts, FontFamily::Proportional);
    let mono_fallbacks = builtin(&fonts, FontFamily::Monospace);

    let (ui_regular, ui_semibold) =
        font_pair("SegUIVar.ttf", Some(["segoeui.ttf", "seguisb.ttf"]), INTER);
    let (mono_regular, mono_semibold) = font_pair("CascadiaMono.ttf", None, JETBRAINS_MONO);

    let faces = [
        (
            FontFamily::Proportional,
            "ui-regular",
            ui_regular,
            &text_fallbacks,
        ),
        (
            FontFamily::Name(UI_SEMIBOLD.into()),
            UI_SEMIBOLD,
            ui_semibold,
            &text_fallbacks,
        ),
        (
            FontFamily::Monospace,
            "mono-regular",
            mono_regular,
            &mono_fallbacks,
        ),
        (
            FontFamily::Name(MONO_SEMIBOLD.into()),
            MONO_SEMIBOLD,
            mono_semibold,
            &mono_fallbacks,
        ),
    ];
    for (family, name, data, fallbacks) in faces {
        let mut chain = fallbacks.clone();
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        chain.insert(0, name.to_owned());
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
}

/// Applies `palette` to egui's built-in widgets (text edit, tooltips, scroll bars).
pub fn apply(ctx: &Context, palette: &Palette) {
    let c = |rgb: Rgb| Color32::from(rgb);
    let mut v = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(c(palette.text));
    v.weak_text_color = Some(c(palette.faint));
    v.panel_fill = c(palette.bg);
    v.window_fill = c(palette.bg);
    v.window_stroke = Stroke::new(1.0, c(palette.border));
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.window_corner_radius = CornerRadius::same(4);
    v.menu_corner_radius = CornerRadius::same(4);
    v.extreme_bg_color = c(palette.bg);
    v.text_edit_bg_color = Some(c(palette.bg));
    v.faint_bg_color = c(palette.surface);
    v.hyperlink_color = c(palette.text);
    v.error_fg_color = c(palette.danger);
    v.selection.bg_fill = c(palette.accent).gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, c(palette.text));
    v.text_cursor.stroke = Stroke::new(1.5, c(palette.accent));
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke = Stroke::new(1.0, c(palette.border));
        w.corner_radius = CornerRadius::same(4);
        w.expansion = 0.0;
    }
    v.widgets.inactive.bg_fill = c(palette.surface);
    v.widgets.inactive.weak_bg_fill = c(palette.surface);
    v.widgets.hovered.bg_fill = c(palette.selected);
    v.widgets.hovered.weak_bg_fill = c(palette.selected);
    v.widgets.active.bg_fill = c(palette.selected);
    v.widgets.active.weak_bg_fill = c(palette.selected);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, c(palette.border));
    v.widgets.active.bg_stroke = Stroke::new(1.0, c(palette.accent));
    ctx.set_visuals(v);
    ctx.all_styles_mut(|style| {
        style.animation_time = motion::FADE;
        style.spacing.item_spacing = egui::vec2(0.0, 0.0);
        style.spacing.tooltip_width = 240.0;
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style
            .text_styles
            .insert(egui::TextStyle::Body, font(Face::Ui, type_size::PRIMARY));
        style
            .text_styles
            .insert(egui::TextStyle::Small, font(Face::Ui, type_size::SECONDARY));
        style
            .text_styles
            .insert(egui::TextStyle::Button, font(Face::Ui, type_size::PRIMARY));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_fonts_are_variable_with_both_weights() {
        for bytes in [INTER, JETBRAINS_MONO] {
            let axes = FontData::from_static(bytes).variation_axes();
            let wght = axes.iter().find(|a| a.tag == "wght");
            assert!(
                wght.is_some_and(|a| a.range.contains(400.0) && a.range.contains(600.0)),
                "missing wght 400..600: {axes:?}"
            );
        }
    }
}
