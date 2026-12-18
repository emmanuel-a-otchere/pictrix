//! Sidecar file format for non-destructive edit persistence.
//!
//! Ported (simplified) from CalibRaw's `sidecar.rs`. Stores edit parameters
//! as JSON beside the original photo file. Supports schema versioning
//! and automatic migration from older formats.

use crate::pipeline::basicadj::{ExposureParams, PointCurve};
use crate::pipeline::stack::StackKind;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Current sidecar schema version. Bump for incompatible layout changes.
pub const SIDECAR_SCHEMA_VERSION: u32 = 1;

/// File extension for sidecar files.
pub const SIDECAR_SUFFIX: &str = ".pictrix";

/// A complete sidecar file containing all edit state for a photo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sidecar {
    /// Schema version of this sidecar.
    pub schema_version: u32,
    /// Basic exposure and color adjustments.
    pub exposure: ExposureParams,
    /// Tone curve adjustment.
    pub tone_curve: PointCurve,
    /// Crop rectangle (normalized 0.0 - 1.0).
    pub crop: Option<CropRect>,
    /// Rotation in degrees.
    pub rotation: f32,
    /// Stack metadata if this photo is a stacking result.
    pub stack_info: Option<StackInfo>,
    /// User-applied rating (0-5 stars).
    pub rating: u8,
    /// User-applied color label.
    pub color_label: Option<ColorLabel>,
    /// Whether the photo is marked as favorite.
    pub favorite: bool,
}

impl Sidecar {
    /// Create a new sidecar with default (neutral) settings.
    pub fn new() -> Self {
        Self {
            schema_version: SIDECAR_SCHEMA_VERSION,
            exposure: ExposureParams::neutral(),
            tone_curve: PointCurve::linear(),
            crop: None,
            rotation: 0.0,
            stack_info: None,
            rating: 0,
            color_label: None,
            favorite: false,
        }
    }

    /// Check if the sidecar has any non-default edits.
    pub fn has_edits(&self) -> bool {
        !self.exposure.is_neutral()
            || !self.tone_curve.is_identity()
            || self.crop.is_some()
            || self.rotation.abs() > 1e-6
    }

    /// Serialize to JSON string.
    pub fn to_json(&self) -> Result<String, SidecarError> {
        serde_json::to_string_pretty(self).map_err(SidecarError::Serialize)
    }

    /// Parse from JSON string, applying migrations if needed.
    pub fn from_json(json: &str) -> Result<LoadedSidecar, SidecarError> {
        // First parse just the version
        let version_probe: VersionProbe = serde_json::from_str(json)
            .map_err(SidecarError::Serialize)?;

        let version = version_probe.schema_version;

        if version > SIDECAR_SCHEMA_VERSION {
            return Err(SidecarError::UnsupportedVersion {
                found: version,
                supported: SIDECAR_SCHEMA_VERSION,
            });
        }

        let mut migrated = version < SIDECAR_SCHEMA_VERSION;
        let mut sidecar: Sidecar = serde_json::from_str(json).map_err(SidecarError::Serialize)?;

        // Apply migrations from older versions
        while sidecar.schema_version < SIDECAR_SCHEMA_VERSION {
            sidecar = migrate(sidecar)?;
            migrated = true;
        }

        Ok(LoadedSidecar {
            sidecar,
            migrated,
            original_version: version,
        })
    }

    /// Save to a file path.
    pub fn save(&self, path: &Path) -> Result<(), SidecarError> {
        let json = self.to_json()?;
        // Write atomically: write to temp file, then rename
        let temp_path = path.with_extension("pictrix.tmp");
        fs::write(&temp_path, &json).map_err(SidecarError::Io)?;
        fs::rename(&temp_path, path).map_err(SidecarError::Io)?;
        Ok(())
    }

    /// Load from a file path.
    pub fn load(path: &Path) -> Result<LoadedSidecar, SidecarError> {
        let json = fs::read_to_string(path).map_err(SidecarError::Io)?;
        Self::from_json(&json)
    }

    /// Get the sidecar path for a given photo path.
    pub fn sidecar_path_for(photo_path: &Path) -> PathBuf {
        let stem = photo_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("photo");
        photo_path.with_file_name(format!("{}{}", stem, SIDECAR_SUFFIX))
    }
}

impl Default for Sidecar {
    fn default() -> Self {
        Self::new()
    }
}

/// Probe struct to extract just the schema version.
#[derive(Deserialize)]
struct VersionProbe {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
}

fn default_schema_version() -> u32 {
    0
}

/// Result of loading a sidecar, including migration status.
#[derive(Clone, Debug)]
pub struct LoadedSidecar {
    pub sidecar: Sidecar,
    /// Whether migrations were applied during load.
    pub migrated: bool,
    /// The original schema version before migration.
    pub original_version: u32,
}

/// Crop rectangle in normalized coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl CropRect {
    pub fn full_frame() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }

    pub fn sanitize(&mut self) {
        self.x = self.x.clamp(0.0, 1.0);
        self.y = self.y.clamp(0.0, 1.0);
        self.width = self.width.clamp(0.01, 1.0 - self.x);
        self.height = self.height.clamp(0.01, 1.0 - self.y);
    }
}

