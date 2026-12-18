//! AI-assisted stacking — ghost detection and alignment refinement.
//!
//! Provides AI-powered assistance for stacking operations:
//! - Ghost detection: identify moving objects in bracket sequences
//! - Alignment refinement: fine-tune frame alignment using AI

use serde::{Deserialize, Serialize};

/// A detected ghost region in a bracket sequence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GhostRegion {
    /// Bounding box (normalized 0.0-1.0).
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Confidence score (0.0-1.0).
    pub confidence: f32,
    /// Frame indices where the ghost appears.
    pub frame_indices: Vec<u32>,
}

/// Result of ghost detection.
#[derive(Clone, Debug)]
pub struct GhostDetectionResult {
    /// Detected ghost regions.
    pub regions: Vec<GhostRegion>,
    /// Generated deghost mask (grayscale, same dimensions as input).
    pub mask: Vec<u8>,
    /// Mask width.
    pub mask_width: u32,
    /// Mask height.
    pub mask_height: u32,
    /// Inference time in milliseconds.
    pub inference_time_ms: u64,
}

/// AI ghost detection engine.
pub struct GhostDetectEngine {
    model_id: String,
}

impl GhostDetectEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Detect ghosts in a bracket sequence.
    ///
    /// The stub implementation returns no ghosts.
    /// A real implementation would run segmentation on each frame
    /// and identify regions that differ across the bracket.
    pub fn detect(
        &self,
        frames: &[&[u8]],
        width: u32,
        height: u32,
    ) -> GhostDetectionResult {
        log::info!(
            "[AI] Ghost detection: {} frames {}x{} model={}",
            frames.len(),
            width,
            height,
            self.model_id
        );

        // Stub: return empty mask (no ghosts detected)
        let mask_size = (width * height) as usize;
        GhostDetectionResult {
            regions: Vec::new(),
            mask: vec![0u8; mask_size],
            mask_width: width,
            mask_height: height,
            inference_time_ms: 0,
        }
    }
}

/// AI alignment refinement engine.
pub struct AlignmentRefineEngine {
    model_id: String,
}

impl AlignmentRefineEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Refine alignment offsets between frames using AI.
    ///
    /// Returns refined (dx, dy) offsets for each frame.
    /// The stub implementation returns zero offsets.
    pub fn refine(
        &self,
        frame_count: usize,
        _width: u32,
        _height: u32,
    ) -> Vec<(f32, f32)> {
        log::info!(
            "[AI] Alignment refinement: {} frames model={}",
            frame_count,
            self.model_id
        );

        // Stub: return zero offsets
        vec![(0.0, 0.0); frame_count]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ghost_detect_stub() {
        let engine = GhostDetectEngine::new("ghost-detect".to_string());
        let frame_data = vec![0u8; 100];
        let frames: Vec<&[u8]> = vec![&frame_data, &frame_data, &frame_data];
        let result = engine.detect(&frames, 10, 10);
        assert!(result.regions.is_empty());
        assert_eq!(result.mask.len(), 100);
    }

    #[test]
    fn test_alignment_refine_stub() {
        let engine = AlignmentRefineEngine::new("align-refine".to_string());
        let offsets = engine.refine(3, 100, 100);
        assert_eq!(offsets.len(), 3);
        assert_eq!(offsets[0], (0.0, 0.0));
    }

    #[test]
    fn test_ghost_region_creation() {
        let region = GhostRegion {
            x: 0.1,
            y: 0.2,
            width: 0.3,
            height: 0.4,
            confidence: 0.95,
            frame_indices: vec![0, 2],
        };
        assert_eq!(region.confidence, 0.95);
        assert_eq!(region.frame_indices.len(), 2);
    }
}
