//! System tray icon, tooltip and context menu.

use std::sync::mpsc::Sender;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::{self, PhysicalRect};
use crate::theme::{self, Appearance, Rgb};
use crate::AppEvent;

const OPEN: &str = "open";
const SYSTEM: &str = "system";
const AUTOSTART: &str = "autostart";
const QUIT: &str = "quit";
/// Prefix of the appearance items' ids; the rest is [`Appearance::key`].
const APPEARANCE_PREFIX: &str = "appearance-";

/// The tray icon and its menu.
pub struct Tray {
    icon: TrayIcon,
    system_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
    appearance_items: Vec<(Appearance, CheckMenuItem)>,
    light_taskbar: bool,
}

impl Tray {
    /// Creates the tray icon. Must run on the UI thread. Events are forwarded to
    /// `events`, and `wake` is called so the (possibly hidden) UI processes them.
    pub fn new(
        events: Sender<AppEvent>,
        wake: impl Fn() + Send + Sync + Clone + 'static,
        appearance: Appearance,
    ) -> Result<Self> {
        let appearance_items: Vec<(Appearance, CheckMenuItem)> = Appearance::ALL
            .into_iter()
            .map(|a| {
                let id = format!("{APPEARANCE_PREFIX}{}", a.key());
                (
                    a,
                    CheckMenuItem::with_id(id, a.label(), true, a == appearance, None),
                )
            })
            .collect();
        let appearance_menu = Submenu::with_items(
            "Appearance",
            true,
            &appearance_items
                .iter()
                .map(|(_, item)| item as &dyn tray_icon::menu::IsMenuItem)
                .collect::<Vec<_>>(),
        )
        .context("building appearance menu")?;
        let system_item =
            CheckMenuItem::with_id(SYSTEM, "Show system processes", true, false, None);
        let autostart_item = CheckMenuItem::with_id(
            AUTOSTART,
            "Start with Windows",
            true,
            platform::autostart_enabled(),
            None,
        );
        // TODO(v2): a Settings item (hotkey, poll intervals) opening a settings window.
        let menu = Menu::with_items(&[
            &MenuItem::with_id(OPEN, "Open", true, None),
            &PredefinedMenuItem::separator(),
            &system_item,
            &appearance_menu,
            &autostart_item,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id(QUIT, "Quit", true, None),
        ])
        .context("building tray menu")?;

        let light_taskbar = platform::taskbar_uses_light_theme();
        let icon = TrayIconBuilder::new()
            .with_tooltip("Sikandar")
            .with_icon(glyph_icon(light_taskbar)?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .context("creating tray icon")?;

        let tx = events.clone();
        let wake_tray = wake.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let anchor = PhysicalRect {
                    x: rect.position.x as i32,
                    y: rect.position.y as i32,
                    width: rect.size.width as i32,
                    height: rect.size.height as i32,
                };
                let _ = tx.send(AppEvent::Toggle(Some(anchor)));
                wake_tray();
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let id: &str = event.id.as_ref();
            let app_event = match id {
                OPEN => AppEvent::Show,
                SYSTEM => AppEvent::ToggleSystem,
                AUTOSTART => AppEvent::ToggleAutostart,
                QUIT => AppEvent::Quit,
                _ => match id.strip_prefix(APPEARANCE_PREFIX) {
                    Some(key) => AppEvent::SetAppearance(Appearance::from_key(key)),
                    None => return,
                },
            };
            let _ = events.send(app_event);
            wake();
        })));

        Ok(Self {
            icon,
            system_item,
            autostart_item,
            appearance_items,
            light_taskbar,
        })
    }

    /// Updates the tooltip with the number of listening ports.
    pub fn set_count(&self, count: usize) {
        let noun = if count == 1 { "port" } else { "ports" };
        let _ = self
            .icon
            .set_tooltip(Some(format!("Sikandar — {count} {noun}")));
    }

    /// Re-renders the glyph if the taskbar switched between light and dark.
    pub fn sync_theme(&mut self) {
        let light = platform::taskbar_uses_light_theme();
        if light != self.light_taskbar {
            if let Ok(icon) = glyph_icon(light) {
                let _ = self.icon.set_icon(Some(icon));
                self.light_taskbar = light;
            }
        }
    }

    /// The tray icon rectangle in physical pixels, if the shell reports one.
    pub fn anchor(&self) -> Option<PhysicalRect> {
        self.icon.rect().map(|rect| PhysicalRect {
            x: rect.position.x as i32,
            y: rect.position.y as i32,
            width: rect.size.width as i32,
            height: rect.size.height as i32,
        })
    }

    /// Mirrors the "Show system processes" state in the menu.
    pub fn set_include_system(&self, on: bool) {
        self.system_item.set_checked(on);
    }

    /// Checks the menu item for `appearance` and unchecks the others.
    pub fn set_appearance(&self, appearance: Appearance) {
        for (a, item) in &self.appearance_items {
            item.set_checked(*a == appearance);
        }
    }

    /// Mirrors the autostart state in the menu.
    pub fn set_autostart(&self, on: bool) {
        self.autostart_item.set_checked(on);
    }
}

fn glyph_icon(light_taskbar: bool) -> Result<Icon> {
    let palette = theme::Palette::new(light_taskbar, false);
    let size = (16.0 * platform::system_scale()).round().max(16.0) as u32;
    Icon::from_rgba(glyph(size, palette.text.rgb()), size, size).context("rendering tray glyph")
}

