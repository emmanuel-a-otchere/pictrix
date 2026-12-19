//! Unified stacking framework for computational photography.
//!
//! **NEW module** — not present in CalibRaw desktop. Provides a common
//! trait-based interface for all stacking operations (HDR, focus stack,
//! panorama, burst, night mode) so the UI and service layers can treat
//! them uniformly.
//!
//! ## Module organization
//!
//! - `mod.rs` (this file) — traits, types, registry
//! - `hdr.rs` — multi-exposure stacking (ported from CalibRaw `hdr.rs`)
//! - `focus.rs` — multi-focal stacking (ported from CalibRaw `focus_stack.rs`)
//! - `panorama.rs` — panorama stitching (ported from CalibRaw `panorama/`)
//! - `burst.rs` — super-resolution burst stacking (NEW)
//! - `night.rs` — night mode temporal stacking (NEW)

mod burst;
mod focus;
mod hdr;
mod night;
mod panorama;

pub use burst::BurstStack;
pub use focus::FocusStack;
pub use hdr::HdrStack;
pub use night::NightStack;
pub use panorama::PanoramaStack;

use crate::raster::{MasterSamples, RasterSourceKind};
use serde::{Deserialize, Serialize};

/// Classification of stacking operation types.
///
/// Used by the UI for badge colors, icon selection, and filter tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StackKind {
    /// Multi-exposure HDR merge.
    Hdr,
    /// Multi-focal focus stacking.
    Focus,
    /// Panorama stitching.
    Panorama,
    /// Burst super-resolution.
    Burst,
    /// Night mode temporal stacking.
    Night,
}

impl StackKind {
    /// All stack kinds in display order.
    pub const ALL: [StackKind; 5] = [
        StackKind::Hdr,
        StackKind::Focus,
        StackKind::Panorama,
        StackKind::Burst,
        StackKind::Night,
    ];

    /// Display label for UI.
    pub fn label(&self) -> &'static str {
        match self {
            StackKind::Hdr => "HDR",
            StackKind::Focus => "Focus Stack",
            StackKind::Panorama => "Panorama",
            StackKind::Burst => "Super Res",
            StackKind::Night => "Night Mode",
        }
    }

    /// Short badge label for thumbnails.
    pub fn badge_label(&self) -> &'static str {
        match self {
            StackKind::Hdr => "HDR",
            StackKind::Focus => "FOCUS",
            StackKind::Panorama => "PANO",
            StackKind::Burst => "BURST",
            StackKind::Night => "NIGHT",
        }
    }

    /// Minimum number of frames required.
    pub fn min_frames(&self) -> usize {
        match self {
            StackKind::Hdr => 2,
            StackKind::Focus => 2,
            StackKind::Panorama => 2,
            StackKind::Burst => 4,
            StackKind::Night => 2,
        }
    }

    /// Maximum number of frames supported.
    pub fn max_frames(&self) -> usize {
        match self {
            StackKind::Hdr => 9,
            StackKind::Focus => 30,
            StackKind::Panorama => 50,
            StackKind::Burst => 16,
            StackKind::Night => 12,
        }
    }

    /// Whether this stack type requires alignment.
    pub fn requires_alignment(&self) -> bool {
        match self {
            StackKind::Hdr => true,
            StackKind::Focus => true,
            StackKind::Panorama => true,
            StackKind::Burst => true,
            StackKind::Night => true,
        }
    }

    /// Whether this stack type benefits from deghosting.
    pub fn supports_deghosting(&self) -> bool {
        matches!(self, StackKind::Hdr | StackKind::Burst | StackKind::Night)
    }
}

/// A single input frame for a stacking operation.
#[derive(Clone, Debug)]
pub struct StackFrame {
    /// Unique identifier for this frame.
    pub id: String,
    /// Image data as linear-sRGB f32 RGB, row-major, 3 channels interleaved.
    pub data: Vec<f32>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Exposure metadata (for HDR).
    pub exposure: Option<FrameExposure>,
    /// Focus distance in meters (for focus stacking).
    pub focus_distance: Option<f32>,
    /// Capture timestamp (for burst/night ordering).
    pub timestamp_ms: u64,
    pub source_kind: RasterSourceKind,
}

/// Exposure metadata for a frame.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FrameExposure {
    /// Shutter speed in seconds.
    pub shutter_seconds: f32,
    /// ISO sensitivity.
    pub iso: f32,
    /// Aperture f-number.
    pub aperture: f32,
    /// Exposure compensation in EV.
    pub ev_compensation: f32,
}

