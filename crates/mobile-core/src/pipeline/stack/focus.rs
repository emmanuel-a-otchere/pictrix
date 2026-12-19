use super::{
    FocusDepthMap, StackError, StackInput, StackKind, StackMetadata, StackOperation, StackOutput,
    StackPhase, StackProgress,
};
use crate::pipeline::alignment::{register, warp_rgb, Alignment, RegistrationConfig};
use crate::pipeline::pyramid::Plane;
use std::time::Instant;

const SHADOW_FLOOR: f32 = 1.0 / 1024.0;
const LAPLACIAN_REACH: usize = 4;
const TOP_EDGE: usize = 8;

pub struct FocusStack {
    saliency_threshold: f32,
}

impl FocusStack {
    pub fn new() -> Self {
        Self {
            saliency_threshold: 0.3,
        }
    }

    pub fn with_saliency_threshold(mut self, threshold: f32) -> Self {
        self.saliency_threshold = threshold.clamp(0.0, 1.0);
        self
    }
}

impl Default for FocusStack {
    fn default() -> Self {
        Self::new()
    }
}

struct SelectedLevel {
    salience: Vec<f32>,
    detail: Vec<[f32; 3]>,
}

struct BaseLevel {
    sum: Vec<[f32; 3]>,
    count: Vec<u32>,
}

struct FocusAccumulator {
    width: usize,
    height: usize,
    levels: Vec<SelectedLevel>,
    base: BaseLevel,
    range: Vec<[f32; 2]>,
    owners: Vec<u16>,
    salience_total: Vec<f32>,
    frames: usize,
}

struct FocusFusion {
    data: Vec<f32>,
    owners: Vec<u16>,
    confidence: Vec<f32>,
}

impl FocusAccumulator {
    fn new(width: usize, height: usize) -> Result<Self, StackError> {
        if width == 0 || height == 0 {
            return Err(StackError::ProcessingFailed(
                "Focus stack dimensions must be non-zero".to_string(),
            ));
        }
        let pixels = width.checked_mul(height).ok_or_else(|| {
            StackError::ProcessingFailed("Focus stack dimensions overflow".to_string())
        })?;
        let mut sizes = level_sizes(width, height);
        let (base_width, base_height) = sizes.pop().ok_or_else(|| {
            StackError::ProcessingFailed("Focus stack pyramid is empty".to_string())
        })?;
        let levels = sizes
            .into_iter()
            .map(|(w, h)| SelectedLevel {
                salience: vec![f32::NEG_INFINITY; w * h],
                detail: vec![[0.0; 3]; w * h],
            })
            .collect();
        Ok(Self {
            width,
            height,
            levels,
            base: BaseLevel {
                sum: vec![[0.0; 3]; base_width * base_height],
                count: vec![0; base_width * base_height],
            },
            range: vec![[f32::INFINITY, f32::NEG_INFINITY]; pixels],
            owners: vec![0; pixels],
            salience_total: vec![0.0; pixels],
            frames: 0,
        })
    }

    fn add(
        &mut self,
        frame_index: usize,
        rgb: &[f32],
        alignment: Alignment,
        brightness_scale: f32,
    ) -> Result<(), StackError> {
        let pixels = self.width * self.height;
        if rgb.len() != pixels * 3 {
            return Err(StackError::ProcessingFailed(
                "Focus stack frame dimensions do not match".to_string(),
            ));
        }
        if !rgb.iter().all(|v| v.is_finite()) {
            return Err(StackError::ProcessingFailed(
                "Focus stack frame contains NaN or infinity".to_string(),
            ));
        }
        if !brightness_scale.is_finite() || brightness_scale <= 0.0 {
            return Err(StackError::ProcessingFailed(
                "Focus stack brightness scale is invalid".to_string(),
            ));
        }
        if frame_index > u16::MAX as usize {
            return Err(StackError::ProcessingFailed(
                "Too many focus stack frames".to_string(),
            ));
        }
        let warped = warp_rgb(self.width, self.height, rgb, alignment)
            .map_err(|error| StackError::ProcessingFailed(error.to_string()))?;
        let mut encoded = Vec::with_capacity(pixels);
        let mut focus = Vec::with_capacity(pixels);
        for (index, pixel) in warped.rgb.chunks_exact(3).enumerate() {
            let value = [
                (pixel[0] * brightness_scale).max(0.0),
                (pixel[1] * brightness_scale).max(0.0),
                (pixel[2] * brightness_scale).max(0.0),
            ];
            let luminance = (value[0] + 2.0 * value[1] + value[2]) * 0.25;
            encoded.push(value.map(f32::cbrt));
            focus.push((luminance + SHADOW_FLOOR).cbrt());
            if warped.covered[index] {
                let encoded_luminance = encoded_luminance(encoded[index]);
                self.range[index][0] = self.range[index][0].min(encoded_luminance);
                self.range[index][1] = self.range[index][1].max(encoded_luminance);
            }
        }
        let coverage = Plane {
            width: self.width,
            height: self.height,
            data: warped
                .covered
                .into_iter()
                .map(|covered| if covered { 1.0 } else { 0.0 })
                .collect(),
        };
        self.accumulate(
            Plane {
                width: self.width,
                height: self.height,
                data: encoded,
            },
            Plane {
                width: self.width,
                height: self.height,
                data: focus,
            },
            coverage,
            frame_index as u16,
        );
        self.frames += 1;
        Ok(())
    }

