//! Generates the application icons in `assets/icons` from `sikandar.png`.

use std::path::PathBuf;

use anyhow::Result;
use image::imageops::{self, FilterType};
use image::{Rgba, Rgba32FImage, RgbaImage};

/// Sizes drawn as a close-up of the face: the full portrait is unreadable
/// this small. Covers the tray icon at every display scale up to 250%.
const FACE_SIZES: [u32; 6] = [16, 20, 24, 28, 32, 40];
/// Sizes drawn as the full framed portrait.
const FULL_SIZES: [u32; 5] = [48, 64, 96, 128, 256];
/// Size of the PNG used as the window icon.
const WINDOW_SIZE: u32 = 256;
/// The face in `sikandar.png`: left, top and side of a square.
const FACE: (u32, u32, u32) = (140, 30, 360);
/// Corner radius of the face tile, as a fraction of its side.
const FACE_RADIUS: f32 = 0.22;

/// Regenerates the icons. Run with
/// `cargo test -p sikandar-app -- --ignored write_icon_assets`.
#[test]
#[ignore = "writes files into assets/icons"]
fn write_icon_assets() -> Result<()> {
    let dir = icons_dir();
    let master = image::open(dir.join("sikandar.png"))?.to_rgba8();
    let (x, y, side) = FACE;
    let mut face = imageops::crop_imm(&master, x, y, side, side).to_image();
    round_corners(&mut face, side as f32 * FACE_RADIUS);

    let images: Vec<RgbaImage> = FACE_SIZES
        .iter()
        .map(|&size| shrink(&face, size))
        .chain(FULL_SIZES.iter().map(|&size| shrink(&master, size)))
        .collect();
    std::fs::write(dir.join("sikandar.ico"), ico(&images))?;
    shrink(&master, WINDOW_SIZE).save(dir.join("sikandar-window.png"))?;
    Ok(())
}

#[test]
fn icon_has_every_size() -> Result<()> {
    let ico = std::fs::read(icons_dir().join("sikandar.ico"))?;
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    let sizes: Vec<u32> = ico[6..]
        .chunks_exact(16)
        .take(count)
        // 256 does not fit the byte and is stored as 0.
        .map(|entry| if entry[0] == 0 { 256 } else { entry[0].into() })
        .collect();
    assert_eq!(sizes, [FACE_SIZES.as_slice(), &FULL_SIZES].concat());
    Ok(())
}

fn icons_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons")
}

/// Makes everything outside a rounded square of corner radius `radius` clear.
fn round_corners(image: &mut RgbaImage, radius: f32) {
    let half = image.width() as f32 / 2.0;
    for (x, y, px) in image.enumerate_pixels_mut() {
        let dx = ((x as f32 + 0.5 - half).abs() - half + radius).max(0.0);
        let dy = ((y as f32 + 0.5 - half).abs() - half + radius).max(0.0);
        let coverage = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        px[3] = (f32::from(px[3]) * coverage).round() as u8;
    }
}

/// Scales a square image down to `size`. Colours are weighted by alpha, so the
/// hidden colour of clear pixels does not bleed into the edge.
fn shrink(image: &RgbaImage, size: u32) -> RgbaImage {
    let premultiplied = Rgba32FImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0.map(|c| f32::from(c) / 255.0);
        Rgba([r * a, g * a, b * a, a])
    });
    let small = imageops::resize(&premultiplied, size, size, FilterType::Lanczos3);
    RgbaImage::from_fn(size, size, |x, y| {
        let [r, g, b, a] = small.get_pixel(x, y).0;
        let straight = |c: f32| if a > 0.0 { c / a } else { 0.0 };
        Rgba(
            [straight(r), straight(g), straight(b), a]
                .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
        )
    })
}

/// Encodes square images as a `.ico` with 32-bit BMP entries.
fn ico(images: &[RgbaImage]) -> Vec<u8> {
    let mut head = Vec::new();
    let mut body = Vec::new();
    head.extend_from_slice(&[0, 0, 1, 0]);
    head.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for image in images {
        let size = image.width();
        let mask_row = size.div_ceil(32) * 4;
        let mut bmp = Vec::new();
        for field in [40, size, size * 2] {
            bmp.extend_from_slice(&field.to_le_bytes());
        }
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        for field in [0, size * size * 4 + mask_row * size, 0, 0, 0, 0] {
            bmp.extend_from_slice(&field.to_le_bytes());
        }
        for row in image.as_raw().chunks_exact(size as usize * 4).rev() {
            for px in row.chunks_exact(4) {
                bmp.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        }
        bmp.resize(bmp.len() + (mask_row * size) as usize, 0);

        let dim = if size >= 256 { 0 } else { size as u8 };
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
