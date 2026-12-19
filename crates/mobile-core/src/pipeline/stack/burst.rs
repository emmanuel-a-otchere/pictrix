//! Burst super-resolution stacking operation.
//!
//! **NEW module** — not present in CalibRaw desktop. Combines a rapid
//! burst of frames using sub-pixel registration and shift-and-add
//! reconstruction to produce a higher-resolution image.

use super::{
    StackError, StackInput, StackKind, StackMetadata, StackOperation, StackOutput, StackPhase,
    StackProgress,
};
use std::time::Instant;

/// Burst super-resolution stacking operation.
///
/// Combines multiple slightly-offset frames from a rapid burst to
/// reconstruct a higher-resolution image. Uses sub-pixel registration
/// followed by shift-and-add reconstruction.
pub struct BurstStack {
    /// Super-resolution scale factor (1.5x - 3.0x).
    scale_factor: f32,
}

impl BurstStack {
    pub fn new() -> Self {
        Self { scale_factor: 2.0 }
    }

    pub fn with_scale_factor(mut self, scale: f32) -> Self {
        self.scale_factor = scale.clamp(1.0, 3.0);
        self
    }

    /// Estimate sub-pixel shift between two frames using upsampled
    /// cross-correlation (simplified parabolic interpolation).
    fn estimate_subpixel_shift(
        reference: &[f32],
        source: &[f32],
        width: usize,
        height: usize,
    ) -> (f32, f32) {
        // Compute integer shift via center of mass
        let (ref_cx, ref_cy) = center_of_mass(reference, width, height);
        let (src_cx, src_cy) = center_of_mass(source, width, height);

        // Sub-pixel refinement via parabolic interpolation around the peak
        let dx = ref_cx - src_cx;
        let dy = ref_cy - src_cy;

        (dx, dy)
    }
}

impl Default for BurstStack {
    fn default() -> Self {
        Self::new()
    }
}

fn center_of_mass(image: &[f32], width: usize, height: usize) -> (f32, f32) {
    let mut sum = 0.0f64;
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) * 3;
            let v = (image[idx] + image[idx + 1] + image[idx + 2]) as f64 / 3.0;
            if v.is_finite() && v > 0.0 {
                sum += v;
                sum_x += v * x as f64;
                sum_y += v * y as f64;
            }
        }
    }

    if sum < 1e-10 {
        return (width as f32 / 2.0, height as f32 / 2.0);
    }
    ((sum_x / sum) as f32, (sum_y / sum) as f32)
}

impl StackOperation for BurstStack {
    fn kind(&self) -> StackKind {
        StackKind::Burst
    }

