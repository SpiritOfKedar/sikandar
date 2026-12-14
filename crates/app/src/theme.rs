//! Design tokens (colours, sizes, motion) and font setup. Colours are defined
//! here and nowhere else. The rules for using them are in `DESIGN.md` at the
//! repository root; keep the two in step when a token changes.
//!
//! The palette follows the layered model of Apple's interfaces: a system
//! material (Windows 11 Acrylic or Mica) behind everything, a translucent tint
//! over it, neutral fills that are white or black at a low opacity, and three
//! label levels (primary, secondary, tertiary) expressed as opacity rather than
//! as separate greys, so they stay legible over the material.

use std::sync::Arc;

use egui::epaint::text::{Blob, VariationCoords};
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak,
    Shadow, Stroke, Visuals,
};

/// An opaque sRGB colour (DWM border).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl From<Rgb> for Color32 {
    fn from(c: Rgb) -> Self {
        Color32::from_rgb(c.r, c.g, c.b)
    }
}

/// An sRGB colour with straight (unmultiplied) alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Opacity.
    pub a: u8,
}

/// `0xRRGGBB` at opacity `a`.
const fn rgba(v: u32, a: u8) -> Rgba {
    Rgba {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
        a,
    }
}

/// `0xRRGGBB`, opaque.
const fn solid(v: u32) -> Rgba {
    rgba(v, 0xFF)
}

impl Rgba {
    /// The colour without its alpha.
    pub fn rgb(self) -> Rgb {
        Rgb {
            r: self.r,
            g: self.g,
            b: self.b,
        }
    }
}

impl From<Rgba> for Color32 {
    fn from(c: Rgba) -> Self {
        Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
    }
}

/// Every colour the UI uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Dark or light.
    pub dark: bool,
    /// Tint over the system material, or the opaque background without one.
    pub window: Rgba,
    /// Opaque background for tooltips and other popups.
    pub popup: Rgba,
    /// Row hover.
    pub hover: Rgba,
    /// Selected row.
    pub selected: Rgba,
    /// Tiles, tonal buttons, cards, switch track.
    pub fill: Rgba,
    /// Hairlines.
    pub separator: Rgba,
    /// Window border drawn by DWM.
    pub frame: Rgb,
    /// Primary labels.
    pub text: Rgba,
    /// Secondary labels and icons.
    pub secondary: Rgba,
    /// Tertiary labels: placeholders, hints, uptime.
    pub tertiary: Rgba,
    /// The single accent: caret, switch, primary button.
    pub accent: Rgba,
    /// Kill confirmation and errors only.
    pub danger: Rgba,
    /// Label on an accent fill.
    pub on_accent: Rgba,
    /// Label on a danger fill.
    pub on_danger: Rgba,
}

const ACCENT: Rgba = solid(0xE8912D);

/// Dark theme over a material.
const DARK: Palette = Palette {
    dark: true,
    window: rgba(0x1C1C1E, 0xB8),
    popup: solid(0x2C2C2E),
    hover: rgba(0xFFFFFF, 0x0F),
    selected: rgba(0xFFFFFF, 0x1C),
    fill: rgba(0xFFFFFF, 0x14),
    separator: rgba(0xFFFFFF, 0x17),
    frame: Rgb {
        r: 0x3A,
        g: 0x3A,
        b: 0x3C,
    },
    text: solid(0xF5F5F7),
    secondary: rgba(0xEBEBF5, 0x9E),
    tertiary: rgba(0xEBEBF5, 0x5C),
    accent: ACCENT,
    danger: solid(0xFF453A),
    on_accent: solid(0x1C1C1E),
    on_danger: solid(0xFFFFFF),
};

/// Light theme over a material.
const LIGHT: Palette = Palette {
    dark: false,
    window: rgba(0xF5F5F7, 0xE6),
    popup: solid(0xFFFFFF),
    hover: rgba(0x000000, 0x0A),
    selected: rgba(0x000000, 0x14),
    fill: rgba(0x000000, 0x0D),
    separator: rgba(0x000000, 0x14),
    frame: Rgb {
        r: 0xD1,
        g: 0xD1,
        b: 0xD6,
    },
    text: solid(0x1D1D1F),
    secondary: rgba(0x3C3C43, 0xA6),
    tertiary: rgba(0x3C3C43, 0x66),
    accent: ACCENT,
    danger: solid(0xFF3B30),
    on_accent: solid(0x1D1D1F),
    on_danger: solid(0xFFFFFF),
};

/// Light or dark: follow Windows, or a fixed choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    /// Follow the Windows app theme.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Appearance {
    /// Every choice, in menu order.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// The choice after this one, for a button that cycles through them.
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    /// Name shown in menus and tooltips.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    /// Stored form.
    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Parses the stored form; anything else means `System`.
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|a| a.key() == key)
            .unwrap_or_default()
    }

    /// Whether to draw light, given the system setting.
    pub fn is_light(self, system_light: bool) -> bool {
        match self {
            Self::System => system_light,
            Self::Light => true,
            Self::Dark => false,
        }
    }
}

