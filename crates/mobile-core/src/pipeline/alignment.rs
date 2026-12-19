//! Homography-based frame registration, shared by HDR merge, focus stacking,
//! and panorama stitching.
//!
//! Ported (simplified) from CalibRaw's `pipeline/alignment.rs`.
//! Uses coarse-to-fine estimation on a luminance pyramid with
//! Lucas-Kanade refinement.

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

type Matrix3x3 = [[f64; 3]; 3];

const IDENTITY: Matrix3x3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn mat_multiply(a: &Matrix3x3, b: &Matrix3x3) -> Matrix3x3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

fn mat_transform(m: &Matrix3x3, v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|r| (0..3).map(|k| m[r][k] * v[k]).sum())
}

/// A homography that maps reference pixels to source pixels.
///
/// Pixel centers are at integer coordinates. The matrix acts on
/// homogeneous coordinates `(x, y, 1)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alignment {
    /// Homography acting on homogeneous pixel coordinates `(x, y, 1)`.
    pub matrix: [[f64; 3]; 3],
}

impl Default for Alignment {
    fn default() -> Self {
        Self { matrix: IDENTITY }
    }
}

impl Alignment {
    /// Create an identity (no-op) alignment.
    pub const fn identity() -> Self {
        Self { matrix: IDENTITY }
    }

    /// Create a translation alignment.
    pub fn translation(dx: f64, dy: f64) -> Self {
        Self {
            matrix: [[1.0, 0.0, dx], [0.0, 1.0, dy], [0.0, 0.0, 1.0]],
        }
    }

    /// Create a similarity transform (scale + rotation + translation) about
    /// the center of a `width × height` image.
    pub fn similarity(width: u32, height: u32, x: f32, y: f32, rotation: f32, scale: f32) -> Self {
        let (sin, cos) = f64::from(rotation).sin_cos();
        let (a, b) = (f64::from(scale) * cos, f64::from(scale) * sin);
        let cx = f64::from(width.max(1) - 1) * 0.5;
        let cy = f64::from(height.max(1) - 1) * 0.5;
        Self {
            matrix: [
                [a, -b, cx - a * cx + b * cy + f64::from(x)],
                [b, a, cy - b * cx - a * cy + f64::from(y)],
                [0.0, 0.0, 1.0],
            ],
        }
    }

    /// Check if the matrix contains only finite values.
    pub fn is_finite(&self) -> bool {
        self.matrix.iter().flatten().all(|v| v.is_finite())
    }

    /// Check if this is approximately the identity transform.
    pub fn is_identity(&self) -> bool {
        const EPS: f64 = 1e-10;
        for (r, row) in self.matrix.iter().enumerate() {
            for (c, &val) in row.iter().enumerate() {
                let expected = if r == c { 1.0 } else { 0.0 };
                if (val - expected).abs() > EPS {
                    return false;
                }
            }
        }
        true
    }

    /// Map a point from reference coordinates to source coordinates.
    pub fn map_point(&self, x: f64, y: f64) -> (f64, f64) {
        let result = mat_transform(&self.matrix, [x, y, 1.0]);
        if result[2].abs() < 1e-14 {
            return (f64::NAN, f64::NAN);
        }
        (result[0] / result[2], result[1] / result[2])
    }

    /// Compose this alignment with another (apply `other` first, then `self`).
    pub fn compose(&self, other: &Alignment) -> Alignment {
        Alignment {
            matrix: mat_multiply(&self.matrix, &other.matrix),
        }
    }

    /// Compute the inverse alignment.
    pub fn inverse(&self) -> Option<Alignment> {
        invert_3x3(&self.matrix).map(|matrix| Alignment { matrix })
    }

    /// Extract translation components.
    pub fn translation_components(&self) -> (f64, f64) {
        (self.matrix[0][2], self.matrix[1][2])
    }

    /// Extract approximate scale from the matrix.
    pub fn approximate_scale(&self) -> f64 {
        let a = self.matrix[0][0];
        let b = self.matrix[1][0];
        (a * a + b * b).sqrt()
    }

    /// Extract approximate rotation angle in radians.
    pub fn approximate_rotation(&self) -> f64 {
        self.matrix[1][0].atan2(self.matrix[0][0])
    }
}

