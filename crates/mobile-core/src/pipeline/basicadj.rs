//! Basic adjustment parameters — exposure, white balance, contrast, saturation.
//!
//! Ported (simplified) from CalibRaw's `pipeline/basicadj.rs`.
//! Contains the core parameter types serializable to sidecar format.

use serde::{Deserialize, Serialize};

/// Maximum number of points in a tone curve.
pub const MAX_POINT_CURVE_POINTS: usize = 16;

/// Temperature limits in Kelvin.
pub const MIN_TEMPERATURE_KELVIN: f32 = 2000.0;
pub const MAX_TEMPERATURE_KELVIN: f32 = 50000.0;

/// White balance tint offset limit.
pub const MAX_WHITE_BALANCE_TINT: f32 = 150.0;
pub const MIN_WHITE_BALANCE_TINT: f32 = -150.0;

/// A point curve for tone mapping (up to 16 control points).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointCurve {
    pub points: [[f32; 2]; MAX_POINT_CURVE_POINTS],
    pub len: u32,
}

impl PointCurve {
    /// Create a linear (identity) curve.
    pub const fn linear() -> Self {
        let mut points = [[1.0, 1.0]; MAX_POINT_CURVE_POINTS];
        points[0] = [0.0, 0.0];
        Self { points, len: 2 }
    }

    /// Reset to linear.
    pub fn reset(&mut self) {
        *self = Self::linear();
    }

    /// Check if this is an identity (linear) curve.
    pub fn is_identity(&self) -> bool {
        let len = self.len.clamp(2, MAX_POINT_CURVE_POINTS as u32) as usize;
        if self.points[0][0].abs() > 1e-6 || (self.points[len - 1][0] - 1.0).abs() > 1e-6 {
            return false;
        }
        self.points[..len]
            .iter()
            .all(|point| (point[1] - point[0]).abs() <= 1e-6)
    }

    /// Evaluate the curve at input x using linear interpolation.
    pub fn evaluate(&self, x: f32) -> f32 {
        let len = self.len.clamp(2, MAX_POINT_CURVE_POINTS as u32) as usize;
        let x = x.clamp(0.0, 1.0);

        if x <= self.points[0][0] {
            return self.points[0][1];
        }
        if x >= self.points[len - 1][0] {
            return self.points[len - 1][1];
        }

        for i in 0..len - 1 {
            let (x0, y0) = (self.points[i][0], self.points[i][1]);
            let (x1, y1) = (self.points[i + 1][0], self.points[i + 1][1]);
            if x >= x0 && x <= x1 {
                let t = if (x1 - x0).abs() < 1e-10 {
                    0.0
                } else {
                    (x - x0) / (x1 - x0)
                };
                return y0 + (y1 - y0) * t;
            }
        }
        x
    }

    /// Sanitize curve points (enforce ordering, clamp values).
    pub fn sanitize(&mut self) {
        const MIN_X_GAP: f32 = 0.005;

        self.len = self.len.clamp(2, MAX_POINT_CURVE_POINTS as u32);
        let len = self.len as usize;
        for index in 0..len {
            let lower = if index == 0 {
                0.0
            } else {
                self.points[index - 1][0] + MIN_X_GAP
            };
            let remaining = (len - 1 - index) as f32;
            let upper = 1.0 - MIN_X_GAP * remaining;
            self.points[index][0] = self.points[index][0].clamp(lower, upper.max(lower));
            self.points[index][1] = self.points[index][1].clamp(0.0, 1.0);
        }
        for point in &mut self.points[len..] {
            *point = [1.0, 1.0];
        }
    }
}

impl Default for PointCurve {
    fn default() -> Self {
        Self::linear()
    }
}

/// White balance parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WhiteBalance {
    /// Color temperature in Kelvin.
    pub temperature: f32,
    /// Tint offset (green-magenta axis).
    pub tint: f32,
}

impl WhiteBalance {
    pub const fn neutral() -> Self {
        Self {
            temperature: 6500.0,
            tint: 0.0,
        }
    }

    pub fn sanitize(&mut self) {
        self.temperature = self
            .temperature
            .clamp(MIN_TEMPERATURE_KELVIN, MAX_TEMPERATURE_KELVIN);
        self.tint = self
            .tint
            .clamp(MIN_WHITE_BALANCE_TINT, MAX_WHITE_BALANCE_TINT);
    }
}

impl Default for WhiteBalance {
    fn default() -> Self {
        Self::neutral()
    }
}

/// Exposure and basic adjustment parameters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExposureParams {
    /// Exposure compensation in EV stops (-5.0 to +5.0).
    pub exposure: f32,
    /// Contrast adjustment (-100 to +100).
    pub contrast: f32,
    /// Highlight recovery (-100 to +100).
    pub highlights: f32,
    /// Shadow recovery (-100 to +100).
    pub shadows: f32,
    /// Whites adjustment (-100 to +100).
    pub whites: f32,
    /// Blacks adjustment (-100 to +100).
    pub blacks: f32,
    /// Saturation/vibrance (-100 to +100).
    pub saturation: f32,
    /// White balance.
    pub white_balance: WhiteBalance,
}

