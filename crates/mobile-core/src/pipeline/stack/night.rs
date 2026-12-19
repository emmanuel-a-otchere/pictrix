//! Night mode temporal stacking operation.
//!
//! **NEW module** — not present in CalibRaw desktop. Combines multiple
//! short-exposure frames taken in low light to produce a clean, bright
//! image with reduced noise and suppressed star trails.

use super::{
    GhostArea, StackError, StackInput, StackKind, StackMetadata, StackOperation, StackOutput,
    StackPhase, StackProgress,
};
use std::time::Instant;

/// Night mode stacking operation.
///
/// Combines multiple short exposures in low light. Uses temporal
/// median/mean combining with motion rejection to reduce noise while
/// suppressing star trails and hot pixels.
pub struct NightStack {
    /// Enable star trail suppression.
    star_suppression: bool,
    /// Noise reduction strength (0.0 - 1.0).
    noise_reduction: f32,
}

impl NightStack {
    pub fn new() -> Self {
        Self {
            star_suppression: true,
            noise_reduction: 0.5,
        }
    }

    pub fn with_star_suppression(mut self, enabled: bool) -> Self {
        self.star_suppression = enabled;
        self
    }

    pub fn with_noise_reduction(mut self, strength: f32) -> Self {
        self.noise_reduction = strength.clamp(0.0, 1.0);
        self
    }

    /// Detect hot pixels by finding pixels that are consistently much
    /// brighter than their neighbors across all frames.
    fn detect_hot_pixels(input: &StackInput, width: usize, height: usize) -> Vec<bool> {
        let mut hot = vec![false; width * height];
        let threshold = 0.8;

        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let idx = y * width + x;
                let mut bright_count = 0;

                for frame in &input.frames {
                    let center = frame.data[idx * 3];
                    let mut neighbor_sum = 0.0f32;
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let nx = (x as i32 + dx) as usize;
                        let ny = (y as i32 + dy) as usize;
                        let nidx = ny * width + nx;
                        neighbor_sum += frame.data[nidx * 3];
                    }
                    let neighbor_avg = neighbor_sum / 4.0;
                    if center > threshold && center > neighbor_avg * 3.0 {
                        bright_count += 1;
                    }
                }

                // Hot if bright in majority of frames
                if bright_count > input.frames.len() / 2 {
                    hot[idx] = true;
                }
            }
        }

        hot
    }
}

impl Default for NightStack {
    fn default() -> Self {
        Self::new()
    }
}

impl StackOperation for NightStack {
    fn kind(&self) -> StackKind {
        StackKind::Night
    }