impl FrameExposure {
    /// Compute the exposure scale relative to a reference.
    /// Higher values = more light collected.
    pub fn exposure_scale(&self) -> f32 {
        let light = self.shutter_seconds / (self.aperture * self.aperture);
        light * self.iso
    }
}

/// Input to a stacking operation.
#[derive(Clone, Debug)]
pub struct StackInput {
    /// The frames to stack.
    pub frames: Vec<StackFrame>,
    /// Operation-specific options (JSON-serialized).
    pub options: StackOptions,
}

impl StackInput {
    pub fn source_kind(&self) -> Result<RasterSourceKind, StackError> {
        let first = self.frames.first().ok_or_else(|| {
            StackError::ProcessingFailed("Stack has no source frames".to_string())
        })?;
        for frame in &self.frames[1..] {
            if frame.source_kind != first.source_kind {
                return Err(StackError::MixedSourceKinds {
                    expected: first.source_kind,
                    actual: frame.source_kind,
                });
            }
        }
        Ok(first.source_kind)
    }
}

/// Operation-specific options for stacking.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StackOptions {
    /// Enable frame alignment before stacking.
    pub align: bool,
    /// Enable deghosting (motion rejection).
    pub deghost: bool,
    /// Enable noise reduction on the result.
    pub denoise: bool,
    /// Quality tier (0 = fast, 1 = balanced, 2 = high quality).
    pub quality: u8,
    /// HDR-specific: target EV for the merged output.
    pub hdr_target_ev: Option<f32>,
    /// Focus-specific: saliency threshold (0.0 - 1.0).
    pub focus_saliency_threshold: Option<f32>,
    /// Panorama-specific: projection type.
    pub pano_projection: Option<PanoramaProjection>,
    /// Burst-specific: super-resolution scale factor.
    pub burst_scale: Option<f32>,
    /// Night-specific: star trail suppression.
    pub night_star_suppression: bool,
}

/// Panorama projection types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanoramaProjection {
    Rectilinear,
    #[default]
    Cylindrical,
    Spherical,
    Perspective,
}

/// Output from a stacking operation.
#[derive(Clone, Debug)]
pub struct StackOutput {
    /// The merged image data as linear-sRGB f32 RGB.
    pub data: Vec<f32>,
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Kind of stack that produced this output.
    pub kind: StackKind,
    /// Number of source frames used.
    pub frame_count: usize,
    /// Processing time in milliseconds.
    pub elapsed_ms: u64,
    /// Operation-specific metadata.
    pub metadata: StackMetadata,
    pub source_kind: RasterSourceKind,
}

impl StackOutput {
    pub fn master_samples(&self) -> MasterSamples {
        match self.kind {
            StackKind::Panorama => match self.source_kind {
                RasterSourceKind::Raw | RasterSourceKind::SceneRaster => MasterSamples::Float32,
                RasterSourceKind::Rendered => MasterSamples::Integer16,
            },
            _ => MasterSamples::Float32,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FocusDepthMap {
    pub width: u32,
    pub height: u32,
    pub values: Vec<f32>,
    pub confidence: Vec<f32>,
}

/// Operation-specific metadata from a stacking result.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StackMetadata {
    /// HDR: dynamic range expansion in EV stops.
    pub hdr_ev_range: Option<f32>,
    /// Focus: number of focus zones detected.
    pub focus_zones: Option<u32>,
    #[serde(default)]
    pub focus_depth: Option<FocusDepthMap>,
    /// Panorama: seam quality score (0.0 - 1.0).
    pub pano_seam_quality: Option<f32>,
    /// Burst: effective resolution multiplier.
    pub burst_scale_factor: Option<f32>,
    /// Night: noise reduction factor.
    pub night_noise_reduction: Option<f32>,
    /// Ghost areas detected and suppressed.
    pub ghost_areas: Vec<GhostArea>,
}

/// A detected ghost/motion area in the stacked result.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GhostArea {
    /// Bounding box: (x, y, width, height) in normalized coordinates.
    pub bounds: (f32, f32, f32, f32),
    /// Severity (0.0 - 1.0).
    pub severity: f32,
}

/// Progress update from a running stacking operation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StackProgress {
    /// Current phase of the operation.
    pub phase: StackPhase,
    /// Progress within the current phase (0.0 - 1.0).
    pub phase_progress: f32,
    /// Overall progress (0.0 - 1.0).
    pub overall_progress: f32,
    /// Human-readable status message.
    pub message: String,
    /// Current frame being processed (1-indexed).
    pub current_frame: usize,
    /// Total frames to process.
    pub total_frames: usize,
}

