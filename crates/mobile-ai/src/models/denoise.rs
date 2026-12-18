//! AI denoise — Greycard denoising models.
//!
//! Provides AI-powered noise reduction with two quality tiers:
//! - Fast: 9.2 MB model, quick inference
//! - Best: 37.8 MB model, higher quality

use serde::{Deserialize, Serialize};

/// Denoise strength level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DenoiseStrength {
    Light,
    Moderate,
    Strong,
}

impl DenoiseStrength {
    /// Convert to a 0.0-1.0 strength value.
    pub fn value(&self) -> f32 {
        match self {
            DenoiseStrength::Light => 0.33,
            DenoiseStrength::Moderate => 0.66,
            DenoiseStrength::Strong => 1.0,
        }
    }
}

/// Result of a denoise operation.
#[derive(Clone, Debug)]
pub struct DenoiseResult {
    /// Denoised image data.
    pub data: Vec<u8>,
    /// Output width.
    pub width: u32,
    /// Output height.
    pub height: u32,
    /// Inference time in milliseconds.
    pub inference_time_ms: u64,
    /// Model used.
    pub model_id: String,
}

/// AI denoise engine.
///
/// In a real implementation, this would load the ONNX model and run
/// inference. The stub version returns the input unchanged.
pub struct DenoiseEngine {
    model_id: String,
}

impl DenoiseEngine {
    /// Create a new denoise engine with the specified model.
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Run denoise inference on the input image.
    ///
    /// The stub implementation returns the input as-is.
    /// A real implementation would:
    /// 1. Acquire the model slot
    /// 2. Load the ONNX model (cached after first load)
    /// 3. Preprocess the image (normalize, tile if needed)
    /// 4. Run inference
    /// 5. Postprocess and return the result
    pub fn denoise(
        &self,
        input: &[u8],
        width: u32,
        height: u32,
        strength: DenoiseStrength,
    ) -> DenoiseResult {
        log::info!(
            "[AI] Denoise: {}x{} strength={:?} model={}",
            width,
            height,
            strength,
            self.model_id
        );

        // Stub: return input unchanged
        DenoiseResult {
            data: input.to_vec(),
            width,
            height,
            inference_time_ms: 0,
            model_id: self.model_id.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_denoise_strength_values() {
        assert_eq!(DenoiseStrength::Light.value(), 0.33);
        assert_eq!(DenoiseStrength::Moderate.value(), 0.66);
        assert_eq!(DenoiseStrength::Strong.value(), 1.0);
    }

    #[test]
    fn test_denoise_engine_stub() {
        let engine = DenoiseEngine::new("greycard-fast".to_string());
        let input = vec![0u8; 100];
        let result = engine.denoise(&input, 10, 10, DenoiseStrength::Moderate);
        assert_eq!(result.width, 10);
        assert_eq!(result.height, 10);
        assert_eq!(result.model_id, "greycard-fast");
    }
}