    fn accumulate(
        &mut self,
        mut image: Plane<[f32; 3]>,
        mut focus: Plane<f32>,
        mut coverage: Plane<f32>,
        frame_index: u16,
    ) {
        for (level_index, level) in self.levels.iter_mut().enumerate() {
            let next = image.reduce();
            let next_focus = focus.reduce();
            let expanded = next.expand(image.width, image.height);
            let mut detail = image;
            for (value, low) in detail.data.iter_mut().zip(&expanded.data) {
                for c in 0..3 {
                    value[c] -= low[c];
                }
            }
            let expanded_focus = next_focus.expand(focus.width, focus.height);
            for (value, low) in focus.data.iter_mut().zip(&expanded_focus.data) {
                let difference = *value - low;
                *value = difference * difference;
            }
            let salience = focus.blur5();
            let usable = coverage.fully_covered(LAPLACIAN_REACH);
            for index in 0..salience.data.len() {
                if usable.as_ref().is_some_and(|mask| !mask[index]) {
                    continue;
                }
                let value = salience.data[index];
                if level_index == 0 {
                    self.salience_total[index] += value;
                }
                if value > level.salience[index] {
                    level.salience[index] = value;
                    level.detail[index] = detail.data[index];
                    if level_index == 0 {
                        self.owners[index] = frame_index;
                    }
                }
            }
            image = next;
            focus = next_focus;
            coverage = coverage.reduce();
        }
        let usable = coverage.fully_covered(LAPLACIAN_REACH);
        for index in 0..image.data.len() {
            if usable.as_ref().is_some_and(|mask| !mask[index]) {
                continue;
            }
            for c in 0..3 {
                self.base.sum[index][c] += image.data[index][c];
            }
            self.base.count[index] += 1;
        }
    }