/// Phases of a stacking operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackPhase {
    /// Validating inputs and preparing frames.
    Preparing,
    /// Aligning frames to the reference.
    Aligning,
    /// Merging/combining frame data.
    Merging,
    /// Post-processing (deghosting, denoising, refinement).
    Refining,
    /// Operation complete.
    Complete,
    /// Operation failed.
    Failed,
}

impl StackPhase {
    /// Display label for UI.
    pub fn label(&self) -> &'static str {
        match self {
            StackPhase::Preparing => "Preparing",
            StackPhase::Aligning => "Aligning frames",
            StackPhase::Merging => "Merging",
            StackPhase::Refining => "Refining",
            StackPhase::Complete => "Complete",
            StackPhase::Failed => "Failed",
        }
    }

    /// Whether this is an active (in-progress) phase.
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            StackPhase::Preparing
                | StackPhase::Aligning
                | StackPhase::Merging
                | StackPhase::Refining
        )
    }
}

/// Trait implemented by all stacking operations.
///
/// Provides a unified interface for the service layer to invoke any
/// stacking type without knowing the concrete implementation.
pub trait StackOperation: Send + Sync {
    /// The kind of stacking this operation performs.
    fn kind(&self) -> StackKind;

    /// Validate that the input is suitable for this operation.
    fn validate(&self, input: &StackInput) -> Result<(), StackError>;

    /// Execute the stacking operation.
    ///
    /// The progress callback is invoked periodically with status updates.
    /// Returns the merged output or a typed error.
    fn execute(
        &self,
        input: &StackInput,
        progress: &mut dyn FnMut(StackProgress),
    ) -> Result<StackOutput, StackError>;

    /// Estimate the memory required for this operation (in bytes).
    fn estimate_memory(&self, input: &StackInput) -> usize {
        let frame_bytes: usize = input
            .frames
            .iter()
            .map(|f| f.data.len() * std::mem::size_of::<f32>())
            .sum();
        // Rough estimate: input frames + working buffers + output
        frame_bytes * 3
    }

    /// Get default options for this stack kind.
    fn default_options(&self) -> StackOptions {
        StackOptions {
            align: self.kind().requires_alignment(),
            deghost: self.kind().supports_deghosting(),
            denoise: false,
            quality: 1,
            ..StackOptions::default()
        }
    }
}

/// Errors that can occur during stacking operations.
#[derive(Debug, thiserror::Error)]
pub enum StackError {
    #[error("Insufficient frames: need at least {min}, got {actual}")]
    InsufficientFrames { min: usize, actual: usize },

    #[error("Too many frames: maximum {max}, got {actual}")]
    TooManyFrames { max: usize, actual: usize },

    #[error("Frame dimension mismatch: expected {expected}, got {actual}")]
    DimensionMismatch { expected: String, actual: String },

    #[error("Missing required metadata: {0}")]
    MissingMetadata(String),

    #[error("Mixed merge source kinds: expected {expected:?}, got {actual:?}")]
    MixedSourceKinds {
        expected: RasterSourceKind,
        actual: RasterSourceKind,
    },

    #[error("Alignment failed: {0}")]
    AlignmentFailed(String),

    #[error("Memory budget exceeded: need {needed} bytes, have {available}")]
    MemoryExceeded { needed: usize, available: usize },

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Processing failed: {0}")]
    ProcessingFailed(String),
}

/// Registry of available stacking operations.
///
/// The service layer uses this to look up the correct operation
/// for a given stack kind.
pub struct StackRegistry {
    operations: Vec<Box<dyn StackOperation>>,
}

impl StackRegistry {
    /// Create a registry with all built-in stacking operations.
    pub fn new() -> Self {
        Self {
            operations: vec![
                Box::new(HdrStack::new()),
                Box::new(FocusStack::new()),
                Box::new(PanoramaStack::new()),
                Box::new(BurstStack::new()),
                Box::new(NightStack::new()),
            ],
        }
    }

    /// Get the operation for a specific stack kind.
    pub fn get(&self, kind: StackKind) -> Option<&dyn StackOperation> {
        self.operations
            .iter()
            .find(|op| op.kind() == kind)
            .map(|op| op.as_ref())
    }

    /// List all registered stack kinds.
    pub fn available_kinds(&self) -> Vec<StackKind> {
        self.operations.iter().map(|op| op.kind()).collect()
    }
}