impl Palette {
    /// The palette for the system theme. Without a material behind the window
    /// the tint becomes opaque.
    pub fn new(light: bool, material: bool) -> Self {
        let mut palette = if light { LIGHT } else { DARK };
        if !material {
            palette.window.a = 0xFF;
        }
        palette
    }

    /// Whether the window tint lets a material show through.
    pub fn translucent(&self) -> bool {
        self.window.a < 0xFF
    }
}

/// Layout metrics in logical pixels.
pub mod metrics {
    /// Search bar height.
    pub const SEARCH_HEIGHT: f32 = 58.0;
    /// Footer height.
    pub const FOOTER_HEIGHT: f32 = 40.0;
    /// Row height in the compact panel (two lines).
    pub const ROW_HEIGHT: f32 = 56.0;
    /// Row height in the full-screen table.
    pub const TABLE_ROW_HEIGHT: f32 = 46.0;
    /// Column header height (full screen).
    pub const TABLE_HEADER: f32 = 34.0;
    /// Horizontal padding of the panel content.
    pub const PAD_X: f32 = 16.0;
    /// Gap between a row's selection pill and the window edge.
    pub const INSET: f32 = 8.0;
    /// Corner radius of rows, buttons and tiles.
    pub const RADIUS: u8 = 10;
    /// Kind tile in compact rows.
    pub const TILE: f32 = 36.0;
    /// Kind tile in the table.
    pub const TILE_SMALL: f32 = 28.0;
    /// Diameter of a circular icon button.
    pub const ICON_BUTTON: f32 = 30.0;
    /// Gap between the minimise, full-screen and close buttons.
    pub const WINDOW_BUTTON_GAP: f32 = 8.0;
    /// Height of a search syntax chip.
    pub const CHIP: f32 = 24.0;
    /// Padding on each side of a chip's label.
    pub const CHIP_PAD: f32 = 8.0;
    /// Gap between chips.
    pub const CHIP_GAP: f32 = 6.0;
    /// Width of the detail pane (full screen).
    pub const DETAIL_WIDTH: f32 = 380.0;
    /// Initial size of the compact panel.
    pub const WINDOW_SIZE: [f32; 2] = [600.0, 720.0];
    /// Smallest size the compact panel can be resized to.
    pub const MIN_SIZE: [f32; 2] = [460.0, 360.0];
}

/// Font sizes in logical pixels.
pub mod type_size {
    /// Port in the detail pane.
    pub const DISPLAY: f32 = 30.0;
    /// Titles in the detail pane and the empty state.
    pub const TITLE: f32 = 17.0;
    /// The search field.
    pub const SEARCH: f32 = 19.0;
    /// Row titles and ports.
    pub const PRIMARY: f32 = 15.0;
    /// Subtitles and values.
    pub const SECONDARY: f32 = 13.0;
    /// Footer, column headers, captions.
    pub const SMALL: f32 = 12.0;
}

/// Motion: spring responses (seconds to reach the target, critically damped)
/// and the few fixed durations left.
pub mod motion {
    /// The selection pill gliding between rows.
    pub const SELECT: f32 = 0.30;
    /// Hover fills and revealed actions.
    pub const HOVER: f32 = 0.16;
    /// Switch knob.
    pub const SWITCH: f32 = 0.24;
    /// The panel content appearing.
    pub const APPEAR: f32 = 0.22;
    /// Row fade-out after a kill.
    pub const FADE: f32 = 0.150;
    /// Row collapse after the fade.
    pub const COLLAPSE: f32 = 0.120;
    /// Refresh indicator pulse.
    pub const PULSE: f32 = 0.40;
    /// How long the `Kill tree?` confirmation stays armed.
    pub const CONFIRM_SECS: f32 = 3.0;
}

const UI_SEMIBOLD: &str = "ui-semibold";
const DISPLAY: &str = "display";
const ICONS: &str = "phosphor";

/// A font face. Text comes in two weights (regular, semibold) plus `Display`,
/// the semibold cut at a large optical size for big numbers; numbers in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// UI text, regular.
    Ui,
    /// UI text, semibold.
    UiSemibold,
    /// Large headings: semibold, display optical size.
    Display,
    /// Numbers, regular.
    Mono,
    /// Phosphor icons.
    Icon,
}

/// A font id for `face` at `size`.
pub fn font(face: Face, size: f32) -> FontId {
    let family = match face {
        Face::Ui => FontFamily::Proportional,
        Face::UiSemibold => FontFamily::Name(UI_SEMIBOLD.into()),
        Face::Display => FontFamily::Name(DISPLAY.into()),
        Face::Mono => FontFamily::Monospace,
        Face::Icon => FontFamily::Name(ICONS.into()),
    };
    FontId::new(size, family)
}

/// Letter spacing for text of `size`, in points: large text is tightened,
/// small text opened up, body text left alone.
pub fn tracking(size: f32) -> f32 {
    if size >= 24.0 {
        -0.02 * size
    } else if size >= 16.0 {
        -0.01 * size
    } else if size <= 12.0 {
        0.012 * size
    } else {
        0.0
    }
}