    fn finish(self) -> Result<FocusFusion, StackError> {
        if self.frames == 0 {
            return Err(StackError::ProcessingFailed(
                "Focus stack is empty".to_string(),
            ));
        }
        if self.base.count.contains(&0)
            || self
                .levels
                .iter()
                .any(|level| level.salience.iter().any(|value| !value.is_finite()))
            || self
                .range
                .iter()
                .any(|range| !range[0].is_finite() || !range[1].is_finite() || range[0] > range[1])
        {
            return Err(StackError::ProcessingFailed(
                "Focus stack has uncovered pixels".to_string(),
            ));
        }
        let confidence = if let Some(finest) = self.levels.first() {
            finest
                .salience
                .iter()
                .zip(&self.salience_total)
                .map(|(&best, &total)| {
                    if total > 0.0 && best.is_finite() {
                        (best / total).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect()
        } else {
            vec![0.0; self.width * self.height]
        };
        let owners = self.owners.clone();
        let mut sizes = level_sizes(self.width, self.height);
        let (width, height) = sizes.pop().ok_or_else(|| {
            StackError::ProcessingFailed("Focus stack pyramid is empty".to_string())
        })?;
        let mut image = Plane {
            width,
            height,
            data: self
                .base
                .sum
                .into_iter()
                .zip(self.base.count)
                .map(|(sum, count)| sum.map(|value| value / count as f32))
                .collect(),
        };
        for (level, (width, height)) in self.levels.into_iter().zip(sizes).rev() {
            let mut expanded = image.expand(width, height);
            for (value, detail) in expanded.data.iter_mut().zip(level.detail) {
                for c in 0..3 {
                    value[c] += detail[c];
                }
            }
            image = expanded;
        }
        let mut data = Vec::with_capacity(self.width * self.height * 3);
        for (pixel, range) in image.data.into_iter().zip(self.range) {
            let luminance = encoded_luminance(pixel);
            let shift = luminance.clamp(range[0], range[1]) - luminance;
            for value in pixel.map(|value| {
                let corrected = (value + shift).max(0.0);
                corrected * corrected * corrected
            }) {
                if !value.is_finite() {
                    return Err(StackError::ProcessingFailed(
                        "Focus stack exceeded floating-point range".to_string(),
                    ));
                }
                data.push(value);
            }
        }
        Ok(FocusFusion {
            data,
            owners,
            confidence,
        })
    }
}

fn encoded_luminance(rgb: [f32; 3]) -> f32 {
    (rgb[0] + 2.0 * rgb[1] + rgb[2]) * 0.25
}

fn level_sizes(width: usize, height: usize) -> Vec<(usize, usize)> {
    let mut sizes = vec![(width, height)];
    while let Some(&(w, h)) = sizes.last().filter(|(w, h)| (*w).min(*h) >= 2 * TOP_EDGE) {
        sizes.push((w.div_ceil(2), h.div_ceil(2)));
    }
    sizes
}

fn luminance(frame: &super::StackFrame) -> Vec<f32> {
    frame
        .data
        .chunks_exact(3)
        .map(|pixel| (pixel[0] + 2.0 * pixel[1] + pixel[2]) * 0.25)
        .collect()
}

fn ordered_frames(input: &StackInput) -> Vec<&super::StackFrame> {
    let mut frames: Vec<_> = input.frames.iter().collect();
    if frames.iter().all(|frame| {
        frame
            .focus_distance
            .is_some_and(|distance| distance.is_finite() && distance > 0.0)
    }) {
        frames.sort_by(|a, b| {
            a.focus_distance
                .unwrap()
                .total_cmp(&b.focus_distance.unwrap())
        });
    }
    frames
}

fn depth_map(
    frames: &[&super::StackFrame],
    width: usize,
    height: usize,
    fusion: &FocusFusion,
) -> FocusDepthMap {
    let distances = if frames.iter().all(|frame| frame.focus_distance.is_some()) {
        let min = frames
            .iter()
            .filter_map(|frame| frame.focus_distance)
            .fold(f32::INFINITY, f32::min);
        let max = frames
            .iter()
            .filter_map(|frame| frame.focus_distance)
            .fold(f32::NEG_INFINITY, f32::max);
        Some((min, max))
    } else {
        None
    };
    let denominator = frames.len().saturating_sub(1).max(1) as f32;
    let values = fusion
        .owners
        .iter()
        .zip(&fusion.confidence)
        .map(|(&owner, &confidence)| {
            if confidence <= 0.0 {
                return 0.0;
            }
            let index = (owner as usize).min(frames.len() - 1);
            if let Some((min, max)) = distances {
                let distance = frames[index].focus_distance.unwrap();
                if max > min {
                    ((distance - min) / (max - min)).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            } else {
                index as f32 / denominator
            }
        })
        .collect();
    FocusDepthMap {
        width: width as u32,
        height: height as u32,
        values,
        confidence: fusion.confidence.clone(),
    }
}

impl StackOperation for FocusStack {
    fn kind(&self) -> StackKind {
        StackKind::Focus
    }

    fn validate(&self, input: &StackInput) -> Result<(), StackError> {
        let kind = StackKind::Focus;
        if input.frames.len() < kind.min_frames() {
            return Err(StackError::InsufficientFrames {
                min: kind.min_frames(),
                actual: input.frames.len(),
            });
        }
        if input.frames.len() > kind.max_frames() {
            return Err(StackError::TooManyFrames {
                max: kind.max_frames(),
                actual: input.frames.len(),
            });
        }
        let first = &input.frames[0];
        if first.width == 0 || first.height == 0 {
            return Err(StackError::ProcessingFailed(
                "Focus stack dimensions must be non-zero".to_string(),
            ));
        }
        let expected = first.width as usize * first.height as usize * 3;
        for frame in &input.frames {
            if frame.width != first.width || frame.height != first.height {
                return Err(StackError::DimensionMismatch {
                    expected: format!("{}x{}", first.width, first.height),
                    actual: format!("{}x{}", frame.width, frame.height),
                });
            }
            if frame.data.len() != expected {
                return Err(StackError::ProcessingFailed(format!(
                    "Frame {} has invalid RGB data length",
                    frame.id
                )));
            }
            if !frame.data.iter().all(|value| value.is_finite()) {
                return Err(StackError::ProcessingFailed(format!(
                    "Frame {} contains NaN or infinity",
                    frame.id
                )));
            }
        }
        Ok(())
    }

    fn execute(
        &self,
        input: &StackInput,
        progress: &mut dyn FnMut(StackProgress),
    ) -> Result<StackOutput, StackError> {
        let start = Instant::now();
        self.validate(input)?;
        let source_kind = input.source_kind()?;
        let frames = ordered_frames(input);
        let total_frames = frames.len();
        let reference_index = total_frames / 2;
        let reference = frames[reference_index];
        let width = reference.width as usize;
        let height = reference.height as usize;
        let reference_luminance = luminance(reference);
        let mut accumulator = FocusAccumulator::new(width, height)?;
        progress(StackProgress {
            phase: StackPhase::Preparing,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Preparing Laplacian focus pyramid".to_string(),
            current_frame: 0,
            total_frames,
        });
        for (index, frame) in frames.iter().enumerate() {
            let (alignment, brightness_scale) = if input.options.align && index != reference_index {
                let registration = register(
                    &reference_luminance,
                    &luminance(frame),
                    width,
                    height,
                    &RegistrationConfig::default(),
                )
                .map_err(|error| StackError::AlignmentFailed(error.to_string()))?;
                if !registration.accepted {
                    return Err(StackError::AlignmentFailed(format!(
                        "Frame {} registration confidence {:.3} is too low",
                        frame.id, registration.confidence
                    )));
                }
                let scale = registration.brightness_offset.exp().clamp(0.01, 100.0);
                (registration.alignment, scale)
            } else {
                (Alignment::identity(), 1.0)
            };
            accumulator.add(index, &frame.data, alignment, brightness_scale)?;
            let phase = if input.options.align && index != reference_index {
                StackPhase::Aligning
            } else {
                StackPhase::Merging
            };
            progress(StackProgress {
                phase,
                phase_progress: (index + 1) as f32 / total_frames as f32,
                overall_progress: 0.1 + 0.8 * (index + 1) as f32 / total_frames as f32,
                message: format!("Fusing focus frame {} of {}", index + 1, total_frames),
                current_frame: index + 1,
                total_frames,
            });
        }
        let fusion = accumulator.finish()?;
        let threshold = input
            .options
            .focus_saliency_threshold
            .unwrap_or(self.saliency_threshold)
            .clamp(0.0, 1.0);
        let mut zone_counts = vec![0u32; total_frames];
        for (&owner, &confidence) in fusion.owners.iter().zip(&fusion.confidence) {
            if confidence >= threshold {
                zone_counts[(owner as usize).min(total_frames - 1)] += 1;
            }
        }
        let minimum_zone_pixels = (width * height / 100).max(1) as u32;
        let active_zones = zone_counts
            .iter()
            .filter(|&&count| count >= minimum_zone_pixels)
            .count() as u32;
        let depth = depth_map(&frames, width, height, &fusion);
        progress(StackProgress {
            phase: StackPhase::Complete,
            phase_progress: 1.0,
            overall_progress: 1.0,
            message: "Focus stack complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });
        Ok(StackOutput {
            data: fusion.data,
            width: reference.width,
            height: reference.height,
            kind: StackKind::Focus,
            source_kind,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                focus_zones: Some(active_zones),
                focus_depth: Some(depth),
                ..StackMetadata::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn frame_from_pixels(
        id: &str,
        width: usize,
        height: usize,
        focus_distance: f32,
        pixels: Vec<[f32; 3]>,
    ) -> StackFrame {
        StackFrame {
            id: id.to_string(),
            data: pixels.into_iter().flatten().collect(),
            width: width as u32,
            height: height as u32,
            exposure: None,
            focus_distance: Some(focus_distance),
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    fn sharp_pixels(width: usize, height: usize) -> Vec<[f32; 3]> {
        (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let value = if (x * 3 + y * 5) % 7 < 3 { 0.9 } else { 0.08 };
                    [value, value * 0.8, value * 0.6]
                })
            })
            .collect()
    }

    fn blur(pixels: &[[f32; 3]], width: usize, height: usize) -> Vec<[f32; 3]> {
        let mut result = vec![[0.0; 3]; pixels.len()];
        for y in 0..height {
            for x in 0..width {
                for dy in -2isize..=2 {
                    for dx in -2isize..=2 {
                        let sx = (x as isize + dx).clamp(0, width as isize - 1) as usize;
                        let sy = (y as isize + dy).clamp(0, height as isize - 1) as usize;
                        for c in 0..3 {
                            result[y * width + x][c] += pixels[sy * width + sx][c] / 25.0;
                        }
                    }
                }
            }
        }
        result
    }

    fn flatten(pixels: &[[f32; 3]]) -> Vec<f32> {
        pixels.iter().flatten().copied().collect()
    }

    fn energy(pixels: &[f32], width: usize, x_range: std::ops::Range<usize>) -> f32 {
        let mut total = 0.0;
        let mut count = 0;
        for y in 3..61 {
            for x in x_range.clone() {
                let index = (y * width + x) * 3;
                let right = (y * width + x + 1) * 3;
                total += (pixels[index] - pixels[right]).abs();
                count += 1;
            }
        }
        total / count.max(1) as f32
    }

    fn average_region(
        values: &[f32],
        width: usize,
        height: usize,
        x_range: std::ops::Range<usize>,
    ) -> f32 {
        let mut sum = 0.0;
        let mut count = 0;
        for y in 0..height {
            for x in x_range.clone() {
                sum += values[y * width + x];
                count += 1;
            }
        }
        sum / count.max(1) as f32
    }

    fn input(frames: Vec<StackFrame>, align: bool) -> StackInput {
        StackInput {
            frames,
            options: StackOptions {
                align,
                ..StackOptions::default()
            },
        }
    }

    #[test]
    fn focus_kind_and_default_options() {
        let stack = FocusStack::new();
        assert_eq!(stack.kind(), StackKind::Focus);
        assert!(stack.default_options().align);
        assert!(!stack.default_options().deghost);
    }

    #[test]
    fn validates_dimensions_and_finite_data() {
        let stack = FocusStack::new();
        let pixels = sharp_pixels(32, 32);
        let mut frames = vec![
            frame_from_pixels("a", 32, 32, 0.5, pixels.clone()),
            frame_from_pixels("b", 32, 32, 1.0, pixels),
        ];
        frames[1].width = 16;
        assert!(matches!(
            stack.validate(&input(frames.clone(), false)),
            Err(StackError::DimensionMismatch { .. })
        ));
        frames[1].width = 32;
        frames[1].data[0] = f32::NAN;
        assert!(stack.validate(&input(frames, false)).is_err());
    }

    #[test]
    fn fuses_sharp_foreground_and_background_regions() {
        let width = 64;
        let height = 64;
        let sharp = sharp_pixels(width, height);
        let blurred = blur(&sharp, width, height);
        let mut near = blurred.clone();
        let mut far = sharp.clone();
        for y in 0..height {
            for x in 0..width {
                let index = y * width + x;
                if x < width / 2 {
                    near[index] = sharp[index];
                    far[index] = blurred[index];
                }
            }
        }
        let output = FocusStack::new()
            .execute(
                &input(
                    vec![
                        frame_from_pixels("near", width, height, 0.5, near),
                        frame_from_pixels("far", width, height, 2.0, far),
                    ],
                    false,
                ),
                &mut |_| {},
            )
            .unwrap();
        assert_eq!(output.data.len(), width * height * 3);
        assert!(output.data.iter().all(|value| value.is_finite()));
        assert!(energy(&output.data, width, 4..28) > energy(&flatten(&blurred), width, 4..28));
        assert!(energy(&output.data, width, 36..60) > energy(&flatten(&blurred), width, 36..60));
        let depth = output.metadata.focus_depth.unwrap();
        assert_eq!(depth.values.len(), width * height);
        assert_eq!(depth.confidence.len(), width * height);
        assert!(depth.values.iter().all(|value| (0.0..=1.0).contains(value)));
        assert!(
            average_region(&depth.values, width, height, 4..28)
                < average_region(&depth.values, width, height, 36..60)
        );
        assert!(output.metadata.focus_zones.unwrap() > 0);
    }

    #[test]
    fn rejects_a_blurred_frame_in_favor_of_sharp_detail() {
        let width = 64;
        let height = 64;
        let sharp = sharp_pixels(width, height);
        let blurred = blur(&sharp, width, height);
        let output = FocusStack::new()
            .execute(
                &input(
                    vec![
                        frame_from_pixels("sharp", width, height, 0.5, sharp.clone()),
                        frame_from_pixels("blurred", width, height, 1.0, blurred.clone()),
                    ],
                    false,
                ),
                &mut |_| {},
            )
            .unwrap();
        let sharp_energy = energy(&flatten(&sharp), width, 4..60);
        let blurred_energy = energy(&flatten(&blurred), width, 4..60);
        let output_energy = energy(&output.data, width, 4..60);
        assert!(output_energy > blurred_energy);
        assert!((output_energy - sharp_energy).abs() < sharp_energy * 0.5);
    }

    #[test]
    fn aligns_a_translated_frame_before_fusion() {
        let width = 64;
        let height = 64;
        let reference = sharp_pixels(width, height);
        let mut shifted = vec![[0.0; 3]; width * height];
        for y in 0..height {
            for x in 0..width {
                if x >= 3 && y >= 2 {
                    shifted[y * width + x] = reference[(y - 2) * width + x - 3];
                }
            }
        }
        let output = FocusStack::new()
            .execute(
                &input(
                    vec![
                        frame_from_pixels("reference", width, height, 0.5, reference),
                        frame_from_pixels("shifted", width, height, 1.0, shifted),
                    ],
                    true,
                ),
                &mut |_| {},
            )
            .unwrap();
        assert!(output.data.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn fuses_five_focus_planes_and_reports_depth() {
        let width = 64;
        let height = 64;
        let sharp = sharp_pixels(width, height);
        let blurred = blur(&sharp, width, height);
        let frames = (0..5)
            .map(|band| {
                let mut pixels = blurred.clone();
                for y in 0..height {
                    for x in 0..width {
                        if x * 5 / width == band {
                            pixels[y * width + x] = sharp[y * width + x];
                        }
                    }
                }
                frame_from_pixels(
                    &format!("focus-{band}"),
                    width,
                    height,
                    0.5 + band as f32 * 0.5,
                    pixels,
                )
            })
            .collect();
        let output = FocusStack::new()
            .execute(&input(frames, false), &mut |_| {})
            .unwrap();
        assert_eq!(output.frame_count, 5);
        assert!(output.data.iter().all(|value| value.is_finite()));
        let depth = output.metadata.focus_depth.unwrap();
        assert_eq!(depth.values.len(), width * height);
        assert!(depth.values.iter().any(|&value| value > 0.0));
        assert!(depth.values.iter().any(|&value| value < 1.0));
    }

    #[test]
    fn reconstruction_stays_inside_measured_encoded_luminance_range() {
        let width = 64;
        let height = 64;
        let sharp = sharp_pixels(width, height);
        let blurred = blur(&sharp, width, height);
        let output = FocusStack::new()
            .execute(
                &input(
                    vec![
                        frame_from_pixels("sharp", width, height, 0.5, sharp.clone()),
                        frame_from_pixels("blurred", width, height, 1.0, blurred.clone()),
                    ],
                    false,
                ),
                &mut |_| {},
            )
            .unwrap();
        let sharp = flatten(&sharp);
        let blurred = flatten(&blurred);
        for pixel in 0..width * height {
            let index = pixel * 3;
            let source = [
                sharp[index..index + 3].try_into().unwrap(),
                blurred[index..index + 3].try_into().unwrap(),
            ]
            .map(|rgb: [f32; 3]| encoded_luminance(rgb.map(f32::cbrt)));
            let result_rgb: [f32; 3] = output.data[index..index + 3].try_into().unwrap();
            let result = encoded_luminance(result_rgb.map(f32::cbrt));
            let low = source[0].min(source[1]);
            let high = source[0].max(source[1]);
            assert!(result >= low - 1e-4 && result <= high + 1e-4);
        }
    }

    #[test]
    fn rejects_invalid_rgb_lengths() {
        let mut frame = frame_from_pixels("bad", 32, 32, 0.5, sharp_pixels(32, 32));
        frame.data.pop();
        let other = frame_from_pixels("other", 32, 32, 1.0, sharp_pixels(32, 32));
        assert!(FocusStack::new()
            .execute(&input(vec![frame, other], false), &mut |_| {})
            .is_err());
    }
}