impl Default for StackRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stack_kind_properties() {
        assert_eq!(StackKind::Hdr.label(), "HDR");
        assert_eq!(StackKind::Focus.badge_label(), "FOCUS");
        assert_eq!(StackKind::Panorama.min_frames(), 2);
        assert_eq!(StackKind::Burst.min_frames(), 4);
        assert!(StackKind::Hdr.supports_deghosting());
        assert!(!StackKind::Focus.supports_deghosting());
    }

    #[test]
    fn test_stack_kind_all() {
        assert_eq!(StackKind::ALL.len(), 5);
        assert!(StackKind::ALL.contains(&StackKind::Hdr));
        assert!(StackKind::ALL.contains(&StackKind::Night));
    }

    #[test]
    fn test_frame_exposure_scale() {
        let exposure = FrameExposure {
            shutter_seconds: 1.0 / 100.0,
            iso: 100.0,
            aperture: 2.8,
            ev_compensation: 0.0,
        };
        let scale = exposure.exposure_scale();
        assert!(scale > 0.0);

        // Double the shutter time = double the light
        let exposure2 = FrameExposure {
            shutter_seconds: 2.0 / 100.0,
            ..exposure
        };
        assert!((exposure2.exposure_scale() / scale - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_stack_phase() {
        assert!(StackPhase::Aligning.is_active());
        assert!(StackPhase::Merging.is_active());
        assert!(!StackPhase::Complete.is_active());
        assert!(!StackPhase::Failed.is_active());
        assert_eq!(StackPhase::Aligning.label(), "Aligning frames");
    }

    #[test]
    fn test_stack_registry() {
        let registry = StackRegistry::new();
        assert_eq!(registry.available_kinds().len(), 5);
        assert!(registry.get(StackKind::Hdr).is_some());
        assert!(registry.get(StackKind::Focus).is_some());
        assert!(registry.get(StackKind::Panorama).is_some());
        assert!(registry.get(StackKind::Burst).is_some());
        assert!(registry.get(StackKind::Night).is_some());
    }

    #[test]
    fn test_stack_options_default() {
        let options = StackOptions::default();
        assert!(!options.align);
        assert!(!options.deghost);
        assert_eq!(options.quality, 0);
    }

    #[test]
    fn test_stack_error_display() {
        let err = StackError::InsufficientFrames { min: 2, actual: 1 };
        assert!(err.to_string().contains("Insufficient frames"));

        let err = StackError::DimensionMismatch {
            expected: "100x100".to_string(),
            actual: "200x200".to_string(),
        };
        assert!(err.to_string().contains("dimension mismatch"));
    }

    fn output(kind: StackKind, source_kind: RasterSourceKind) -> StackOutput {
        StackOutput {
            data: vec![0.0; 3],
            width: 1,
            height: 1,
            kind,
            source_kind,
            frame_count: 2,
            elapsed_ms: 0,
            metadata: StackMetadata::default(),
        }
    }

    #[test]
    fn master_samples_match_each_stack_format_contract() {
        for kind in [
            StackKind::Hdr,
            StackKind::Focus,
            StackKind::Burst,
            StackKind::Night,
        ] {
            for source_kind in [
                RasterSourceKind::Raw,
                RasterSourceKind::SceneRaster,
                RasterSourceKind::Rendered,
            ] {
                assert_eq!(
                    output(kind, source_kind).master_samples(),
                    MasterSamples::Float32
                );
            }
        }
        for source_kind in [RasterSourceKind::Raw, RasterSourceKind::SceneRaster] {
            assert_eq!(
                output(StackKind::Panorama, source_kind).master_samples(),
                MasterSamples::Float32
            );
        }
        assert_eq!(
            output(StackKind::Panorama, RasterSourceKind::Rendered).master_samples(),
            MasterSamples::Integer16
        );
    }

    #[test]
    fn stack_input_rejects_mixed_source_classifications() {
        let frame = |id: &str, source_kind| StackFrame {
            id: id.to_string(),
            data: vec![0.0; 3],
            width: 1,
            height: 1,
            exposure: None,
            focus_distance: None,
            timestamp_ms: 0,
            source_kind,
        };
        let input = StackInput {
            frames: vec![
                frame("raw", RasterSourceKind::Raw),
                frame("rendered", RasterSourceKind::Rendered),
            ],
            options: StackOptions::default(),
        };
        assert!(matches!(
            input.source_kind(),
            Err(StackError::MixedSourceKinds {
                expected: RasterSourceKind::Raw,
                actual: RasterSourceKind::Rendered
            })
        ));
    }
}