/// Inter (SIL OFL 1.1), bundled as the UI text fallback.
static INTER: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");
/// JetBrains Mono (SIL OFL 1.1), bundled as the numbers fallback.
static JETBRAINS_MONO: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Variable.ttf");

/// A face from a variable font: weight, and optical size where the font has one.
fn variable(bytes: Blob, weight: f32, optical_size: f32) -> FontData {
    FontData::from_blob(bytes, 0).tweak(FontTweak {
        coords: VariationCoords::new([(*b"wght", weight), (*b"opsz", optical_size)]),
        ..Default::default()
    })
}

fn system_font(file: &str) -> Option<Blob> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let bytes = std::fs::read(std::path::Path::new(&root).join("Fonts").join(file)).ok()?;
    Some(Arc::new(bytes))
}

/// Regular, semibold and display faces: from a system variable font, else its
/// two static files (when given), else the bundled variable font.
fn font_set(
    variable_file: &str,
    statics: Option<[&str; 2]>,
    bundled: &'static [u8],
) -> [FontData; 3] {
    let from_variable = |blob: Blob| {
        [
            variable(blob.clone(), 400.0, 14.0),
            variable(blob.clone(), 600.0, 14.0),
            variable(blob, 600.0, 32.0),
        ]
    };
    if let Some(blob) = system_font(variable_file) {
        return from_variable(blob);
    }
    if let Some([Some(regular), Some(semibold)]) = statics.map(|files| files.map(system_font)) {
        return [
            FontData::from_blob(regular, 0),
            FontData::from_blob(semibold.clone(), 0),
            FontData::from_blob(semibold, 0),
        ];
    }
    from_variable(Arc::new(bundled))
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

    let [ui_regular, ui_semibold, display] =
        font_set("SegUIVar.ttf", Some(["segoeui.ttf", "seguisb.ttf"]), INTER);
    let [mono_regular, _, _] = font_set("CascadiaMono.ttf", None, JETBRAINS_MONO);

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
            FontFamily::Name(DISPLAY.into()),
            DISPLAY,
            display,
            &text_fallbacks,
        ),
        (
            FontFamily::Monospace,
            "mono-regular",
            mono_regular,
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
    let c = Color32::from;
    let mut v = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(c(palette.text));
    v.weak_text_color = Some(c(palette.tertiary));
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = c(palette.popup);
    v.window_stroke = Stroke::new(1.0, Color32::from(palette.frame));
    v.window_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if palette.dark { 90 } else { 30 }),
    };
    v.popup_shadow = v.window_shadow;
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.text_edit_bg_color = Some(Color32::TRANSPARENT);
    v.faint_bg_color = c(palette.fill);
    v.hyperlink_color = c(palette.accent);
    v.error_fg_color = c(palette.danger);
    v.selection.bg_fill = Color32::from(palette.accent).gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, c(palette.text));
    v.text_cursor.stroke = Stroke::new(2.0, c(palette.accent));
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = CornerRadius::same(metrics::RADIUS);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c(palette.separator));
    v.widgets.inactive.bg_fill = c(palette.fill);
    v.widgets.inactive.weak_bg_fill = c(palette.fill);
    v.widgets.hovered.bg_fill = c(palette.selected);
    v.widgets.hovered.weak_bg_fill = c(palette.selected);
    v.widgets.active.bg_fill = c(palette.selected);
    v.widgets.active.weak_bg_fill = c(palette.selected);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|style| {
        style.animation_time = motion::HOVER;
        style.spacing.item_spacing = egui::vec2(0.0, 0.0);
        style.spacing.tooltip_width = 280.0;
        style.spacing.window_margin = egui::Margin::symmetric(10, 6);
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
        style
            .text_styles
            .insert(egui::TextStyle::Body, font(Face::Ui, type_size::SECONDARY));
        style
            .text_styles
            .insert(egui::TextStyle::Small, font(Face::Ui, type_size::SMALL));
        style.text_styles.insert(
            egui::TextStyle::Button,
            font(Face::Ui, type_size::SECONDARY),
        );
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

    #[test]
    fn tracking_tightens_large_text_and_opens_small_text() {
        assert!(tracking(30.0) < tracking(17.0));
        assert!(tracking(17.0) < 0.0);
        assert_eq!(tracking(14.0), 0.0);
        assert!(tracking(11.0) > 0.0);
    }

    #[test]
    fn appearance_cycles_and_round_trips() {
        let mut a = Appearance::System;
        for _ in 0..3 {
            assert_eq!(Appearance::from_key(a.key()), a);
            a = a.next();
        }
        assert_eq!(a, Appearance::System);
        assert_eq!(Appearance::from_key("bogus"), Appearance::System);
        assert!(Appearance::System.is_light(true));
        assert!(!Appearance::Dark.is_light(true));
        assert!(Appearance::Light.is_light(false));
    }

    #[test]
    fn without_a_material_the_window_is_opaque() {
        assert!(Palette::new(false, true).translucent());
        assert!(!Palette::new(false, false).translucent());
        assert!(!Palette::new(true, false).translucent());
    }
}
