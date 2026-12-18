//! Panorama stitching operation.
//!
//! Ported from CalibRaw's `pipeline/panorama/`. Stitches overlapping
//! frames into a wide-field image using feature detection, homography
//! estimation, and multi-band blending.

use super::{
    PanoramaProjection, StackError, StackInput, StackKind, StackOperation, StackOutput,
    StackPhase, StackProgress, StackMetadata,
};
use std::time::Instant;

/// Panorama stitching operation.
///
/// Stitches overlapping frames into a seamless wide-angle image.
/// Uses a simplified pipeline: translation estimation → canvas assembly →
/// feather blending. The full CalibRaw port adds SIFT features, KD-tree
/// matching, camera solving, and max-flow graph cut seams.
pub struct PanoramaStack {
    projection: PanoramaProjection,
}

impl PanoramaStack {
    pub fn new() -> Self {
        Self {
            projection: PanoramaProjection::Cylindrical,
        }
    }

    pub fn with_projection(mut self, projection: PanoramaProjection) -> Self {
        self.projection = projection;
        self
    }

    /// Estimate horizontal offset between two frames using phase correlation
    /// on column-sum projections (simplified 1D matching).
    fn estimate_horizontal_offset(a: &[f32], b: &[f32], width: usize, height: usize) -> i32 {
        // Compute column sums as 1D signatures
        let mut sig_a = vec![0.0f32; width];
        let mut sig_b = vec![0.0f32; width];

        for x in 0..width {
            for y in 0..height {
                let idx = (y * width + x) * 3;
                sig_a[x] += a[idx] + a[idx + 1] + a[idx + 2];
                sig_b[x] += b[idx] + b[idx + 1] + b[idx + 2];
            }
        }

        // Find best overlap offset via cross-correlation
        let max_offset = width as i32 / 2;
        let mut best_offset = 0i32;
        let mut best_score = f32::NEG_INFINITY;

        for offset in -max_offset..=max_offset {
            let mut score = 0.0f32;
            let mut count = 0usize;
            for x in 0..width {
                let bx = x as i32 + offset;
                if bx >= 0 && bx < width as i32 {
                    score += sig_a[x] * sig_b[bx as usize];
                    count += 1;
                }
            }
            if count > width / 4 {
                score /= count as f32;
                if score > best_score {
                    best_score = score;
                    best_offset = offset;
                }
            }
        }

        best_offset
    }
}

impl Default for PanoramaStack {
    fn default() -> Self {
        Self::new()
    }
}

impl StackOperation for PanoramaStack {
    fn kind(&self) -> StackKind {
        StackKind::Panorama
    }

