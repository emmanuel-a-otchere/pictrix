//! RAW decoding abstraction.
//!
//! Ported (simplified) from CalibRaw's `pipeline/raw_loader.rs`.
//! Defines a backend-agnostic `RawDecoder` trait with a unified `LoadedRaw`
//! output type. Backends (rawler, LibRaw) implement the trait.
//!
//! The `rawler` backend is available behind the `rawler-backend` feature flag.
//! LibRaw support can be added as a separate backend implementation.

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
}

impl CfaKind {
    /// Number of channels in the CFA pattern period.
    pub fn period(&self) -> usize {
        match self {
            CfaKind::BayerRggb
            | CfaKind::BayerBggr
            | CfaKind::BayerGrbg
            | CfaKind::BayerGbrg => 2,
            CfaKind::XTrans => 6,
            CfaKind::Foveon | CfaKind::LinearRgb => 1,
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
    /// Camera-to-XYZ color matrix (3x3, row-major).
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

    /// Convert raw sensor samples to normalized linear RGB floats.
    /// Returns a Vec of f32 with 3 channels per pixel (demosaiced via bilinear).
    pub fn to_linear_rgb(&self) -> Vec<f32> {
        let pixel_count = (self.width * self.height) as usize;
        let mut rgb = vec![0.0f32; pixel_count * 3];
        let w = self.width as usize;
        let h = self.height as usize;

        let white = self.white_level as f32;

        match self.cfa_kind {
            CfaKind::LinearRgb | CfaKind::Foveon => {
                // Already full-color: direct conversion
                for i in 0..pixel_count {
                    let v = (self.raw_pixels[i] as f32 - self.black_levels[0]) / white;
                    rgb[i * 3] = v;
                    rgb[i * 3 + 1] = v;
                    rgb[i * 3 + 2] = v;
                }
            }
            _ => {
                // Bilinear demosaic for Bayer/X-Trans
                for y in 0..h {
                    for x in 0..w {
                        let idx = y * w + x;
                        let raw = (self.raw_pixels[idx] as f32 - self.black_levels[0]) / white;
                        let color = self.cfa_kind.color_at(x, y);

                        // Simple bilinear: spread each photosite value to its color
                        // channel and interpolate missing channels from neighbors
                        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                                let nidx = ny as usize * w + nx as usize;
                                let ncolor = self.cfa_kind.color_at(nx as usize, ny as usize);
                                let nraw = (self.raw_pixels[nidx] as f32
                                    - self.black_levels[ncolor.min(3)])
                                    / white;
                                let weight = if dx == 0 && dy == 0 { 2.0 } else { 1.0 };
                                rgb[idx * 3 + ncolor] += nraw * weight;
                            }
                        }

                        // Normalize by accumulated weight
                        for c in 0..3 {
                            let count = self.count_color_neighbors(x, y, c, w, h);
                            if count > 0.0 {
                                rgb[idx * 3 + c] /= count;
                            }
                        }

                        // Ensure the photosite's own color is accurate
                        rgb[idx * 3 + color] = raw;
                    }
                }
            }
        }

        rgb
    }

    fn count_color_neighbors(&self, x: usize, y: usize, color: usize, w: usize, h: usize) -> f32 {
        let mut count = 0.0f32;
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                if self.cfa_kind.color_at(nx as usize, ny as usize) == color {
                    count += if dx == 0 && dy == 0 { 2.0 } else { 1.0 };
                }
            }
        }
        count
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
        "raw", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "raf", "orf", "rw2",
        "rwl", "dng", "pef", "ptx", "srw", "x3f", "erf", "kdc", "dcr", "mrw", "mos", "iiq",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| RAW_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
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