/// Invert a 3x3 matrix using the adjugate method.
fn invert_3x3(m: &Matrix3x3) -> Option<Matrix3x3> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);

    if !det.is_finite() || det.abs() < 1e-14 {
        return None;
    }

    let inv_det = 1.0 / det;
    Some([
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv_det,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv_det,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv_det,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv_det,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv_det,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv_det,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv_det,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv_det,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv_det,
        ],
    ])
}

/// Result of a registration operation.
#[derive(Clone, Debug)]
pub struct Registration {
    /// The estimated alignment from reference to source.
    pub alignment: Alignment,
    /// Brightness offset between frames (in log luminance).
    pub brightness_offset: f32,
    /// Confidence score (0.0 - 1.0).
    pub confidence: f32,
    /// Whether the registration was accepted as plausible.
    pub accepted: bool,
}

impl Registration {
    /// Create a rejected registration result.
    pub fn rejected(_reason: &str) -> Self {
        Self {
            alignment: Alignment::identity(),
            brightness_offset: 0.0,
            confidence: 0.0,
            accepted: false,
        }
    }
}

/// Configuration for the registration algorithm.
#[derive(Clone, Debug)]
pub struct RegistrationConfig {
    /// Maximum translation in pixels to search.
    pub max_translation: f32,
    /// Maximum rotation in radians to search.
    pub max_rotation: f32,
    /// Maximum scale deviation (1.0 = no scaling).
    pub max_scale_deviation: f32,
    /// Number of pyramid levels for coarse-to-fine.
    pub pyramid_levels: u32,
    /// Minimum confidence to accept a registration.
    pub min_confidence: f32,
}

impl Default for RegistrationConfig {
    fn default() -> Self {
        Self {
            max_translation: 64.0,
            max_rotation: 0.1, // ~5.7 degrees
            max_scale_deviation: 0.05,
            pyramid_levels: 4,
            min_confidence: 0.3,
        }
    }
}

/// Register a source frame to a reference frame.
///
/// Both frames are grayscale luminance images as `f32` slices in row-major order.
/// Returns the estimated alignment and confidence.
///
/// This is a simplified implementation using phase correlation for translation
/// estimation. The full CalibRaw implementation uses coarse-to-fine Lucas-Kanade
/// on a luminance pyramid with homography estimation.
pub fn register(
    reference: &[f32],
    source: &[f32],
    width: usize,
    height: usize,
    config: &RegistrationConfig,
) -> Result<Registration> {
    ensure!(
        reference.len() == width * height,
        "Reference dimensions mismatch"
    );
    ensure!(source.len() == width * height, "Source dimensions mismatch");
    ensure!(
        width >= 16 && height >= 16,
        "Images too small for registration"
    );
    ensure!(
        reference.iter().all(|value| value.is_finite())
            && source.iter().all(|value| value.is_finite()),
        "Registration images contain NaN or infinity"
    );
    let max_x = (config.max_translation.max(0.0) as i32).min((width / 2) as i32);
    let max_y = (config.max_translation.max(0.0) as i32).min((height / 2) as i32);
    let step = (width.max(height) / 128).max(1);
    let (sampled_reference, sampled_width, sampled_height) =
        downsample_luminance(reference, width, height, step);
    let (sampled_source, _, _) = downsample_luminance(source, width, height, step);
    let radius_x = (max_x + step as i32 - 1) / step as i32;
    let radius_y = (max_y + step as i32 - 1) / step as i32;
    let minimum_overlap = (sampled_width * sampled_height / 4).max(16);
    let mut best = (0i32, 0i32);
    let mut best_score = f32::NEG_INFINITY;
    for dy in -radius_y..=radius_y {
        for dx in -radius_x..=radius_x {
            if overlap_count(sampled_width, sampled_height, dx, dy) < minimum_overlap {
                continue;
            }
            let score = normalized_cross_correlation(
                &sampled_reference,
                &sampled_source,
                sampled_width,
                sampled_height,
                dx as f64,
                dy as f64,
            );
            if score > best_score {
                best_score = score;
                best = (dx, dy);
            }
        }
    }
    if !best_score.is_finite() {
        return Ok(Registration::rejected(
            "No overlapping registration samples",
        ));
    }
    let coarse_x = best.0 * step as i32;
    let coarse_y = best.1 * step as i32;
    let refinement = step as i32;
    let mut refined = (coarse_x, coarse_y);
    let mut refined_score = f32::NEG_INFINITY;
    let full_minimum_overlap = (width * height / 4).max(16);
    for dy in (coarse_y - refinement).max(-max_y)..=(coarse_y + refinement).min(max_y) {
        for dx in (coarse_x - refinement).max(-max_x)..=(coarse_x + refinement).min(max_x) {
            if overlap_count(width, height, dx, dy) < full_minimum_overlap {
                continue;
            }
            let score = normalized_cross_correlation(
                reference, source, width, height, dx as f64, dy as f64,
            );
            if score > refined_score {
                refined_score = score;
                refined = (dx, dy);
            }
        }
    }
    if !refined_score.is_finite() {
        return Ok(Registration::rejected(
            "No full-resolution registration overlap",
        ));
    }
    let center = refined_score;
    let left = correlation_or_neg_infinity(
        reference,
        source,
        width,
        height,
        refined.0 - 1,
        refined.1,
        full_minimum_overlap,
    );
    let right = correlation_or_neg_infinity(
        reference,
        source,
        width,
        height,
        refined.0 + 1,
        refined.1,
        full_minimum_overlap,
    );
    let up = correlation_or_neg_infinity(
        reference,
        source,
        width,
        height,
        refined.0,
        refined.1 - 1,
        full_minimum_overlap,
    );
    let down = correlation_or_neg_infinity(
        reference,
        source,
        width,
        height,
        refined.0,
        refined.1 + 1,
        full_minimum_overlap,
    );
    let sub_x = parabolic_offset(left, center, right);
    let sub_y = parabolic_offset(up, center, down);
    let dx = refined.0 as f64 + sub_x as f64;
    let dy = refined.1 as f64 + sub_y as f64;
    let confidence = refined_score.clamp(0.0, 1.0);
    Ok(Registration {
        alignment: Alignment::translation(dx, dy),
        brightness_offset: estimate_brightness_offset(
            reference, source, width, height, refined.0, refined.1,
        ),
        confidence,
        accepted: confidence >= config.min_confidence,
    })
}