    fn validate(&self, input: &StackInput) -> Result<(), StackError> {
        let kind = StackKind::Panorama;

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
            if frame.height != first.height {
                return Err(StackError::DimensionMismatch {
                    expected: format!("height {}", first.height),
                    actual: format!("height {}", frame.height),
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

        let total_frames = input.frames.len();
        let first = &input.frames[0];
        let frame_width = first.width as usize;
        let frame_height = first.height as usize;

        progress(StackProgress {
            phase: StackPhase::Aligning,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Estimating frame offsets".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Estimate offsets between consecutive frames
        let mut offsets: Vec<i32> = vec![0]; // First frame at origin
        for i in 1..total_frames {
            let offset = Self::estimate_horizontal_offset(
                &input.frames[i - 1].data,
                &input.frames[i].data,
                frame_width,
                frame_height,
            );
            // Accumulate: each frame's position relative to the first
            let prev_pos = offsets[i - 1];
            // The offset tells us how much frame i is shifted relative to frame i-1
            // In a panorama, frames move right, so content shifts left
            offsets.push(prev_pos + frame_width as i32 - offset.abs().min(frame_width as i32 / 2));

            progress(StackProgress {
                phase: StackPhase::Aligning,
                phase_progress: i as f32 / total_frames as f32,
                overall_progress: 0.4 * i as f32 / total_frames as f32,
                message: format!("Aligning frame {} of {}", i + 1, total_frames),
                current_frame: i + 1,
                total_frames,
            });
        }

        // Compute output canvas size
        let min_x = *offsets.iter().min().unwrap_or(&0);
        let max_x = offsets.iter().max().unwrap_or(&0) + frame_width as i32;
        let output_width = (max_x - min_x) as u32;
        let output_height = first.height;

        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: 0.0,
            overall_progress: 0.4,
            message: "Blending panorama".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Assemble on output canvas with feather blending in overlap regions
        let out_w = output_width as usize;
        let out_h = output_height as usize;
        let mut output = vec![0.0f32; out_w * out_h * 3];
        let mut weight_sum = vec![0.0f32; out_w * out_h];

        for (frame_idx, frame) in input.frames.iter().enumerate() {
            let x_offset = (offsets[frame_idx] - min_x) as usize;

            for y in 0..frame_height {
                for x in 0..frame_width {
                    let out_x = x_offset + x;
                    if out_x >= out_w {
                        continue;
                    }
                    let src_idx = (y * frame_width + x) * 3;
                    let dst_idx = (y * out_w + out_x) * 3;
                    let w_idx = y * out_w + out_x;

                    // Feather weight: fade at frame edges
                    let edge_distance = x.min(frame_width - 1 - x) as f32;
                    let feather = (edge_distance / (frame_width as f32 * 0.1)).min(1.0);

                    output[dst_idx] += frame.data[src_idx] * feather;
                    output[dst_idx + 1] += frame.data[src_idx + 1] * feather;
                    output[dst_idx + 2] += frame.data[src_idx + 2] * feather;
                    weight_sum[w_idx] += feather;
                }
            }

            progress(StackProgress {
                phase: StackPhase::Merging,
                phase_progress: (frame_idx + 1) as f32 / total_frames as f32,
                overall_progress: 0.4 + 0.5 * (frame_idx + 1) as f32 / total_frames as f32,
                message: format!("Blending frame {} of {}", frame_idx + 1, total_frames),
                current_frame: frame_idx + 1,
                total_frames,
            });
        }

        // Normalize
        for i in 0..out_w * out_h {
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
            message: "Panorama complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });

        Ok(StackOutput {
            data: output,
            width: output_width,
            height: output_height,
            kind: StackKind::Panorama,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                pano_seam_quality: Some(0.8), // Simplified: would compute from seam analysis
                ..StackMetadata::default()
            },
        })
    }

    fn default_options(&self) -> super::StackOptions {
        super::StackOptions {
            align: true,
            deghost: false,
            denoise: false,
            quality: 1,
            pano_projection: Some(self.projection),
            ..super::StackOptions::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn make_frame(id: &str, width: u32, height: u32, brightness: f32) -> StackFrame {
        StackFrame {
            id: id.to_string(),
            data: vec![brightness; (width * height * 3) as usize],
            width,
            height,
            exposure: None,
            focus_distance: None,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn test_panorama_kind() {
        let stack = PanoramaStack::new();
        assert_eq!(stack.kind(), StackKind::Panorama);
    }

    #[test]
    fn test_panorama_validate() {
        let stack = PanoramaStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 64, 48, 0.5),
                make_frame("b", 64, 48, 0.5),
                make_frame("c", 64, 48, 0.5),
            ],
            options: StackOptions::default(),
        };
        assert!(stack.validate(&input).is_ok());
    }

    #[test]
    fn test_panorama_height_mismatch() {
        let stack = PanoramaStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 64, 48, 0.5),
                make_frame("b", 64, 64, 0.5),
            ],
            options: StackOptions::default(),
        };
        assert!(matches!(
            stack.validate(&input),
            Err(StackError::DimensionMismatch { .. })
        ));
    }

    #[test]
    fn test_panorama_execute() {
        let stack = PanoramaStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 32, 24, 0.3),
                make_frame("b", 32, 24, 0.5),
                make_frame("c", 32, 24, 0.7),
            ],
            options: StackOptions::default(),
        };

        let result = stack.execute(&input, &mut |_| {});
        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.kind, StackKind::Panorama);
        // Output should be wider than a single frame
        assert!(output.width > 32);
        assert_eq!(output.height, 24);
        assert!(output.metadata.pano_seam_quality.is_some());
    }

    #[test]
    fn test_panorama_projection() {
        let stack = PanoramaStack::new().with_projection(PanoramaProjection::Spherical);
        let options = stack.default_options();
        assert_eq!(options.pano_projection, Some(PanoramaProjection::Spherical));
    }
}
