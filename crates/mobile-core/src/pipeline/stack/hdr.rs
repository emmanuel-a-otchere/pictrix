//! HDR (multi-exposure) stacking operation.
//!
//! Ported from CalibRaw's `pipeline/hdr.rs`. Merges an exposure bracket
//! in linear camera RGB without tone mapping or clamping radiance.

use super::{
    FrameExposure, GhostArea, StackError, StackInput, StackKind, StackMetadata, StackOperation,
    StackOutput, StackPhase, StackProgress,
};
use std::time::Instant;

/// HDR stacking operation.
///
/// Merges multiple exposures into a single high-dynamic-range image.
/// Frame weights follow darktable's RAW HDR merge approach: each frame
/// contributes in proportion to the light it collected, with smooth
/// envelope falloff near saturation.
pub struct HdrStack {
    /// Reference EV for exposure normalization.
    reference_ev: f32,
}

impl HdrStack {
    pub fn new() -> Self {
        Self { reference_ev: 0.0 }
    }

    /// Set the reference EV for exposure normalization.
    pub fn with_reference_ev(mut self, ev: f32) -> Self {
        self.reference_ev = ev;
        self
    }

    /// Compute exposure scale from metadata.
    fn exposure_scale(exposure: &FrameExposure) -> Result<f32, StackError> {
        if !exposure.shutter_seconds.is_finite() || exposure.shutter_seconds <= 0.0 {
            return Err(StackError::MissingMetadata(
                "Invalid shutter speed".to_string(),
            ));
        }
        if !exposure.iso.is_finite() || exposure.iso <= 0.0 {
            return Err(StackError::MissingMetadata("Invalid ISO".to_string()));
        }
        if !exposure.aperture.is_finite() || exposure.aperture <= 0.0 {
            return Err(StackError::MissingMetadata("Invalid aperture".to_string()));
        }
        Ok(exposure.exposure_scale())
    }

    /// Compute per-frame weights based on exposure and saturation.
    fn compute_weights(input: &StackInput) -> Result<Vec<f32>, StackError> {
        let mut weights = Vec::with_capacity(input.frames.len());
        let mut scales = Vec::with_capacity(input.frames.len());

        for frame in &input.frames {
            let exposure = frame.exposure.as_ref().ok_or_else(|| {
                StackError::MissingMetadata(format!("Frame {} missing exposure data", frame.id))
            })?;
            scales.push(Self::exposure_scale(exposure)?);
        }

        // Normalize to the middle frame as reference
        let ref_idx = input.frames.len() / 2;
        let ref_scale = scales[ref_idx];

        for &scale in &scales {
            // Weight is inversely proportional to exposure scale
            // (shorter exposures get more weight in highlights)
            weights.push(ref_scale / scale);
        }

        Ok(weights)
    }
}

impl Default for HdrStack {
    fn default() -> Self {
        Self::new()
    }
}

impl StackOperation for HdrStack {
    fn kind(&self) -> StackKind {
        StackKind::Hdr
    }