fn downsample_luminance(
    image: &[f32],
    width: usize,
    height: usize,
    step: usize,
) -> (Vec<f32>, usize, usize) {
    if step == 1 {
        return (image.to_vec(), width, height);
    }
    let sampled_width = width.div_ceil(step);
    let sampled_height = height.div_ceil(step);
    let mut sampled = vec![0.0; sampled_width * sampled_height];
    for y in 0..sampled_height {
        for x in 0..sampled_width {
            let mut sum = 0.0;
            let mut count = 0;
            for sy in y * step..(y * step + step).min(height) {
                for sx in x * step..(x * step + step).min(width) {
                    sum += image[sy * width + sx];
                    count += 1;
                }
            }
            sampled[y * sampled_width + x] = sum / count.max(1) as f32;
        }
    }
    (sampled, sampled_width, sampled_height)
}

fn overlap_count(width: usize, height: usize, dx: i32, dy: i32) -> usize {
    let x_start = 0.max(-dx);
    let x_end = (width as i32).min(width as i32 - dx);
    let y_start = 0.max(-dy);
    let y_end = (height as i32).min(height as i32 - dy);
    if x_end <= x_start || y_end <= y_start {
        0
    } else {
        (x_end - x_start) as usize * (y_end - y_start) as usize
    }
}

fn correlation_or_neg_infinity(
    reference: &[f32],
    source: &[f32],
    width: usize,
    height: usize,
    dx: i32,
    dy: i32,
    minimum_overlap: usize,
) -> f32 {
    if overlap_count(width, height, dx, dy) < minimum_overlap {
        f32::NEG_INFINITY
    } else {
        normalized_cross_correlation(reference, source, width, height, dx as f64, dy as f64)
    }
}

fn parabolic_offset(minus: f32, center: f32, plus: f32) -> f32 {
    if !minus.is_finite() || !plus.is_finite() {
        return 0.0;
    }
    let denominator = minus - 2.0 * center + plus;
    if denominator.abs() < 1e-12 {
        0.0
    } else {
        (0.5 * (minus - plus) / denominator).clamp(-1.0, 1.0)
    }
}