    fn validate(&self, input: &StackInput) -> Result<(), StackError> {
        let kind = StackKind::Night;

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
        for frame in &input.frames[1..] {
            if frame.width != first.width || frame.height != first.height {
                return Err(StackError::DimensionMismatch {
                    expected: format!("{}x{}", first.width, first.height),
                    actual: format!("{}x{}", frame.width, frame.height),
                });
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

        let total_frames = input.frames.len();
        let first = &input.frames[0];
        let width = first.width as usize;
        let height = first.height as usize;
        let pixel_count = width * height;

        progress(StackProgress {
            phase: StackPhase::Preparing,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Detecting hot pixels".to_string(),
            current_frame: 0,
            total_frames,
        });

        let hot_pixels = Self::detect_hot_pixels(input, width, height);
        let hot_count = hot_pixels.iter().filter(|&&h| h).count();

        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: 0.0,
            overall_progress: 0.2,
            message: "Temporal stacking".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Temporal stacking with sigma-clipped mean for motion/star rejection
        let mut output = vec![0.0f32; pixel_count * 3];

        for i in 0..pixel_count {
            if hot_pixels[i] {
                // Replace hot pixels with neighbor median
                let x = i % width;
                let y = i / width;
                let mut neighbors = Vec::new();
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                        let nidx = ny as usize * width + nx as usize;
                        neighbors.push(input.frames[0].data[nidx * 3]);
                    }
                }
                neighbors.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let median = if neighbors.is_empty() {
                    0.0
                } else {
                    neighbors[neighbors.len() / 2]
                };
                output[i * 3] = median;
                output[i * 3 + 1] = median;
                output[i * 3 + 2] = median;
                continue;
            }

            for channel in 0..3 {
                // Collect values across frames
                let mut values: Vec<f32> = input
                    .frames
                    .iter()
                    .map(|f| f.data[i * 3 + channel])
                    .collect();

                // Sigma-clipped mean: reject outliers (star trails, motion)
                if self.star_suppression && values.len() >= 4 {
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let median = values[values.len() / 2];
                    let mad = values.iter().map(|v| (v - median).abs()).sum::<f32>()
                        / values.len() as f32;
                    let threshold = median + 3.0 * mad.max(0.01);

                    let filtered: Vec<f32> =
                        values.iter().cloned().filter(|v| *v <= threshold).collect();
                    if !filtered.is_empty() {
                        output[i * 3 + channel] =
                            filtered.iter().sum::<f32>() / filtered.len() as f32;
                        continue;
                    }
                }

                output[i * 3 + channel] = values.iter().sum::<f32>() / values.len() as f32;
            }
        }

        progress(StackProgress {
            phase: StackPhase::Refining,
            phase_progress: 0.0,
            overall_progress: 0.8,
            message: "Noise reduction".to_string(),
            current_frame: total_frames,
            total_frames,
        });

        // Simple noise reduction: blend with 3x3 box blur based on strength
        if self.noise_reduction > 0.0 {
            let mut smoothed = output.clone();
            for y in 1..height - 1 {
                for x in 1..width - 1 {
                    let idx = y * width + x;
                    for channel in 0..3 {
                        let mut sum = 0.0f32;
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let nidx = ((y as i32 + dy) as usize * width
                                    + (x as i32 + dx) as usize)
                                    * 3;
                                sum += output[nidx + channel];
                            }
                        }
                        let blur = sum / 9.0;
                        smoothed[idx * 3 + channel] = output[idx * 3 + channel]
                            * (1.0 - self.noise_reduction)
                            + blur * self.noise_reduction;
                    }
                }
            }
            output = smoothed;
        }

        progress(StackProgress {
            phase: StackPhase::Complete,
            phase_progress: 1.0,
            overall_progress: 1.0,
            message: format!("Night stack complete ({} hot pixels corrected)", hot_count),
            current_frame: total_frames,
            total_frames,
        });

        // Estimate noise reduction factor from frame count
        let noise_factor = (total_frames as f32).sqrt();

        Ok(StackOutput {
            data: output,
            width: first.width,
            height: first.height,
            kind: StackKind::Night,
            source_kind,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                night_noise_reduction: Some(noise_factor),
                ghost_areas: Vec::<GhostArea>::new(),
                ..StackMetadata::default()
            },
        })
    }

    fn default_options(&self) -> super::StackOptions {
        super::StackOptions {
            align: true,
            deghost: true,
            denoise: true,
            quality: 1,
            night_star_suppression: self.star_suppression,
            ..super::StackOptions::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn make_frame(id: &str, width: u32, height: u32, base: f32) -> StackFrame {
        StackFrame {
            id: id.to_string(),
            data: vec![base; (width * height * 3) as usize],
            width,
            height,
            exposure: None,
            focus_distance: None,
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn test_night_kind() {
        let stack = NightStack::new();
        assert_eq!(stack.kind(), StackKind::Night);
    }

    #[test]
    fn test_night_validate() {
        let stack = NightStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 32, 32, 0.1),
                make_frame("b", 32, 32, 0.12),
                make_frame("c", 32, 32, 0.11),
            ],
            options: StackOptions::default(),
        };
        assert!(stack.validate(&input).is_ok());
    }

    #[test]
    fn test_night_execute() {
        let stack = NightStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 16, 16, 0.1),
                make_frame("b", 16, 16, 0.12),
                make_frame("c", 16, 16, 0.11),
                make_frame("d", 16, 16, 0.09),
            ],
            options: StackOptions::default(),
        };

        let result = stack.execute(&input, &mut |_| {});
        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.kind, StackKind::Night);
        assert_eq!(output.frame_count, 4);
        // Noise reduction factor should be sqrt(4) = 2.0
        assert!((output.metadata.night_noise_reduction.unwrap() - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_night_default_options() {
        let stack = NightStack::new();
        let options = stack.default_options();
        assert!(options.align);
        assert!(options.deghost);
        assert!(options.denoise);
        assert!(options.night_star_suppression);
    }

    #[test]
    fn test_night_hot_pixel_detection() {
        let stack = NightStack::new();
        let width = 16u32;
        let height = 16u32;

        // Create frames with a hot pixel at (8, 8)
        let mut frames = Vec::new();
        for i in 0..4 {
            let mut data = vec![0.1f32; (width * height * 3) as usize];
            let hot_idx = (8 * width as usize + 8) * 3;
            data[hot_idx] = 1.0;
            data[hot_idx + 1] = 1.0;
            data[hot_idx + 2] = 1.0;
            frames.push(StackFrame {
                id: format!("frame{}", i),
                data,
                width,
                height,
                exposure: None,
                focus_distance: None,
                source_kind: crate::raster::RasterSourceKind::Rendered,
                timestamp_ms: i as u64,
            });
        }

        let input = StackInput {
            frames,
            options: StackOptions::default(),
        };

        let result = stack.execute(&input, &mut |_| {});
        assert!(result.is_ok());
    }
}
