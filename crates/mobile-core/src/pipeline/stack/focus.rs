//! Focus stacking operation.
//!
//! Ported from CalibRaw's `pipeline/focus_stack.rs`. Combines multiple
//! frames at different focus distances into a single all-in-focus image
//! using a Laplacian pyramid approach.

use super::{
    StackError, StackInput, StackKind, StackMetadata, StackOperation, StackOutput, StackPhase,
    StackProgress,
};
use std::time::Instant;

/// Focus stacking operation.
///
/// Combines frames at different focus distances using saliency-based
/// blending. Each pixel takes the sharpest contribution across all frames.
pub struct FocusStack {
    /// Saliency threshold for in-focus detection (0.0 - 1.0).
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

    /// Compute a simple saliency map using local variance (Laplacian-like).
    fn compute_saliency(data: &[f32], width: usize, height: usize) -> Vec<f32> {
        let mut saliency = vec![0.0f32; width * height];

        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let idx = y * width + x;
                let center = data[idx * 3] + data[idx * 3 + 1] + data[idx * 3 + 2];

                // Laplacian approximation using 4-neighbors
                let mut laplacian = 0.0f32;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = (x as i32 + dx) as usize;
                    let ny = (y as i32 + dy) as usize;
                    let nidx = ny * width + nx;
                    let neighbor = data[nidx * 3] + data[nidx * 3 + 1] + data[nidx * 3 + 2];
                    laplacian += (center - neighbor).abs();
                }
                saliency[idx] = laplacian / 4.0;
            }
        }

        saliency
    }
}

impl Default for FocusStack {
    fn default() -> Self {
        Self::new()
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

        let total_frames = input.frames.len();
        let first = &input.frames[0];
        let width = first.width as usize;
        let height = first.height as usize;
        let pixel_count = width * height;

        progress(StackProgress {
            phase: StackPhase::Preparing,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Computing saliency maps".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Compute saliency for each frame
        let mut saliency_maps: Vec<Vec<f32>> = Vec::with_capacity(total_frames);
        for (i, frame) in input.frames.iter().enumerate() {
            saliency_maps.push(Self::compute_saliency(&frame.data, width, height));
            progress(StackProgress {
                phase: StackPhase::Preparing,
                phase_progress: (i + 1) as f32 / total_frames as f32,
                overall_progress: 0.3 * (i + 1) as f32 / total_frames as f32,
                message: format!("Saliency map {} of {}", i + 1, total_frames),
                current_frame: i + 1,
                total_frames,
            });
        }

        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: 0.0,
            overall_progress: 0.3,
            message: "Blending focus stacks".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Blend: each pixel takes the frame with highest saliency
        let mut output = vec![0.0f32; pixel_count * 3];
        let mut best_saliency = vec![0.0f32; pixel_count];
        let mut focus_zone_count = vec![0u32; total_frames];

        for i in 0..pixel_count {
            for (frame_idx, frame) in input.frames.iter().enumerate() {
                let s = saliency_maps[frame_idx][i];
                if s > best_saliency[i] {
                    best_saliency[i] = s;
                    output[i * 3] = frame.data[i * 3];
                    output[i * 3 + 1] = frame.data[i * 3 + 1];
                    output[i * 3 + 2] = frame.data[i * 3 + 2];
                }
            }
        }

        // Count focus zones (frames that contributed significantly)
        for i in 0..pixel_count {
            for (frame_idx, _) in input.frames.iter().enumerate() {
                if saliency_maps[frame_idx][i] >= best_saliency[i] * 0.9 {
                    focus_zone_count[frame_idx] += 1;
                }
            }
        }

        let active_zones = focus_zone_count
            .iter()
            .filter(|&&c| c > (pixel_count / 100) as u32)
            .count() as u32;

        progress(StackProgress {
            phase: StackPhase::Complete,
            phase_progress: 1.0,
            overall_progress: 1.0,
            message: "Focus stack complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });

        Ok(StackOutput {
            data: output,
            width: first.width,
            height: first.height,
            kind: StackKind::Focus,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                focus_zones: Some(active_zones),
                ..StackMetadata::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn make_frame(
        id: &str,
        focus_distance: f32,
        width: u32,
        height: u32,
        sharp: bool,
    ) -> StackFrame {
        let mut data = vec![0.3f32; (width * height * 3) as usize];
        if sharp {
            // Add high-frequency detail (sharp edges)
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let idx = (y * width as usize + x) * 3;
                    let val = if (x + y) % 2 == 0 { 0.8 } else { 0.1 };
                    data[idx] = val;
                    data[idx + 1] = val;
                    data[idx + 2] = val;
                }
            }
        }
        StackFrame {
            id: id.to_string(),
            data,
            width,
            height,
            exposure: None,
            focus_distance: Some(focus_distance),
            timestamp_ms: 0,
        }
    }

    #[test]
    fn test_focus_kind() {
        let stack = FocusStack::new();
        assert_eq!(stack.kind(), StackKind::Focus);
    }

    #[test]
    fn test_focus_validate() {
        let stack = FocusStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 0.5, 32, 32, true),
                make_frame("b", 1.0, 32, 32, false),
                make_frame("c", 2.0, 32, 32, true),
            ],
            options: StackOptions::default(),
        };
        assert!(stack.validate(&input).is_ok());
    }

    #[test]
    fn test_focus_execute() {
        let stack = FocusStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", 0.5, 32, 32, true),
                make_frame("b", 1.0, 32, 32, false),
                make_frame("c", 2.0, 32, 32, true),
            ],
            options: StackOptions::default(),
        };

        let result = stack.execute(&input, &mut |_| {});
        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.kind, StackKind::Focus);
        assert_eq!(output.frame_count, 3);
        assert!(output.metadata.focus_zones.is_some());
    }

    #[test]
    fn test_focus_default_options() {
        let stack = FocusStack::new();
        let options = stack.default_options();
        assert!(options.align);
        assert!(!options.deghost); // Focus doesn't support deghosting
    }
}
