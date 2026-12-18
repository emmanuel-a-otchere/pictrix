//! AI object removal — LaMa inpainting.
//!
//! Removes unwanted objects from images using AI inpainting.
//! The user provides a mask of the object to remove, and LaMa
//! fills the region with plausible content.

/// Result of an object removal operation.
#[derive(Clone, Debug)]
pub struct RemoveResult {
    /// Inpainted image data.
    pub data: Vec<u8>,
    /// Output width.
    pub width: u32,
    /// Output height.
    pub height: u32,
    /// Inference time in milliseconds.
    pub inference_time_ms: u64,
}

/// AI object removal engine (LaMa inpainting).
pub struct RemoveEngine {
    model_id: String,
}

impl RemoveEngine {
    pub fn new(model_id: String) -> Self {
        Self { model_id }
    }

    /// Remove objects specified by the mask from the image.
    ///
    /// The stub implementation returns the input unchanged.
    /// A real implementation would:
    /// 1. Load the LaMa ONNX model
    /// 2. Concatenate image and mask as input
    /// 3. Run inpainting inference
    /// 4. Return the filled image
    pub fn remove(
        &self,
        input: &[u8],
        mask: &[u8],
        width: u32,
        height: u32,
    ) -> RemoveResult {
        log::info!(
            "[AI] Object removal: {}x{} model={}",
            width,
            height,
            self.model_id
        );
        let _ = mask;

        // Stub: return input unchanged
        RemoveResult {
            data: input.to_vec(),
            width,
            height,
            inference_time_ms: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remove_engine_stub() {
        let engine = RemoveEngine::new("lama".to_string());
        let input = vec![128u8; 400];
        let mask = vec![255u8; 400];
        let result = engine.remove(&input, &mask, 20, 20);
        assert_eq!(result.width, 20);
        assert_eq!(result.height, 20);
        assert_eq!(result.data, input);
    }
}
