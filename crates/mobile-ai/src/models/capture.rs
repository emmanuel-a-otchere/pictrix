//! AI-assisted capture — scene detection and bracket suggestion.
//!
//! Analyzes camera preview frames to:
//! - Classify the scene (landscape, portrait, night, macro, action)
//! - Suggest optimal capture settings
//! - Predict stability for handheld capture

use serde::{Deserialize, Serialize};

/// Detected scene type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneType {
    Landscape,
    Portrait,
    Night,
    Macro,
    Action,
    Food,
    Architecture,
    Unknown,
}

impl SceneType {
    pub fn label(&self) -> &'static str {
        match self {
            SceneType::Landscape => "Landscape",
            SceneType::Portrait => "Portrait",
            SceneType::Night => "Night",
            SceneType::Macro => "Macro",
            SceneType::Action => "Action",
            SceneType::Food => "Food",
            SceneType::Architecture => "Architecture",
            SceneType::Unknown => "Unknown",
        }
    }

    /// Suggested capture mode for this scene.
    pub fn suggested_capture_mode(&self) -> &'static str {
        match self {
            SceneType::Landscape => "hdr",
            SceneType::Portrait => "photo",
            SceneType::Night => "night",
            SceneType::Macro => "focus",
            SceneType::Action => "burst",
            SceneType::Food => "photo",
            SceneType::Architecture => "panorama",
            SceneType::Unknown => "photo",
        }
    }
}

/// Scene detection result.
#[derive(Clone, Debug)]
pub struct SceneDetectionResult {
    /// Detected scene type.
    pub scene: SceneType,
    /// Confidence score (0.0-1.0).
    pub confidence: f32,
    /// Suggested capture mode.
    pub suggested_mode: String,
    /// Suggested HDR bracket count (if HDR is suggested).
    pub suggested_bracket_count: Option<u32>,
    /// Suggested EV step (if HDR is suggested).
    pub suggested_ev_step: Option<f32>,
    /// Inference time in milliseconds.
    pub inference_time_ms: u64,
}

/// AI scene detection engine.
pub struct SceneDetectEngine {
    model_id: String,
}

impl SceneDetectEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Detect the scene type from a preview frame.
    ///
    /// The stub implementation always returns Unknown.
    /// A real implementation would run classification on the preview frame.
    pub fn detect(&self, _preview: &[u8], _width: u32, _height: u32) -> SceneDetectionResult {
        log::info!("[AI] Scene detection model={}", self.model_id);

        // Stub: return Unknown scene
        SceneDetectionResult {
            scene: SceneType::Unknown,
            confidence: 0.0,
            suggested_mode: "photo".to_string(),
            suggested_bracket_count: None,
            suggested_ev_step: None,
            inference_time_ms: 0,
        }
    }
}

/// Stability prediction for handheld capture.
#[derive(Clone, Debug)]
pub struct StabilityPrediction {
    /// Stability score (0.0 = very shaky, 1.0 = perfectly stable).
    pub score: f32,
    /// Recommended maximum shutter speed in seconds.
    pub max_shutter_seconds: f32,
    /// Whether a tripod is recommended.
    pub tripod_recommended: bool,
}

/// AI stability prediction engine.
pub struct StabilityEngine;

impl StabilityEngine {
    pub fn new() -> Self {
        Self
    }

    /// Predict capture stability from gyroscope data.
    ///
    /// The stub implementation returns moderate stability.
    pub fn predict(&self, _gyro_samples: &[(f32, f32, f32)]) -> StabilityPrediction {
        StabilityPrediction {
            score: 0.7,
            max_shutter_seconds: 1.0 / 60.0,
            tripod_recommended: false,
        }
    }
}

impl Default for StabilityEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scene_type_labels() {
        assert_eq!(SceneType::Landscape.label(), "Landscape");
        assert_eq!(SceneType::Night.label(), "Night");
    }

    #[test]
    fn test_scene_suggested_modes() {
        assert_eq!(SceneType::Landscape.suggested_capture_mode(), "hdr");
        assert_eq!(SceneType::Night.suggested_capture_mode(), "night");
        assert_eq!(SceneType::Macro.suggested_capture_mode(), "focus");
        assert_eq!(SceneType::Action.suggested_capture_mode(), "burst");
    }

    #[test]
    fn test_scene_detect_stub() {
        let engine = SceneDetectEngine::new("scene-classifier".to_string());
        let result = engine.detect(&[], 100, 100);
        assert_eq!(result.scene, SceneType::Unknown);
        assert_eq!(result.confidence, 0.0);
    }

    #[test]
    fn test_stability_prediction_stub() {
        let engine = StabilityEngine::new();
        let prediction = engine.predict(&[]);
        assert!(prediction.score > 0.0);
        assert!(prediction.max_shutter_seconds > 0.0);
    }
}