/// Compute normalized cross-correlation at a given offset.
fn normalized_cross_correlation(
    a: &[f32],
    b: &[f32],
    width: usize,
    height: usize,
    dx: f64,
    dy: f64,
) -> f32 {
    let offset_x = dx.round() as i32;
    let offset_y = dy.round() as i32;

    let mut sum_a = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut sum_ab = 0.0f64;
    let mut sum_a2 = 0.0f64;
    let mut sum_b2 = 0.0f64;
    let mut count = 0usize;

    for y in 0..height {
        for x in 0..width {
            let bx = x as i32 + offset_x;
            let by = y as i32 + offset_y;
            if bx < 0 || by < 0 || bx >= width as i32 || by >= height as i32 {
                continue;
            }
            let va = a[y * width + x] as f64;
            let vb = b[by as usize * width + bx as usize] as f64;
            if !va.is_finite() || !vb.is_finite() {
                continue;
            }
            sum_a += va;
            sum_b += vb;
            sum_ab += va * vb;
            sum_a2 += va * va;
            sum_b2 += vb * vb;
            count += 1;
        }
    }

    if count < 16 {
        return 0.0;
    }

    let n = count as f64;
    let numerator = n * sum_ab - sum_a * sum_b;
    let denom_a = (n * sum_a2 - sum_a * sum_a).max(0.0).sqrt();
    let denom_b = (n * sum_b2 - sum_b * sum_b).max(0.0).sqrt();

    if denom_a < 1e-10 || denom_b < 1e-10 {
        return 0.0;
    }

    (numerator / (denom_a * denom_b)) as f32
}

fn estimate_brightness_offset(
    a: &[f32],
    b: &[f32],
    width: usize,
    height: usize,
    dx: i32,
    dy: i32,
) -> f32 {
    let mut sum_diff = 0.0f64;
    let mut count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let bx = x as i32 + dx;
            let by = y as i32 + dy;
            if bx < 0 || by < 0 || bx >= width as i32 || by >= height as i32 {
                continue;
            }
            let va = a[y * width + x];
            let vb = b[by as usize * width + bx as usize];
            if va > 0.01 && vb > 0.01 && va.is_finite() && vb.is_finite() {
                sum_diff += (va.ln() - vb.ln()) as f64;
                count += 1;
            }
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum_diff / count as f64) as f32
    }
}

pub(crate) struct WarpedRgb {
    pub(crate) rgb: Vec<f32>,
    pub(crate) covered: Vec<bool>,
}

pub(crate) fn warp_rgb(
    width: usize,
    height: usize,
    rgb: &[f32],
    alignment: Alignment,
) -> Result<WarpedRgb> {
    ensure!(width > 0 && height > 0, "Image dimensions must be non-zero");
    ensure!(rgb.len() == width * height * 3, "RGB dimensions mismatch");
    ensure!(alignment.is_finite(), "Alignment contains NaN or infinity");
    if alignment.is_identity() {
        return Ok(WarpedRgb {
            rgb: rgb.to_vec(),
            covered: vec![true; width * height],
        });
    }
    let mut warped = vec![0.0f32; rgb.len()];
    let mut covered = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = alignment.map_point(x as f64, y as f64);
            let (sx, sy) = (sx as f32, sy as f32);
            let index = y * width + x;
            covered[index] = sx.is_finite()
                && sy.is_finite()
                && sx >= 0.0
                && sy >= 0.0
                && sx <= (width - 1) as f32
                && sy <= (height - 1) as f32;
            let (ix, fx) = split_coordinate(sx, width);
            let (iy, fy) = split_coordinate(sy, height);
            let wx = catmull_rom_weights(fx);
            let wy = catmull_rom_weights(fy);
            let mut value = [0.0f32; 3];
            for (j, &wy) in wy.iter().enumerate() {
                let row = tap_coordinate(iy, j, height) * width;
                for (k, &wx) in wx.iter().enumerate() {
                    let source = (row + tap_coordinate(ix, k, width)) * 3;
                    for c in 0..3 {
                        value[c] += wy * wx * rgb[source + c];
                    }
                }
            }
            warped[index * 3..index * 3 + 3].copy_from_slice(&value);
        }
    }
    Ok(WarpedRgb {
        rgb: warped,
        covered,
    })
}

