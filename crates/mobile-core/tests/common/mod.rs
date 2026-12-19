//! Shared test helpers for loading real image fixtures.

use image::GenericImageView;
use mobile_core::pipeline::stack::{FrameExposure, StackFrame};
use std::path::{Path, PathBuf};

/// Get the path to the test fixtures directory.
pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Get the path to the HDR AEB fixture directory.
pub fn hdr_aeb_dir() -> PathBuf {
    fixtures_dir().join("hdr_aeb")
}

/// A loaded test image with its exposure metadata.
pub struct TestImage {
    pub frame: StackFrame,
    #[allow(dead_code)]
    pub filename: String,
}

/// Load a JPEG image and convert it to a StackFrame.
///
/// The image is decoded to RGB8, then converted to linear f32 RGB
/// (normalized 0.0-1.0, sRGB decode approximated with gamma 2.2).
pub fn load_jpeg_as_stack_frame(
    path: &Path,
    ev_compensation: f32,
    iso: f32,
    timestamp_ms: u64,
) -> Result<TestImage, Box<dyn std::error::Error>> {
    let img = image::open(path)?;
    let (width, height) = img.dimensions();
    let rgb = img.to_rgb8();

    let mut data = Vec::with_capacity((width * height * 3) as usize);
    for pixel in rgb.pixels() {
        // sRGB to linear approximation (gamma 2.2)
        let r = srgb_to_linear(pixel[0]);
        let g = srgb_to_linear(pixel[1]);
        let b = srgb_to_linear(pixel[2]);
        data.push(r);
        data.push(g);
        data.push(b);
    }

    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    Ok(TestImage {
        frame: StackFrame {
            id: filename.clone(),
            data,
            width,
            height,
            exposure: Some(FrameExposure {
                shutter_seconds: 1.0 / 125.0,
                iso,
                aperture: 2.8,
                ev_compensation,
            }),
            focus_distance: None,
            timestamp_ms,
            source_kind: mobile_core::raster::RasterSourceKind::Rendered,
        },
        filename,
    })
}

/// Convert an sRGB u8 value to linear f32 (0.0-1.0).
fn srgb_to_linear(value: u8) -> f32 {
    let srgb = value as f32 / 255.0;
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// Load all 5 DJI AEB bracket images as StackFrames.
///
/// Returns frames sorted by EV compensation (darkest to brightest).
/// DJI AEB typically captures at -2, -1, 0, +1, +2 EV.
pub fn load_hdr_aeb_bracket() -> Result<Vec<TestImage>, Box<dyn std::error::Error>> {
    let dir = hdr_aeb_dir();
    let mut entries: Vec<_> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .map(|ext| ext == "jpg" || ext == "jpeg")
                .unwrap_or(false)
        })
        .collect();

    // Sort by filename (sequential capture order)
    entries.sort_by_key(|e| e.file_name());

    // DJI AEB 5-frame bracket: typically -2, -1, 0, +1, +2 EV
    // File sequence 398-402 maps to EV values
    let ev_values = [-2.0, -1.0, 0.0, 1.0, 2.0];
    let iso_values = [100.0, 100.0, 100.0, 100.0, 100.0];

    let mut images = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let ev = ev_values.get(i).copied().unwrap_or(0.0);
        let iso = iso_values.get(i).copied().unwrap_or(100.0);
        let timestamp = 1797059137611 + (i as u64) * 1000;

        let img = load_jpeg_as_stack_frame(&entry.path(), ev, iso, timestamp)?;
        images.push(img);
    }

    Ok(images)
}

/// Downscale a StackFrame to a smaller size for faster testing.
pub fn downscale_frame(frame: &StackFrame, target_width: u32) -> StackFrame {
    if frame.width <= target_width {
        return frame.clone();
    }

    let scale = target_width as f32 / frame.width as f32;
    let new_width = target_width;
    let new_height = (frame.height as f32 * scale) as u32;

    let mut data = Vec::with_capacity((new_width * new_height * 3) as usize);
    for y in 0..new_height {
        for x in 0..new_width {
            let src_x = (x as f32 / scale) as u32;
            let src_y = (y as f32 / scale) as u32;
            let src_idx = ((src_y * frame.width + src_x) * 3) as usize;
            if src_idx + 2 < frame.data.len() {
                data.push(frame.data[src_idx]);
                data.push(frame.data[src_idx + 1]);
                data.push(frame.data[src_idx + 2]);
            }
        }
    }

    StackFrame {
        id: frame.id.clone(),
        data,
        width: new_width,
        height: new_height,
        exposure: frame.exposure,
        focus_distance: frame.focus_distance,
        timestamp_ms: frame.timestamp_ms,
        source_kind: frame.source_kind,
    }
}
