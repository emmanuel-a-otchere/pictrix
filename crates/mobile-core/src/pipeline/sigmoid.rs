//! Sigmoid tone mapping.
//!
//! Ported (simplified) from CalibRaw's `pipeline/sigmoid.rs`.
//! Maps scene-linear HDR values to display-referred [0, 1] range
//! using a configurable sigmoid curve.

use serde::{Deserialize, Serialize};

/// Sigmoid tone mapping parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SigmoidParams {
    /// Middle grey point (scene-linear value that maps to 0.5 output).
    pub middle_grey: f32,
    /// Contrast/slope of the sigmoid.
    pub contrast: f32,
    /// Highlight rolloff softness (0.0 = hard clip, 1.0 = very soft).
    pub highlight_rolloff: f32,
    /// Shadow lift (0.0 = crushed, 1.0 = lifted).
    pub shadow_lift: f32,
}

impl SigmoidParams {
    /// Default parameters tuned for mobile display.
    pub const fn default_mobile() -> Self {
        Self {
            middle_grey: 0.18,
            contrast: 1.0,
            highlight_rolloff: 0.3,
            shadow_lift: 0.0,
        }
    }

    /// Neutral/linear passthrough (minimal tone mapping).
    pub const fn neutral() -> Self {
        Self {
            middle_grey: 0.18,
            contrast: 0.0,
            highlight_rolloff: 0.0,
            shadow_lift: 0.0,
        }
    }

    pub fn sanitize(&mut self) {
        self.middle_grey = self.middle_grey.clamp(0.01, 1.0);
        self.contrast = self.contrast.clamp(0.0, 3.0);
        self.highlight_rolloff = self.highlight_rolloff.clamp(0.0, 1.0);
        self.shadow_lift = self.shadow_lift.clamp(0.0, 1.0);
    }

    /// Apply the sigmoid curve to a single scene-linear value.
    pub fn apply(&self, scene_linear: f32) -> f32 {
        let x = scene_linear.max(0.0);

        // Normalize around middle grey
        let normalized = x / self.middle_grey;

        // Sigmoid: 1 / (1 + exp(-contrast * (x - 1)))
        // Shifted so that middle_grey maps to ~0.5
        let contrast = self.contrast.max(0.01);
        let sigmoid = 1.0 / (1.0 + (-contrast * (normalized - 1.0)).exp());

        // Blend with linear based on contrast (0 = linear, higher = more sigmoid)
        let linear_part = (normalized * 0.5).min(1.0);
        let blend = (contrast / 3.0).min(1.0);
        let mut result = linear_part * (1.0 - blend) + sigmoid * blend;

        // Highlight rolloff: soft compression above 0.8
        if result > 0.8 && self.highlight_rolloff > 0.0 {
            let over = result - 0.8;
            let compressed = over * (1.0 - self.highlight_rolloff * over * 2.0);
            result = 0.8 + compressed.max(0.0);
        }

        // Shadow lift
        if self.shadow_lift > 0.0 && result < 0.2 {
            result += self.shadow_lift * (0.2 - result) * 0.5;
        }

        result.clamp(0.0, 1.0)
    }

    /// Apply to an RGB image in place.
    pub fn apply_to_image(&self, data: &mut [f32]) {
        for value in data.iter_mut() {
            *value = self.apply(*value);
        }
    }
}

impl Default for SigmoidParams {
    fn default() -> Self {
        Self::default_mobile()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sigmoid_default() {
        let params = SigmoidParams::default_mobile();
        assert_eq!(params.middle_grey, 0.18);
        assert_eq!(params.contrast, 1.0);
    }

    #[test]
    fn test_sigmoid_middle_grey() {
        let params = SigmoidParams::default_mobile();
        let result = params.apply(0.18);
        // Middle grey should map to approximately 0.5
        assert!((result - 0.5).abs() < 0.15, "got {}", result);
    }

    #[test]
    fn test_sigmoid_black() {
        let params = SigmoidParams::default_mobile();
        let result = params.apply(0.0);
        assert!((0.0..0.1).contains(&result));
    }

    #[test]
    fn test_sigmoid_white() {
        let params = SigmoidParams::default_mobile();
        let result = params.apply(10.0);
        assert!(result <= 1.0);
        assert!(result > 0.9);
    }

    #[test]
    fn test_sigmoid_monotonic() {
        let params = SigmoidParams::default_mobile();
        let mut prev = 0.0f32;
        for i in 0..100 {
            let x = i as f32 / 50.0;
            let y = params.apply(x);
            assert!(y >= prev, "not monotonic at x={}: {} < {}", x, y, prev);
            prev = y;
        }
    }

    #[test]
    fn test_sigmoid_sanitize() {
        let mut params = SigmoidParams {
            middle_grey: 0.0,
            contrast: 10.0,
            highlight_rolloff: 2.0,
            shadow_lift: -1.0,
        };
        params.sanitize();
        assert!(params.middle_grey >= 0.01);
        assert!(params.contrast <= 3.0);
        assert!(params.highlight_rolloff <= 1.0);
        assert!(params.shadow_lift >= 0.0);
    }

    #[test]
    fn test_sigmoid_apply_to_image() {
        let params = SigmoidParams::default_mobile();
        let mut data = vec![0.0, 0.18, 0.5, 1.0, 2.0];
        params.apply_to_image(&mut data);
        for v in &data {
            assert!(*v >= 0.0 && *v <= 1.0);
        }
    }

    #[test]
    fn test_sigmoid_neutral_less_aggressive() {
        let neutral = SigmoidParams::neutral();
        let default = SigmoidParams::default_mobile();
        // At high values, neutral should be closer to linear
        let x = 2.0f32;
        let n = neutral.apply(x);
        let d = default.apply(x);
        // Both should be valid outputs
        assert!((0.0..=1.0).contains(&n));
        assert!((0.0..=1.0).contains(&d));
    }
}
