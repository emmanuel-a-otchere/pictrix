use super::{
    PanoramaProjection, StackError, StackInput, StackKind, StackMetadata, StackOperation,
    StackOutput, StackPhase, StackProgress,
};
use std::time::Instant;

pub struct PanoramaStack {
    projection: PanoramaProjection,
}

impl PanoramaStack {
    pub fn new() -> Self {
        Self {
            projection: PanoramaProjection::Rectilinear,
        }
    }

    pub fn with_projection(mut self, projection: PanoramaProjection) -> Self {
        self.projection = projection;
        self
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
        for frame in &input.frames {
            let expected = frame.width as usize * frame.height as usize * 3;
            if frame.width == 0 || frame.height == 0 || frame.data.len() != expected {
                return Err(StackError::ProcessingFailed(format!(
                    "Frame {} has invalid RGB dimensions",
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
        let total_frames = input.frames.len();
        let projection = input.options.pano_projection.unwrap_or(self.projection);
        let result = crate::pipeline::panorama::stitch(input, projection, progress)?;
        progress(StackProgress {
            phase: StackPhase::Complete,
            phase_progress: 1.0,
            overall_progress: 1.0,
            message: "Panorama complete".to_string(),
            current_frame: total_frames,
            total_frames,
        });
        Ok(StackOutput {
            data: result.data,
            width: result.width,
            height: result.height,
            kind: StackKind::Panorama,
            source_kind,
            frame_count: total_frames,
            elapsed_ms: start.elapsed().as_millis() as u64,
            metadata: StackMetadata {
                pano_seam_quality: Some(result.seam_quality),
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

    fn textured_source(width: usize, height: usize) -> Vec<f32> {
        let mut data = vec![0.0; width * height * 3];
        for y in 0..height {
            for x in 0..width {
                let index = (y * width + x) * 3;
                let block = ((x / 7) * 13 + (y / 5) * 17 + (x * y) % 11) % 23;
                let value = 0.08 + block as f32 / 23.0 * 0.84;
                data[index] = value;
                data[index + 1] = (value * 0.83 + (x % 3) as f32 * 0.03).min(1.0);
                data[index + 2] = (value * 0.67 + (y % 4) as f32 * 0.02).min(1.0);
            }
        }
        data
    }

    fn crop(
        source: &[f32],
        source_width: usize,
        x_offset: usize,
        width: usize,
        height: usize,
    ) -> Vec<f32> {
        let mut output = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                let index = (y * source_width + x + x_offset) * 3;
                output.extend_from_slice(&source[index..index + 3]);
            }
        }
        output
    }

    fn frame(id: &str, data: Vec<f32>, width: u32, height: u32) -> StackFrame {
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

    fn overlapping_input() -> StackInput {
        let source = textured_source(96, 64);
        StackInput {
            frames: vec![
                frame("left", crop(&source, 96, 0, 64, 64), 64, 64),
                frame("right", crop(&source, 96, 32, 64, 64), 64, 64),
            ],
            options: StackOptions {
                align: true,
                ..StackOptions::default()
            },
        }
    }

    #[test]
    fn panorama_kind_and_projection_defaults() {
        let stack = PanoramaStack::new();
        assert_eq!(stack.kind(), StackKind::Panorama);
        assert_eq!(
            stack.default_options().pano_projection,
            Some(PanoramaProjection::Rectilinear)
        );
        assert!(stack.default_options().align);
    }

    #[test]
    fn validates_rgb_buffers() {
        let stack = PanoramaStack::new();
        let mut input = overlapping_input();
        input.frames[1].data.pop();
        assert!(stack.validate(&input).is_err());
    }

    #[test]
    fn stitches_textured_overlaps_with_multiband_blending() {
        let output = PanoramaStack::new()
            .execute(&overlapping_input(), &mut |_| {})
            .unwrap();
        assert_eq!(output.kind, StackKind::Panorama);
        assert!(output.width > 64);
        assert!(output.height > 0);
        assert_eq!(
            output.data.len(),
            (output.width * output.height * 3) as usize
        );
        assert!(output.data.iter().all(|value| value.is_finite()));
        assert!(output.metadata.pano_seam_quality.unwrap() > 0.0);
        assert_eq!(
            output.source_kind,
            crate::raster::RasterSourceKind::Rendered
        );
        assert_eq!(
            output.master_samples(),
            crate::raster::MasterSamples::Integer16
        );
    }

    #[test]
    fn scene_sources_produce_float_masters_and_mixed_sources_are_rejected() {
        for source_kind in [
            crate::raster::RasterSourceKind::Raw,
            crate::raster::RasterSourceKind::SceneRaster,
        ] {
            let mut input = overlapping_input();
            for frame in &mut input.frames {
                frame.source_kind = source_kind;
            }
            let output = PanoramaStack::new().execute(&input, &mut |_| {}).unwrap();
            assert_eq!(output.source_kind, source_kind);
            assert_eq!(
                output.master_samples(),
                crate::raster::MasterSamples::Float32
            );
        }

        let mut input = overlapping_input();
        input.frames[0].source_kind = crate::raster::RasterSourceKind::Raw;
        assert!(matches!(
            PanoramaStack::new().execute(&input, &mut |_| {}),
            Err(StackError::MixedSourceKinds { .. })
        ));
    }

    #[test]
    fn rejects_frames_without_features() {
        let input = StackInput {
            frames: vec![
                frame("a", vec![0.5; 64 * 64 * 3], 64, 64),
                frame("b", vec![0.5; 64 * 64 * 3], 64, 64),
            ],
            options: StackOptions {
                align: true,
                ..StackOptions::default()
            },
        };
        assert!(PanoramaStack::new().execute(&input, &mut |_| {}).is_err());
    }

    #[test]
    fn unsupported_projection_is_an_explicit_error() {
        let stack = PanoramaStack::new().with_projection(PanoramaProjection::Spherical);
        assert_eq!(
            stack.default_options().pano_projection,
            Some(PanoramaProjection::Spherical)
        );
        assert!(stack.execute(&overlapping_input(), &mut |_| {}).is_err());
    }
}