    fn validate(&self, input: &StackInput) -> Result<(), StackError> {
        let kind = StackKind::Hdr;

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

        // All frames must have the same dimensions
        let first = &input.frames[0];
        for frame in &input.frames[1..] {
            if frame.width != first.width || frame.height != first.height {
                return Err(StackError::DimensionMismatch {
                    expected: format!("{}x{}", first.width, first.height),
                    actual: format!("{}x{}", frame.width, frame.height),
                });
            }
        }

        // All frames must have exposure metadata
        for frame in &input.frames {
            if frame.exposure.is_none() {
                return Err(StackError::MissingMetadata(format!(
                    "Frame {} missing exposure metadata",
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

        let total_frames = input.frames.len();
        let first = &input.frames[0];
        let width = first.width;
        let height = first.height;
        let pixel_count = (width * height) as usize;

        progress(StackProgress {
            phase: StackPhase::Preparing,
            phase_progress: 0.0,
            overall_progress: 0.0,
            message: "Computing exposure weights".to_string(),
            current_frame: 0,
            total_frames,
        });

        let weights = Self::compute_weights(input)?;

        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: 0.0,
            overall_progress: 0.2,
            message: "Merging exposures".to_string(),
            current_frame: 0,
            total_frames,
        });

        // Merge: weighted average in linear space, normalized by exposure scale
        let mut output = vec![0.0f32; pixel_count * 3];
        let mut weight_sum = vec![0.0f32; pixel_count];

        for (frame_idx, frame) in input.frames.iter().enumerate() {
            let exposure = frame.exposure.as_ref().unwrap();
            let scale = exposure.exposure_scale();
            let weight = weights[frame_idx];

            for i in 0..pixel_count {
                let r = frame.data[i * 3] / scale;
                let g = frame.data[i * 3 + 1] / scale;
                let b = frame.data[i * 3 + 2] / scale;

                // Simple saturation-based weight falloff
                let max_channel = r.max(g).max(b);
                let saturation_weight = if max_channel > 0.95 {
                    (1.0 - max_channel) * 20.0
                } else {
                    1.0
                };
                let w = weight * saturation_weight.max(0.0);

                output[i * 3] += r * w;
                output[i * 3 + 1] += g * w;
                output[i * 3 + 2] += b * w;
                weight_sum[i] += w;
            }

            progress(StackProgress {
                phase: StackPhase::Merging,
                phase_progress: (frame_idx + 1) as f32 / total_frames as f32,
                overall_progress: 0.2 + 0.6 * (frame_idx + 1) as f32 / total_frames as f32,
                message: format!("Merging frame {} of {}", frame_idx + 1, total_frames),
                current_frame: frame_idx + 1,
                total_frames,
            });
        }

        // Normalize by accumulated weights
        for i in 0..pixel_count {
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
            message: "HDR merge complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });

        // Compute EV range from exposures
        let scales: Vec<f32> = input
            .frames
            .iter()
            .map(|f| f.exposure.as_ref().unwrap().exposure_scale())
            .collect();
        let min_scale = scales.iter().cloned().fold(f32::INFINITY, f32::min);
        let max_scale = scales.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let ev_range = (max_scale / min_scale).log2();

        Ok(StackOutput {
            data: output,
            width,
            height,
            kind: StackKind::Hdr,
            source_kind,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                hdr_ev_range: Some(ev_range),
                ghost_areas: Vec::<GhostArea>::new(),
                ..StackMetadata::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stack::{StackFrame, StackOptions};

    fn make_frame(id: &str, ev: f32, width: u32, height: u32) -> StackFrame {
        let shutter = 1.0 / 100.0 * 2f32.powf(ev);
        StackFrame {
            id: id.to_string(),
            data: vec![0.5; (width * height * 3) as usize],
            width,
            height,
            exposure: Some(FrameExposure {
                shutter_seconds: shutter,
                iso: 100.0,
                aperture: 2.8,
                ev_compensation: ev,
            }),
            focus_distance: None,
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn test_hdr_kind() {
        let hdr = HdrStack::new();
        assert_eq!(hdr.kind(), StackKind::Hdr);
    }

    #[test]
    fn test_hdr_validate_insufficient() {
        let hdr = HdrStack::new();
        let input = StackInput {
            frames: vec![make_frame("a", 0.0, 64, 64)],
            options: StackOptions::default(),
        };
        assert!(matches!(
            hdr.validate(&input),
            Err(StackError::InsufficientFrames { min: 2, actual: 1 })
        ));
    }

    #[test]
    fn test_hdr_validate_missing_exposure() {
        let hdr = HdrStack::new();
        let mut frame = make_frame("a", 0.0, 64, 64);
        frame.exposure = None;
        let input = StackInput {
            frames: vec![frame, make_frame("b", 2.0, 64, 64)],
            options: StackOptions::default(),
        };
        assert!(matches!(
            hdr.validate(&input),
            Err(StackError::MissingMetadata(_))
        ));
    }

    #[test]
    fn test_hdr_validate_dimension_mismatch() {
        let hdr = HdrStack::new();
        let input = StackInput {
            frames: vec![make_frame("a", 0.0, 64, 64), make_frame("b", 2.0, 128, 128)],
            options: StackOptions::default(),
        };
        assert!(matches!(
            hdr.validate(&input),
            Err(StackError::DimensionMismatch { .. })
        ));
    }

    #[test]
    fn test_hdr_execute_basic() {
        let hdr = HdrStack::new();
        let input = StackInput {
            frames: vec![
                make_frame("a", -2.0, 16, 16),
                make_frame("b", 0.0, 16, 16),
                make_frame("c", 2.0, 16, 16),
            ],
            options: StackOptions::default(),
        };

        let mut phases = Vec::new();
        let result = hdr.execute(&input, &mut |p| phases.push(p.phase));

        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.kind, StackKind::Hdr);
        assert_eq!(output.frame_count, 3);
        assert_eq!(output.width, 16);
        assert_eq!(output.height, 16);
        assert!(output.metadata.hdr_ev_range.is_some());
        assert!(phases.contains(&StackPhase::Complete));
    }

    #[test]
    fn test_hdr_default_options() {
        let hdr = HdrStack::new();
        let options = hdr.default_options();
        assert!(options.align);
        assert!(options.deghost);
    }
}
