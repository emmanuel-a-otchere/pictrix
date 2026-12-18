//! Noise profiling and reduction.
//!
//! Ported (simplified) from CalibRaw's `pipeline/noise.rs`.

use serde::{Deserialize, Serialize};

/// Noise profile for a camera at a given ISO.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoiseProfile {
    /// Camera make.
    pub camera_make: String,
    /// Camera model.
    pub camera_model: String,
    /// ISO value.
    pub iso: f32,
    /// Poisson (shot noise) coefficient.
    pub poisson: f32,
    /// Gaussian (read noise) coefficient.
    pub gaussian: f32,
}

impl NoiseProfile {
    /// Create a generic noise profile for unknown cameras.
    pub fn generic(iso: f32) -> Self {
        // Heuristic: noise scales with ISO
        let iso_factor = (iso / 200.0).max(1.0);
        Self {
            camera_make: "Generic".to_string(),
            camera_model: "Generic".to_string(),
            iso,
            poisson: 0.001 * iso_factor,
            gaussian: 0.0005 * iso_factor,
        }
    }

    /// Estimate the noise standard deviation at a given signal level.
    pub fn noise_std(&self, signal: f32) -> f32 {
        (self.poisson * signal.max(0.0) + self.gaussian * self.gaussian).sqrt()
    }
}

/// Noise reduction quality tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DenoiseQuality {
    /// Fast, lower quality (preview).
    Fast,
    /// Balanced quality/speed.
    #[default]
    Balanced,
    /// High quality (export).
    High,
}

impl DenoiseQuality {
    /// Get the spatial search radius for this quality tier.
    pub fn search_radius(&self) -> usize {
        match self {
            DenoiseQuality::Fast => 1,
            DenoiseQuality::Balanced => 2,
            DenoiseQuality::High => 3,
        }
    }
}

/// Noise reduction parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseReductionParams {
    /// Luminance noise reduction amount (0.0 - 1.0).
    pub luminance: f32,
    /// Chrominance noise reduction amount (0.0 - 1.0).
    pub chrominance: f32,
    /// Detail preservation (0.0 - 1.0, higher = more detail kept).
    pub detail: f32,
    /// Quality tier.
    pub quality: DenoiseQuality,
}

impl NoiseReductionParams {
    pub const fn off() -> Self {
        Self {
            luminance: 0.0,
            chrominance: 0.0,
            detail: 1.0,
            quality: DenoiseQuality::Fast,
        }
    }

    pub const fn default_mobile() -> Self {
        Self {
            luminance: 0.3,
            chrominance: 0.5,
            detail: 0.7,
            quality: DenoiseQuality::Balanced,
        }
    }

    pub fn is_off(&self) -> bool {
        self.luminance.abs() < 1e-6 && self.chrominance.abs() < 1e-6
    }

    pub fn sanitize(&mut self) {
        self.luminance = self.luminance.clamp(0.0, 1.0);
        self.chrominance = self.chrominance.clamp(0.0, 1.0);
        self.detail = self.detail.clamp(0.0, 1.0);
    }
}

impl Default for NoiseReductionParams {
    fn default() -> Self {
        Self::default_mobile()
    }
}