/// Metadata about a stacking operation that produced this photo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StackInfo {
    /// The kind of stacking operation.
    pub kind: StackKind,
    /// IDs of the source frames.
    pub source_frame_ids: Vec<String>,
    /// When the stack was created (Unix timestamp ms).
    pub created_at_ms: u64,
    /// Operation-specific metadata as JSON.
    pub metadata: serde_json::Value,
}

/// Color label for library organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorLabel {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl ColorLabel {
    pub fn label(&self) -> &'static str {
        match self {
            ColorLabel::Red => "Red",
            ColorLabel::Orange => "Orange",
            ColorLabel::Yellow => "Yellow",
            ColorLabel::Green => "Green",
            ColorLabel::Blue => "Blue",
            ColorLabel::Purple => "Purple",
            ColorLabel::Gray => "Gray",
        }
    }
}

/// Apply a migration step to upgrade a sidecar by one version.
fn migrate(mut sidecar: Sidecar) -> Result<Sidecar, SidecarError> {
    let from = sidecar.schema_version;
    match from {
        0 => {
            // v0 -> v1: initial schema, just set version
            sidecar.schema_version = 1;
        }
        _ => {
            return Err(SidecarError::MigrationFailed {
                from,
                to: from + 1,
            });
        }
    }
    Ok(sidecar)
}

/// Errors that can occur during sidecar operations.
#[derive(Debug, thiserror::Error)]
pub enum SidecarError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialize(#[from] serde_json::Error),

    #[error("Unsupported sidecar version {found}, maximum supported is {supported}")]
    UnsupportedVersion { found: u32, supported: u32 },

    #[error("Migration failed from v{from} to v{to}")]
    MigrationFailed { from: u32, to: u32 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sidecar_new() {
        let sidecar = Sidecar::new();
        assert_eq!(sidecar.schema_version, SIDECAR_SCHEMA_VERSION);
        assert!(!sidecar.has_edits());
    }

    #[test]
    fn test_sidecar_has_edits() {
        let mut sidecar = Sidecar::new();
        assert!(!sidecar.has_edits());

        sidecar.exposure.exposure = 1.5;
        assert!(sidecar.has_edits());
    }

    #[test]
    fn test_sidecar_json_roundtrip() {
        let mut sidecar = Sidecar::new();
        sidecar.exposure.exposure = 0.5;
        sidecar.exposure.contrast = 25.0;
        sidecar.rating = 4;
        sidecar.favorite = true;

        let json = sidecar.to_json().unwrap();
        let loaded = Sidecar::from_json(&json).unwrap();

        assert!(!loaded.migrated);
        assert_eq!(loaded.sidecar.exposure.exposure, 0.5);
        assert_eq!(loaded.sidecar.exposure.contrast, 25.0);
        assert_eq!(loaded.sidecar.rating, 4);
        assert!(loaded.sidecar.favorite);
    }

    #[test]
    fn test_sidecar_unsupported_version() {
        let json = r#"{"schema_version": 999}"#;
        let result = Sidecar::from_json(json);
        assert!(matches!(
            result,
            Err(SidecarError::UnsupportedVersion { found: 999, .. })
        ));
    }

    #[test]
    fn test_sidecar_path() {
        let photo = Path::new("/photos/IMG_1234.CR3");
        let sidecar = Sidecar::sidecar_path_for(photo);
        assert_eq!(sidecar, Path::new("/photos/IMG_1234.pictrix"));
    }

    #[test]
    fn test_crop_rect_sanitize() {
        let mut crop = CropRect {
            x: 0.5,
            y: 0.5,
            width: 2.0,
            height: 2.0,
        };
        crop.sanitize();
        assert!(crop.width <= 0.5);
        assert!(crop.height <= 0.5);
    }

    #[test]
    fn test_stack_info() {
        let mut sidecar = Sidecar::new();
        sidecar.stack_info = Some(StackInfo {
            kind: StackKind::Hdr,
            source_frame_ids: vec!["frame1".to_string(), "frame2".to_string()],
            created_at_ms: 1700000000000,
            metadata: serde_json::json!({"ev_range": 4.0}),
        });

        let json = sidecar.to_json().unwrap();
        let loaded = Sidecar::from_json(&json).unwrap();
        let info = loaded.sidecar.stack_info.unwrap();
        assert_eq!(info.kind, StackKind::Hdr);
        assert_eq!(info.source_frame_ids.len(), 2);
    }

    #[test]
    fn test_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.pictrix");

        let mut sidecar = Sidecar::new();
        sidecar.exposure.exposure = 1.0;
        sidecar.save(&path).unwrap();

        let loaded = Sidecar::load(&path).unwrap();
        assert_eq!(loaded.sidecar.exposure.exposure, 1.0);
    }

    #[test]
    fn test_color_label() {
        assert_eq!(ColorLabel::Red.label(), "Red");
        assert_eq!(ColorLabel::Blue.label(), "Blue");
    }
}