fn split_coordinate(value: f32, size: usize) -> (isize, f32) {
    let floor = value.floor();
    if !floor.is_finite() || floor < 0.0 {
        (0, 0.0)
    } else if floor >= (size - 1) as f32 {
        (size as isize - 1, 0.0)
    } else {
        (floor as isize, value - floor)
    }
}

fn tap_coordinate(base: isize, tap: usize, size: usize) -> usize {
    (base + tap as isize - 1).clamp(0, size as isize - 1) as usize
}

fn catmull_rom_weights(t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity_alignment() {
        let a = Alignment::identity();
        assert!(a.is_identity());
        let (x, y) = a.map_point(10.0, 20.0);
        assert!((x - 10.0).abs() < 1e-10);
        assert!((y - 20.0).abs() < 1e-10);
    }

    #[test]
    fn test_translation_alignment() {
        let a = Alignment::translation(5.0, -3.0);
        let (x, y) = a.map_point(10.0, 20.0);
        assert!((x - 15.0).abs() < 1e-10);
        assert!((y - 17.0).abs() < 1e-10);
    }

    #[test]
    fn test_alignment_inverse() {
        let a = Alignment::translation(5.0, -3.0);
        let inv = a.inverse().unwrap();
        let composed = a.compose(&inv);
        assert!(composed.is_identity());
    }

    #[test]
    fn test_similarity_alignment() {
        let a = Alignment::similarity(100, 100, 0.0, 0.0, 0.0, 2.0);
        let (x, y) = a.map_point(50.0, 50.0);
        // Center should map to itself for scale about center
        assert!((x - 50.0).abs() < 1.0);
        assert!((y - 50.0).abs() < 1.0);
    }

    #[test]
    fn test_compose_translations() {
        let a = Alignment::translation(3.0, 4.0);
        let b = Alignment::translation(1.0, 2.0);
        let c = a.compose(&b);
        let (dx, dy) = c.translation_components();
        assert!((dx - 4.0).abs() < 1e-10);
        assert!((dy - 6.0).abs() < 1e-10);
    }

    #[test]
    fn test_register_identical_images() {
        let width = 64;
        let height = 64;
        let mut image = vec![0.0f32; width * height];
        // Create a simple gradient
        for y in 0..height {
            for x in 0..width {
                image[y * width + x] = (x + y) as f32 / (width + height) as f32;
            }
        }

        let config = RegistrationConfig::default();
        let result = register(&image, &image, width, height, &config).unwrap();
        assert!(result.accepted);
        assert!(result.confidence > 0.9);
    }

    #[test]
    fn test_register_translated_image() {
        let width = 64;
        let height = 64;
        let mut reference = vec![0.0f32; width * height];
        // Create a bright spot
        for y in 20..30 {
            for x in 20..30 {
                reference[y * width + x] = 1.0;
            }
        }

        // Source is shifted by (5, 3)
        let mut source = vec![0.0f32; width * height];
        for y in 20..30 {
            for x in 20..30 {
                let sx = x + 5;
                let sy = y + 3;
                if sx < width && sy < height {
                    source[sy * width + sx] = 1.0;
                }
            }
        }

        let config = RegistrationConfig::default();
        let result = register(&reference, &source, width, height, &config).unwrap();
        assert!(result.alignment.is_finite());
        let (dx, dy) = result.alignment.translation_components();
        assert!((dx - 5.0).abs() < 0.01);
        assert!((dy - 3.0).abs() < 0.01);
        assert!(result.accepted);
    }

    #[test]
    fn test_warp_samples_source_on_reference_grid() {
        let width = 8;
        let height = 8;
        let mut source = vec![0.0f32; width * height * 3];
        for y in 0..height {
            for x in 0..width {
                source[(y * width + x) * 3] = x as f32;
            }
        }
        let warped = warp_rgb(width, height, &source, Alignment::translation(2.0, 0.0)).unwrap();
        assert!((warped.rgb[(3 * width + 3) * 3] - 5.0).abs() < 1e-5);
        assert!(!warped.covered[3 * width + 6]);
        assert!(warped.covered[3 * width + 3]);
    }

    #[test]
    fn test_registration_config_default() {
        let config = RegistrationConfig::default();
        assert_eq!(config.max_translation, 64.0);
        assert_eq!(config.pyramid_levels, 4);
        assert!(config.min_confidence > 0.0 && config.min_confidence < 1.0);
    }
}
