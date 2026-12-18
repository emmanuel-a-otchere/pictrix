//! AI subject masking and object selection.
//!
//! Provides AI-powered subject/background segmentation:
//! - BiRefNet: automatic subject masking
//! - SAM 2.1: click-to-select objects

use serde::{Deserialize, Serialize};

/// A mask produced by subject segmentation.
#[derive(Clone, Debug)]
pub struct SubjectMask {
    /// Mask data (grayscale, 0 = background, 255 = subject).
    pub data: Vec<u8>,
    /// Mask width.
    pub width: u32,
    /// Mask height.
    pub height: u32,
    /// Confidence score (0.0-1.0).
    pub confidence: f32,
}

/// AI subject masking engine (BiRefNet).
pub struct SubjectMaskEngine {
    model_id: String,
}

impl SubjectMaskEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Generate a subject mask for an image.
    ///
    /// The stub implementation returns an empty mask.
    pub fn segment(&self, _input: &[u8], width: u32, height: u32) -> SubjectMask {
        log::info!(
            "[AI] Subject masking: {}x{} model={}",
            width,
            height,
            self.model_id
        );

        let mask_size = (width * height) as usize;
        SubjectMask {
            data: vec![0u8; mask_size],
            width,
            height,
            confidence: 0.0,
        }
    }
}

/// A point clicked by the user for object selection.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClickPoint {
    /// Normalized x coordinate (0.0-1.0).
    pub x: f32,
    /// Normalized y coordinate (0.0-1.0).
    pub y: f32,
    /// Whether this is a positive (include) or negative (exclude) point.
    pub positive: bool,
}

/// AI object selection engine (SAM 2.1).
pub struct ObjectSelectEngine {
    model_id: String,
}

impl ObjectSelectEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Select an object from click points.
    ///
    /// The stub implementation returns an empty mask.
    pub fn select(
        &self,
        _input: &[u8],
        width: u32,
        height: u32,
        _points: &[ClickPoint],
    ) -> SubjectMask {
        log::info!(
            "[AI] Object selection: {}x{} model={}",
            width,
            height,
            self.model_id
        );

        let mask_size = (width * height) as usize;
        SubjectMask {
            data: vec![0u8; mask_size],
            width,
            height,
            confidence: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subject_mask_stub() {
        let engine = SubjectMaskEngine::new("birefnet".to_string());
        let mask = engine.segment(&[], 100, 100);
        assert_eq!(mask.width, 100);
        assert_eq!(mask.height, 100);
        assert_eq!(mask.data.len(), 10000);
    }

    #[test]
    fn test_object_select_stub() {
        let engine = ObjectSelectEngine::new("sam2".to_string());
        let points = vec![ClickPoint {
            x: 0.5,
            y: 0.5,
            positive: true,
        }];
        let mask = engine.select(&[], 100, 100, &points);
        assert_eq!(mask.width, 100);
    }

    #[test]
    fn test_click_point() {
        let point = ClickPoint {
            x: 0.3,
            y: 0.7,
            positive: false,
        };
        assert!(!point.positive);
    }
}