/// Apply simple bilateral-style noise reduction to an RGB image.
///
/// This is a simplified edge-preserving filter suitable for mobile previews.
/// The full CalibRaw implementation uses non-local means with patch matching.
pub fn apply_noise_reduction(
    data: &[f32],
    width: usize,
    height: usize,
    params: &NoiseReductionParams,
) -> Vec<f32> {
    if params.is_off() {
        return data.to_vec();
    }

    let radius = params.quality.search_radius();
    let mut output = data.to_vec();
    let spatial_sigma = radius as f32;
    let range_sigma = 0.1 + (1.0 - params.detail) * 0.2;

    for y in radius..height - radius {
        for x in radius..width - radius {
            let center_idx = (y * width + x) * 3;
            let center_lum = data[center_idx] * 0.299
                + data[center_idx + 1] * 0.587
                + data[center_idx + 2] * 0.114;

            let mut weighted_sum = [0.0f32; 3];
            let mut total_weight = 0.0f32;

            for dy in -(radius as i32)..=(radius as i32) {
                for dx in -(radius as i32)..=(radius as i32) {
                    let nx = (x as i32 + dx) as usize;
                    let ny = (y as i32 + dy) as usize;
                    let nidx = (ny * width + nx) * 3;

                    let neighbor_lum = data[nidx] * 0.299
                        + data[nidx + 1] * 0.587
                        + data[nidx + 2] * 0.114;

                    let spatial_dist = ((dx * dx + dy * dy) as f32).sqrt();
                    let range_dist = (center_lum - neighbor_lum).abs();

                    let spatial_w = (-spatial_dist * spatial_dist
                        / (2.0 * spatial_sigma * spatial_sigma))
                        .exp();
                    let range_w =
                        (-range_dist * range_dist / (2.0 * range_sigma * range_sigma)).exp();
                    let weight = spatial_w * range_w;

                    weighted_sum[0] += data[nidx] * weight;
                    weighted_sum[1] += data[nidx + 1] * weight;
                    weighted_sum[2] += data[nidx + 2] * weight;
                    total_weight += weight;
                }
            }

            if total_weight > 1e-10 {
                let blend_lum = params.luminance;
                for c in 0..3 {
                    let filtered = weighted_sum[c] / total_weight;
                    output[center_idx + c] =
                        data[center_idx + c] * (1.0 - blend_lum) + filtered * blend_lum;
                }
            }
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_noise_profile_generic() {
        let profile = NoiseProfile::generic(400.0);
        assert_eq!(profile.iso, 400.0);
        assert!(profile.poisson > 0.0);
        assert!(profile.gaussian > 0.0);
    }

    #[test]
    fn test_noise_std_increases_with_iso() {
        let low = NoiseProfile::generic(100.0);
        let high = NoiseProfile::generic(1600.0);
        assert!(high.noise_std(0.5) > low.noise_std(0.5));
    }

    #[test]
    fn test_noise_std_increases_with_signal() {
        let profile = NoiseProfile::generic(400.0);
        assert!(profile.noise_std(0.8) > profile.noise_std(0.1));
    }

    #[test]
    fn test_denoise_quality_radius() {
        assert_eq!(DenoiseQuality::Fast.search_radius(), 1);
        assert_eq!(DenoiseQuality::Balanced.search_radius(), 2);
        assert_eq!(DenoiseQuality::High.search_radius(), 3);
    }

    #[test]
    fn test_noise_reduction_off() {
        let params = NoiseReductionParams::off();
        assert!(params.is_off());
    }

    #[test]
    fn test_noise_reduction_sanitize() {
        let mut params = NoiseReductionParams {
            luminance: 2.0,
            chrominance: -1.0,
            detail: 5.0,
            quality: DenoiseQuality::Balanced,
        };
        params.sanitize();
        assert_eq!(params.luminance, 1.0);
        assert_eq!(params.chrominance, 0.0);
        assert_eq!(params.detail, 1.0);
    }

    #[test]
    fn test_apply_noise_reduction_off() {
        let data = vec![0.5f32; 8 * 8 * 3];
        let params = NoiseReductionParams::off();
        let output = apply_noise_reduction(&data, 8, 8, &params);
        assert_eq!(output, data);
    }

    #[test]
    fn test_apply_noise_reduction_smooths() {
        // Create a noisy image
        let mut data = vec![0.5f32; 16 * 16 * 3];
        for i in 0..data.len() {
            data[i] += if i % 2 == 0 { 0.2 } else { -0.2 };
        }

        let params = NoiseReductionParams {
            luminance: 0.8,
            chrominance: 0.0,
            detail: 0.5,
            quality: DenoiseQuality::Fast,
        };
        let output = apply_noise_reduction(&data, 16, 16, &params);

        // Output should have lower variance (smoother)
        let input_var = variance(&data);
        let output_var = variance(&output);
        assert!(output_var < input_var);
    }

    fn variance(data: &[f32]) -> f32 {
        let mean = data.iter().sum::<f32>() / data.len() as f32;
        data.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / data.len() as f32
    }
}
