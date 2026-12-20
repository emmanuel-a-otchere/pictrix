//! RAW decoding abstraction.
//!
//! Ported (simplified) from CalibRaw's `pipeline/raw_loader.rs`.
//! Defines a backend-agnostic `RawDecoder` trait with a unified `LoadedRaw`
//! output type. Backends (rawler, LibRaw) implement the trait.
//!
//! The Rawler backend is available by default. LibRaw support remains a separate backend implementation.

mod rawler_loader;
pub use rawler_loader::RawlerDecoder;

use crate::color_math::{bradford_adaptation, xyz_d65_to_linear_srgb, D65_XYZ, DNG_PCS_D50_XYZ};
use crate::matrix::{transform, IDENTITY3};
use crate::raster::{RasterError, RasterImage, RasterSourceKind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

/// One value per photosite, unchanged once the RAW is decoded.
/// Clones share the samples via `Arc`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SensorSamples(Arc<Vec<u16>>);

impl SensorSamples {
    pub fn new(samples: Vec<u16>) -> Self {
        Self(Arc::new(samples))
    }

    /// Get mutable access, copying first if shared.
    pub fn make_mut(&mut self) -> &mut Vec<u16> {
        Arc::make_mut(&mut self.0)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::ops::Deref for SensorSamples {
    type Target = [u16];

    fn deref(&self) -> &[u16] {
        &self.0
    }
}

impl From<Vec<u16>> for SensorSamples {
    fn from(samples: Vec<u16>) -> Self {
        Self::new(samples)
    }
}

/// CFA (Color Filter Array) pattern kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CfaKind {
    /// Bayer RGGB pattern.
    BayerRggb,
    /// Bayer BGGR pattern.
    BayerBggr,
    /// Bayer GRBG pattern.
    BayerGrbg,
    /// Bayer GBRG pattern.
    BayerGbrg,
    /// Fujifilm X-Trans pattern.
    XTrans,
    /// Foveon (full color at each photosite).
    Foveon,
    /// Linear RGB (already demosaiced, e.g., DNG linear).
    LinearRgb,
    Monochrome,
}

impl CfaKind {
    /// Number of channels in the CFA pattern period.
    pub fn period(&self) -> usize {
        match self {
            CfaKind::BayerRggb | CfaKind::BayerBggr | CfaKind::BayerGrbg | CfaKind::BayerGbrg => 2,
            CfaKind::XTrans => 6,
            CfaKind::Foveon | CfaKind::LinearRgb | CfaKind::Monochrome => 1,
        }
    }

    /// Get the color index (0=R, 1=G, 2=B) at a given position.
    pub fn color_at(&self, x: usize, y: usize) -> usize {
        match self {
            CfaKind::BayerRggb => match (y % 2, x % 2) {
                (0, 0) => 0, // R
                (0, 1) => 1, // G
                (1, 0) => 1, // G
                (1, 1) => 2, // B
                _ => unreachable!(),
            },
            CfaKind::BayerBggr => match (y % 2, x % 2) {
                (0, 0) => 2, // B
                (0, 1) => 1, // G
                (1, 0) => 1, // G
                (1, 1) => 0, // R
                _ => unreachable!(),
            },
            CfaKind::BayerGrbg => match (y % 2, x % 2) {
                (0, 0) => 1, // G
                (0, 1) => 0, // R
                (1, 0) => 2, // B
                (1, 1) => 1, // G
                _ => unreachable!(),
            },
            CfaKind::BayerGbrg => match (y % 2, x % 2) {
                (0, 0) => 1, // G
                (0, 1) => 2, // B
                (1, 0) => 0, // R
                (1, 1) => 1, // G
                _ => unreachable!(),
            },
            CfaKind::XTrans => {
                // Simplified X-Trans 6x6 pattern
                const XTRANS: [[usize; 6]; 6] = [
                    [1, 1, 2, 1, 1, 0],
                    [1, 1, 0, 1, 1, 2],
                    [2, 0, 1, 2, 0, 1],
                    [1, 1, 2, 1, 1, 0],
                    [1, 1, 0, 1, 1, 2],
                    [0, 2, 1, 0, 2, 1],
                ];
                XTRANS[y % 6][x % 6]
            }
            CfaKind::Foveon | CfaKind::LinearRgb => 0,
            CfaKind::Monochrome => 1,
        }
    }

    pub fn channel_at(&self, x: usize, y: usize) -> usize {
        match self {
            CfaKind::BayerRggb | CfaKind::BayerBggr | CfaKind::BayerGrbg | CfaKind::BayerGbrg => {
                match self.color_at(x, y) {
                    0 => 0,
                    2 => 2,
                    _ => {
                        let red_y = (0..2)
                            .find(|&row| (0..2).any(|column| self.color_at(column, row) == 0))
                            .unwrap_or(0);
                        if y % 2 == red_y {
                            1
                        } else {
                            3
                        }
                    }
                }
            }
            CfaKind::XTrans => self.color_at(x, y),
            CfaKind::Foveon | CfaKind::LinearRgb | CfaKind::Monochrome => 0,
        }
    }
}

/// Capture metadata extracted from the RAW file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CaptureMetadata {
    /// Shutter speed in seconds.
    pub shutter_seconds: f32,
    /// ISO sensitivity.
    pub iso: f32,
    /// Aperture f-number.
    pub aperture: f32,
    /// Focal length in mm.
    pub focal_length_mm: f32,
    /// Focus distance in meters (0.0 = unknown/infinity).
    pub focus_distance_m: f32,
    /// Exposure compensation in EV.
    pub ev_compensation: f32,
    /// Timestamp (Unix ms).
    pub timestamp_ms: u64,
    /// Orientation (1-8, EXIF orientation).
    pub orientation: u8,
    /// GPS latitude (if available).
    pub gps_latitude: Option<f64>,
    /// GPS longitude (if available).
    pub gps_longitude: Option<f64>,
}

/// A fully decoded RAW image.
#[derive(Clone, Debug)]
pub struct LoadedRaw {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Camera manufacturer.
    pub camera_make: String,
    /// Camera model.
    pub camera_model: String,
    /// Lens manufacturer.
    pub lens_make: String,
    /// Lens model.
    pub lens_model: String,
    /// Focal length in mm.
    pub focal_length: f32,
    /// Aperture f-number.
    pub aperture: f32,
    /// Focus distance in meters.
    pub focus_distance: f32,
    /// Capture metadata (shutter, ISO, etc.).
    pub capture_metadata: CaptureMetadata,
    /// CFA pattern kind.
    pub cfa_kind: CfaKind,
    /// Raw sensor samples (one u16 per photosite).
    pub raw_pixels: SensorSamples,
    /// As-shot white balance multipliers [R, G1, B, G2].
    pub wb_coeffs: [f32; 4],
    /// Black level per CFA channel.
    pub black_levels: [f32; 4],
    /// White level (saturation point).
    pub white_level: u32,
    /// Camera-to-XYZ D50 color matrix (3x3, row-major).
    pub color_matrix: [[f32; 3]; 3],
    /// Bits per pixel in the original encoding.
    pub bits_per_pixel: u8,
}

impl LoadedRaw {
    /// Create a synthetic LoadedRaw for testing.
    pub fn synthetic(width: u32, height: u32, cfa: CfaKind) -> Self {
        let samples: Vec<u16> = (0..width * height)
            .map(|i| ((i * 7 + 13) % 65535) as u16)
            .collect();
        Self {
            width,
            height,
            camera_make: "TestMake".to_string(),
            camera_model: "TestModel".to_string(),
            lens_make: String::new(),
            lens_model: String::new(),
            focal_length: 50.0,
            aperture: 2.8,
            focus_distance: 0.0,
            capture_metadata: CaptureMetadata {
                shutter_seconds: 1.0 / 125.0,
                iso: 200.0,
                aperture: 2.8,
                focal_length_mm: 50.0,
                ..CaptureMetadata::default()
            },
            cfa_kind: cfa,
            raw_pixels: SensorSamples::new(samples),
            wb_coeffs: [1.0, 1.0, 1.0, 1.0],
            black_levels: [0.0; 4],
            white_level: 65535,
            color_matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            bits_per_pixel: 14,
        }
    }

    /// Convert raw sensor samples to demosaiced linear-sRGB floats.
    pub fn to_linear_rgb(&self) -> Vec<f32> {
        let width = self.width as usize;
        let height = self.height as usize;
        let pixel_count = width * height;
        if self.raw_pixels.len() != pixel_count {
            return Vec::new();
        }
        let mut rgb = vec![0.0f32; pixel_count * 3];
        if matches!(
            self.cfa_kind,
            CfaKind::LinearRgb | CfaKind::Foveon | CfaKind::Monochrome
        ) {
            for (index, pixel) in rgb.chunks_exact_mut(3).enumerate() {
                let value = self.normalized_sample(index, index % width, index / width);
                pixel.copy_from_slice(&[value, value, value]);
            }
            return rgb;
        }

        let radius: i32 = if self.cfa_kind.period() == 2 { 1 } else { 2 };
        for y in 0..height {
            for x in 0..width {
                let index = y * width + x;
                for channel in 0..3 {
                    let mut sum = 0.0;
                    let mut weight_sum = 0.0;
                    for dy in -radius..=radius {
                        for dx in -radius..=radius {
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            if nx < 0
                                || ny < 0
                                || nx >= width as i32
                                || ny >= height as i32
                                || self.cfa_kind.color_at(nx as usize, ny as usize) != channel
                            {
                                continue;
                            }
                            let distance = (dx * dx + dy * dy) as f32;
                            let weight = if distance == 0.0 { 1.0 } else { 1.0 / distance };
                            sum += self.normalized_sample(
                                ny as usize * width + nx as usize,
                                nx as usize,
                                ny as usize,
                            ) * weight;
                            weight_sum += weight;
                        }
                    }
                    if weight_sum > 0.0 {
                        rgb[index * 3 + channel] = sum / weight_sum;
                    }
                }
                let own_color = self.cfa_kind.color_at(x, y);
                rgb[index * 3 + own_color] = self.normalized_sample(index, x, y);
            }
        }

        let adaptation = bradford_adaptation(DNG_PCS_D50_XYZ, D65_XYZ).unwrap_or(IDENTITY3);
        let green = if self.wb_coeffs[1].is_finite()
            && self.wb_coeffs[3].is_finite()
            && self.wb_coeffs[1] > 0.0
            && self.wb_coeffs[3] > 0.0
        {
            (self.wb_coeffs[1] + self.wb_coeffs[3]) * 0.5
        } else {
            1.0
        };
        for pixel in rgb.chunks_exact_mut(3) {
            let balanced = [
                pixel[0] * self.wb_coeffs[0],
                pixel[1] * green,
                pixel[2] * self.wb_coeffs[2],
            ];
            let xyz = transform(self.color_matrix, balanced);
            let d65 = transform(adaptation, xyz);
            let converted = xyz_d65_to_linear_srgb(d65);
            for (target, value) in pixel.iter_mut().zip(converted) {
                *target = if value.is_finite() {
                    value.max(0.0)
                } else {
                    0.0
                };
            }
        }
        rgb
    }

    fn normalized_sample(&self, index: usize, x: usize, y: usize) -> f32 {
        let channel = self.cfa_kind.channel_at(x, y);
        let black = self.black_levels[channel];
        let scale = (self.white_level as f32 - black).max(1e-6);
        (self.raw_pixels[index] as f32 - black).max(0.0) / scale
    }

    pub fn to_raster_image(&self, max_dimension: u32) -> Result<RasterImage, RawError> {
        let image = RasterImage::new(self.width, self.height, self.to_linear_rgb())?
            .with_source_kind(RasterSourceKind::Raw);
        Ok(image.resized(max_dimension))
    }
}

/// Errors from RAW decoding.
#[derive(Debug, thiserror::Error)]
pub enum RawError {
    #[error("Unsupported RAW format: {0}")]
    UnsupportedFormat(String),

    #[error("Refused format: {0}")]
    RefusedFormat(String),

    #[error("Decode failed: {0}")]
    DecodeFailed(String),

    #[error("Image conversion failed: {0}")]
    Image(#[from] RasterError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("File not found: {0}")]
    NotFound(String),
}

/// Backend-agnostic RAW decoder trait.
///
/// Implementations exist for rawler (pure Rust) and optionally LibRaw.
/// The app selects the best available backend at runtime.
pub trait RawDecoder: Send + Sync {
    /// Check if this decoder can handle the given file.
    fn can_decode(&self, path: &Path) -> bool;

    /// Decode a RAW file into a LoadedRaw.
    fn decode(&self, path: &Path) -> Result<LoadedRaw, RawError>;

    /// Backend name for diagnostics.
    fn name(&self) -> &'static str;
}

/// Detect if a file is a RAW format by extension.
pub fn is_raw_extension(path: &Path) -> bool {
    const RAW_EXTENSIONS: &[&str] = &[
        "raw", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2", "rwl",
        "dng", "pef", "ptx", "srw", "x3f", "erf", "kdc", "dcr", "mrw", "mos", "iiq",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| RAW_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn load_raw_file(path: &Path) -> Result<LoadedRaw, RawError> {
    if !path.exists() {
        return Err(RawError::NotFound(path.display().to_string()));
    }
    if !is_raw_extension(path) {
        return Err(RawError::RefusedFormat(path.display().to_string()));
    }
    RawlerDecoder.decode(path)
}

/// A mock decoder for testing — generates synthetic RAW data.
pub struct MockRawDecoder;

impl RawDecoder for MockRawDecoder {
    fn can_decode(&self, path: &Path) -> bool {
        is_raw_extension(path)
    }

    fn decode(&self, path: &Path) -> Result<LoadedRaw, RawError> {
        if !path.exists() {
            return Err(RawError::NotFound(path.display().to_string()));
        }
        Ok(LoadedRaw::synthetic(64, 64, CfaKind::BayerRggb))
    }

    fn name(&self) -> &'static str {
        "mock"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensor_samples() {
        let samples = SensorSamples::new(vec![1, 2, 3, 4]);
        assert_eq!(samples.len(), 4);
        assert_eq!(samples[0], 1);

        let cloned = samples.clone();
        assert_eq!(cloned.len(), 4);
        // Arc-shared: same underlying data
        assert!(Arc::ptr_eq(&samples.0, &cloned.0));
    }

    #[test]
    fn test_cfa_kind_bayer() {
        let cfa = CfaKind::BayerRggb;
        assert_eq!(cfa.color_at(0, 0), 0); // R
        assert_eq!(cfa.color_at(1, 0), 1); // G
        assert_eq!(cfa.color_at(0, 1), 1); // G
        assert_eq!(cfa.color_at(1, 1), 2); // B
        assert_eq!(cfa.period(), 2);
    }

    #[test]
    fn test_cfa_kind_xtrans() {
        let cfa = CfaKind::XTrans;
        assert_eq!(cfa.period(), 6);
        // Just verify it returns valid color indices
        for y in 0..6 {
            for x in 0..6 {
                let c = cfa.color_at(x, y);
                assert!(c <= 2);
            }
        }
    }

    #[test]
    fn test_loaded_raw_synthetic() {
        let raw = LoadedRaw::synthetic(32, 32, CfaKind::BayerRggb);
        assert_eq!(raw.width, 32);
        assert_eq!(raw.height, 32);
        assert_eq!(raw.raw_pixels.len(), 32 * 32);
        assert_eq!(raw.camera_make, "TestMake");
    }

    #[test]
    fn test_loaded_raw_to_linear_rgb() {
        let raw = LoadedRaw::synthetic(16, 16, CfaKind::BayerRggb);
        let rgb = raw.to_linear_rgb();
        assert_eq!(rgb.len(), 16 * 16 * 3);
        // All values should be finite and non-negative
        for v in &rgb {
            assert!(v.is_finite());
            assert!(*v >= 0.0);
        }
    }

    #[test]
    fn test_is_raw_extension() {
        assert!(is_raw_extension(Path::new("photo.CR3")));
        assert!(is_raw_extension(Path::new("photo.nef")));
        assert!(is_raw_extension(Path::new("photo.dng")));
        assert!(is_raw_extension(Path::new("photo.arw")));
        assert!(!is_raw_extension(Path::new("photo.jpg")));
        assert!(!is_raw_extension(Path::new("photo.png")));
    }

    #[test]
    fn test_mock_decoder() {
        let decoder = MockRawDecoder;
        assert_eq!(decoder.name(), "mock");
        assert!(decoder.can_decode(Path::new("test.cr3")));
        assert!(!decoder.can_decode(Path::new("test.jpg")));
    }

    #[test]
    fn test_capture_metadata_default() {
        let meta = CaptureMetadata::default();
        assert_eq!(meta.shutter_seconds, 0.0);
        assert_eq!(meta.iso, 0.0);
        assert!(meta.gps_latitude.is_none());
    }
}