impl ExposureParams {
    pub const fn neutral() -> Self {
        Self {
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            saturation: 0.0,
            white_balance: WhiteBalance::neutral(),
        }
    }

    /// Check if all parameters are at neutral defaults.
    pub fn is_neutral(&self) -> bool {
        self.exposure.abs() < 1e-6
            && self.contrast.abs() < 1e-6
            && self.highlights.abs() < 1e-6
            && self.shadows.abs() < 1e-6
            && self.whites.abs() < 1e-6
            && self.blacks.abs() < 1e-6
            && self.saturation.abs() < 1e-6
            && (self.white_balance.temperature - 6500.0).abs() < 1.0
            && self.white_balance.tint.abs() < 1e-6
    }

    pub fn sanitize(&mut self) {
        self.exposure = self.exposure.clamp(-5.0, 5.0);
        self.contrast = self.contrast.clamp(-100.0, 100.0);
        self.highlights = self.highlights.clamp(-100.0, 100.0);
        self.shadows = self.shadows.clamp(-100.0, 100.0);
        self.whites = self.whites.clamp(-100.0, 100.0);
        self.blacks = self.blacks.clamp(-100.0, 100.0);
        self.saturation = self.saturation.clamp(-100.0, 100.0);
        self.white_balance.sanitize();
    }
}

impl Default for ExposureParams {
    fn default() -> Self {
        Self::neutral()
    }
}

/// Highlight reconstruction method.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighlightReconstructionMethod {
    Off,
    Lch,
    #[default]
    InpaintOpposed,
}

/// Color grading treatment applied before/after tone mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Treatment {
    #[default]
    None,
    Color,
    BlackAndWhite,
}

/// Convert a temperature in Kelvin to a normalized offset (-1.0 to 1.0).
pub fn temperature_offset_from_kelvin(kelvin: f32) -> f32 {
    let clamped = kelvin.clamp(MIN_TEMPERATURE_KELVIN, MAX_TEMPERATURE_KELVIN);
    // Map 2000K -> -1.0, 6500K -> 0.0, 50000K -> 1.0 (log scale)
    let log_min = MIN_TEMPERATURE_KELVIN.ln();
    let log_max = MAX_TEMPERATURE_KELVIN.ln();
    let log_neutral = 6500.0_f32.ln();
    let log_k = clamped.ln();

    if log_k < log_neutral {
        (log_k - log_neutral) / (log_neutral - log_min)
    } else {
        (log_k - log_neutral) / (log_max - log_neutral)
    }
}

/// Convert a normalized offset back to Kelvin.
pub fn temperature_kelvin_from_offset(offset: f32) -> f32 {
    let offset = offset.clamp(-1.0, 1.0);
    let log_min = MIN_TEMPERATURE_KELVIN.ln();
    let log_max = MAX_TEMPERATURE_KELVIN.ln();
    let log_neutral = 6500.0_f32.ln();

    let log_k = if offset < 0.0 {
        log_neutral + offset * (log_neutral - log_min)
    } else {
        log_neutral + offset * (log_max - log_neutral)
    };
    log_k.exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_curve_linear() {
        let curve = PointCurve::linear();
        assert!(curve.is_identity());
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-6);
        assert!((curve.evaluate(0.5) - 0.5).abs() < 1e-6);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_point_curve_evaluate() {
        let mut curve = PointCurve::linear();
        curve.points[0] = [0.0, 0.0];
        curve.points[1] = [0.5, 0.8];
        curve.points[2] = [1.0, 1.0];
        curve.len = 3;

        assert!((curve.evaluate(0.25) - 0.4).abs() < 1e-5);
        assert!((curve.evaluate(0.5) - 0.8).abs() < 1e-5);
        assert!((curve.evaluate(0.75) - 0.9).abs() < 1e-5);
    }

    #[test]
    fn test_white_balance_sanitize() {
        let mut wb = WhiteBalance {
            temperature: 100000.0,
            tint: 500.0,
        };
        wb.sanitize();
        assert_eq!(wb.temperature, MAX_TEMPERATURE_KELVIN);
        assert_eq!(wb.tint, MAX_WHITE_BALANCE_TINT);
    }

    #[test]
    fn test_exposure_params_neutral() {
        let params = ExposureParams::neutral();
        assert!(params.is_neutral());
    }

    #[test]
    fn test_exposure_params_sanitize() {
        let mut params = ExposureParams {
            exposure: 10.0,
            contrast: 200.0,
            ..ExposureParams::neutral()
        };
        params.sanitize();
        assert_eq!(params.exposure, 5.0);
        assert_eq!(params.contrast, 100.0);
    }

    #[test]
    fn test_temperature_roundtrip() {
        for &k in &[2000.0, 3200.0, 5500.0, 6500.0, 7500.0, 10000.0] {
            let offset = temperature_offset_from_kelvin(k);
            let back = temperature_kelvin_from_offset(offset);
            assert!((back - k).abs() < 10.0, "roundtrip failed for {}K", k);
        }
    }

    #[test]
    fn test_temperature_neutral() {
        let offset = temperature_offset_from_kelvin(6500.0);
        assert!(offset.abs() < 1e-5);
    }
}