/// Renders the Sikandar mark — a port socket: a rounded square outline with two
/// pins — as anti-aliased RGBA at `size`×`size`.
pub fn glyph(size: u32, color: Rgb) -> Vec<u8> {
    let s = size as f32;
    let c = s / 2.0;
    let stroke = (s * 0.09).max(1.25);
    let half = s * 0.40 - stroke / 2.0;
    let radius = s * 0.16;
    let pin_dx = s * 0.13;
    let pin_half_len = s * 0.10;
    let pin_radius = (s * 0.055).max(0.9);

    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let ring = rounded_box(px, py, half, radius).abs() - stroke / 2.0;
            let pin = |dx: f32| capsule(px - dx, py, pin_half_len) - pin_radius;
            let d = ring.min(pin(-pin_dx)).min(pin(pin_dx));
            let alpha = (0.5 - d).clamp(0.0, 1.0);
            rgba.extend_from_slice(&[color.r, color.g, color.b, (alpha * 255.0).round() as u8]);
        }
    }
    rgba
}

/// Signed distance to a square of half-size `half` with corner radius `r`.
fn rounded_box(x: f32, y: f32, half: f32, r: f32) -> f32 {
    let qx = x.abs() - half + r;
    let qy = y.abs() - half + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Distance to a vertical segment from `-half_len` to `half_len` on the y axis.
fn capsule(x: f32, y: f32, half_len: f32) -> f32 {
    let dy = y.abs() - half_len;
    (x.powi(2) + dy.max(0.0).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_is_opaque_on_the_outline_and_clear_in_the_corner() {
        let size = 32;
        let px = glyph(
            size,
            Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
        );
        assert_eq!(px.len(), (size * size * 4) as usize);
        let alpha = |x: u32, y: u32| px[((y * size + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0, "corner must be transparent");
        assert_eq!(alpha(16, 4), 255, "top edge of the outline");
        assert_eq!(alpha(16 - 4, 16), 255, "left pin");
        assert_eq!(alpha(16, 16), 0, "between the pins");
    }

    /// Regenerates `assets/icons` from [`glyph`]. Run with
    /// `cargo test -p sikandar-app -- --ignored write_icon_assets`.
    #[test]
    #[ignore = "writes files into assets/icons"]
    fn write_icon_assets() -> std::io::Result<()> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");
        let tray_sizes = [16, 20, 24, 32, 40, 48];
        // A light taskbar gets the dark glyph and vice versa.
        for (name, light_taskbar) in [("tray-light.ico", true), ("tray-dark.ico", false)] {
            let color = theme::Palette::new(light_taskbar, false).text.rgb();
            let images = tray_sizes.map(|s| (s, glyph(s, color)));
            std::fs::write(dir.join(name), ico(&images))?;
        }
        let app = [16, 24, 32, 48, 64, 256].map(|s| (s, app_tile(s)));
        std::fs::write(dir.join("sikandar.ico"), ico(&app))
    }

    /// The application icon: the light glyph on a dark rounded tile.
    fn app_tile(size: u32) -> Vec<u8> {
        let dark = theme::Palette::new(false, false);
        let mark = glyph(size, dark.text.rgb());
        let tile_color = dark.window.rgb();
        let c = size as f32 / 2.0;
        let mut out = Vec::with_capacity(mark.len());
        for (i, px) in mark.chunks_exact(4).enumerate() {
            let (x, y) = ((i as u32 % size) as f32, (i as u32 / size) as f32);
            let d = rounded_box(x + 0.5 - c, y + 0.5 - c, c - 0.5, size as f32 * 0.22);
            let tile = (0.5 - d).clamp(0.0, 1.0);
            let a = f32::from(px[3]) / 255.0;
            let mix = |g: u8, t: u8| (f32::from(t) * (1.0 - a) + f32::from(g) * a).round() as u8;
            out.extend_from_slice(&[
                mix(px[0], tile_color.r),
                mix(px[1], tile_color.g),
                mix(px[2], tile_color.b),
                (tile * 255.0).round() as u8,
            ]);
        }
        out
    }

    /// Encodes square RGBA images as a `.ico` with 32-bit BMP entries.
    fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut head = Vec::new();
        let mut body = Vec::new();
        head.extend_from_slice(&[0, 0, 1, 0]);
        head.extend_from_slice(&(images.len() as u16).to_le_bytes());
        let mut offset = 6 + 16 * images.len() as u32;
        for (size, rgba) in images {
            let mask_row = size.div_ceil(32) * 4;
            let mut bmp = Vec::new();
            for field in [40, *size, size * 2] {
                bmp.extend_from_slice(&field.to_le_bytes());
            }
            bmp.extend_from_slice(&1u16.to_le_bytes());
            bmp.extend_from_slice(&32u16.to_le_bytes());
            for field in [0, size * size * 4 + mask_row * size, 0, 0, 0, 0] {
                bmp.extend_from_slice(&field.to_le_bytes());
            }
            for row in rgba.chunks_exact(*size as usize * 4).rev() {
                for px in row.chunks_exact(4) {
                    bmp.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
            }
            bmp.resize(bmp.len() + (mask_row * size) as usize, 0);

            let dim = if *size >= 256 { 0 } else { *size as u8 };
            head.extend_from_slice(&[dim, dim, 0, 0]);
            head.extend_from_slice(&1u16.to_le_bytes());
            head.extend_from_slice(&32u16.to_le_bytes());
            head.extend_from_slice(&(bmp.len() as u32).to_le_bytes());
            head.extend_from_slice(&offset.to_le_bytes());
            offset += bmp.len() as u32;
            body.extend(bmp);
        }
        head.extend(body);
        head
    }
}