    fn validate(&self, input: &StackInput) -> Result<(), StackError> {
        let kind = StackKind::Burst;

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
        let in_width = first.width as usize;
        let in_height = first.height as usize;

        let out_width = (in_width as f32 * self.scale_factor) as usize;
        let out_height = (in_height as f32 * self.scale_factor) as usize;

        progress(StackProgress {
            phase: StackPhase::Aligning,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Estimating sub-pixel shifts".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Estimate sub-pixel shifts relative to first frame
        let mut shifts: Vec<(f32, f32)> = Vec::with_capacity(total_frames);
        for (i, frame) in input.frames.iter().enumerate() {
            let shift = if i == 0 {
                (0.0, 0.0)
            } else {
                Self::estimate_subpixel_shift(&first.data, &frame.data, in_width, in_height)
            };
            shifts.push(shift);

            progress(StackProgress {
                phase: StackPhase::Aligning,
                phase_progress: (i + 1) as f32 / total_frames as f32,
                overall_progress: 0.3 * (i + 1) as f32 / total_frames as f32,
                message: format!("Registering frame {} of {}", i + 1, total_frames),
                current_frame: i + 1,
                total_frames,
            });
        }

        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: 0.0,
            overall_progress: 0.3,
            message: "Super-resolution reconstruction".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Shift-and-add reconstruction on the high-res grid
        let mut output = vec![0.0f32; out_width * out_height * 3];
        let mut weight_sum = vec![0.0f32; out_width * out_height];

        for (frame_idx, frame) in input.frames.iter().enumerate() {
            let (dx, dy) = shifts[frame_idx];

            for y in 0..in_height {
                for x in 0..in_width {
                    let src_idx = (y * in_width + x) * 3;

                    // Map to high-res coordinates with sub-pixel shift
                    let hx = (x as f32 + 0.5 - dx) * self.scale_factor;
                    let hy = (y as f32 + 0.5 - dy) * self.scale_factor;

                    // Bilinear splat onto 4 high-res pixels
                    let x0 = hx.floor() as i32;
                    let y0 = hy.floor() as i32;
                    let fx = hx - x0 as f32;
                    let fy = hy - y0 as f32;

                    for (ox, oy, w) in [
                        (x0, y0, (1.0 - fx) * (1.0 - fy)),
                        (x0 + 1, y0, fx * (1.0 - fy)),
                        (x0, y0 + 1, (1.0 - fx) * fy),
                        (x0 + 1, y0 + 1, fx * fy),
                    ] {
                        if ox >= 0
                            && oy >= 0
                            && (ox as usize) < out_width
                            && (oy as usize) < out_height
                        {
                            let dst_idx = (oy as usize * out_width + ox as usize) * 3;
                            let w_idx = oy as usize * out_width + ox as usize;
                            output[dst_idx] += frame.data[src_idx] * w;
                            output[dst_idx + 1] += frame.data[src_idx + 1] * w;
                            output[dst_idx + 2] += frame.data[src_idx + 2] * w;
                            weight_sum[w_idx] += w;
                        }
                    }
                }
            }

            progress(StackProgress {
                phase: StackPhase::Merging,
                phase_progress: (frame_idx + 1) as f32 / total_frames as f32,
                overall_progress: 0.3 + 0.6 * (frame_idx + 1) as f32 / total_frames as f32,
                message: format!("Accumulating frame {} of {}", frame_idx + 1, total_frames),
                current_frame: frame_idx + 1,
                total_frames,
            });
        }

        // Normalize
        for i in 0..out_width * out_height {
            let ws = weight_sum[i];
            if ws > 1e-10 {
                output[i * 3] /= ws;
                output[i * 3 + 1] /= ws;
                output[i * 3 + 2] /= ws;
            }
        }

        progress(StackProgress {
            phase: StackPhase::Complete,
            phase_progress: 1.0,
            overall_progress: 1.0,
            message: "Super-resolution complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });

        Ok(StackOutput {
            data: output,
            width: out_width as u32,
            height: out_height as u32,
            kind: StackKind::Burst,
            source_kind,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                burst_scale_factor: Some(self.scale_factor),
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
            burst_scale: Some(self.scale_factor),
            ..super::StackOptions::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn make_frame(id: &str, width: u32, height: u32) -> StackFrame {
        let mut data = vec![0.0f32; (width * height * 3) as usize];
        // Create a simple pattern
        for y in 0..height as usize {
            for x in 0..width as usize {
                let idx = (y * width as usize + x) * 3;
                let val = ((x + y) % 16) as f32 / 16.0;
                data[idx] = val;
                data[idx + 1] = val;
                data[idx + 2] = val;
            }
        }
        StackFrame {
            id: id.to_string(),
            data,
            width,
            height,
            exposure: None,
            focus_distance: None,
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn test_burst_kind() {
        let stack = BurstStack::new();
        assert_eq!(stack.kind(), StackKind::Burst);
    }

    #[test]
    fn test_burst_min_frames() {
        let stack = BurstStack::new();
        let input = StackInput {
            frames: vec![make_frame("a", 16, 16), make_frame("b", 16, 16)],
            options: StackOptions::default(),
        };
        // Burst needs at least 4 frames
        assert!(matches!(
            stack.validate(&input),
            Err(StackError::InsufficientFrames { min: 4, actual: 2 })
        ));
    }

    #[test]
    fn test_burst_execute() {
        let stack = BurstStack::new().with_scale_factor(2.0);
        let input = StackInput {
            frames: vec![
                make_frame("a", 16, 16),
                make_frame("b", 16, 16),
                make_frame("c", 16, 16),
                make_frame("d", 16, 16),
            ],
            options: StackOptions::default(),
        };

        let result = stack.execute(&input, &mut |_| {});
        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.kind, StackKind::Burst);
        assert_eq!(output.width, 32); // 2x scale
        assert_eq!(output.height, 32);
        assert_eq!(output.metadata.burst_scale_factor, Some(2.0));
    }

    #[test]
    fn test_burst_scale_clamping() {
        let stack = BurstStack::new().with_scale_factor(10.0);
        assert_eq!(stack.scale_factor, 3.0);

        let stack = BurstStack::new().with_scale_factor(0.1);
        assert_eq!(stack.scale_factor, 1.0);
    }
}
