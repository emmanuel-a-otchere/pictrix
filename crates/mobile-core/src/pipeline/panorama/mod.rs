mod blend;
mod crop;
mod exposure;
mod features;
mod geometry;
mod matching;
mod projection;

use crate::pipeline::stack::{
    PanoramaProjection, StackError, StackInput, StackPhase, StackProgress,
};
use blend::MultiBandBlend;
use matching::PairMatches;

pub(crate) struct PanoramaResult {
    pub(crate) data: Vec<f32>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) seam_quality: f32,
}

pub(crate) fn stitch(
    input: &StackInput,
    projection: PanoramaProjection,
    progress: &mut dyn FnMut(StackProgress),
) -> Result<PanoramaResult, StackError> {
    if !input.options.align {
        return Err(StackError::AlignmentFailed(
            "Panorama stitching requires frame alignment".to_string(),
        ));
    }
    let total_frames = input.frames.len();
    progress(StackProgress {
        phase: StackPhase::Preparing,
        phase_progress: 0.0,
        overall_progress: 0.0,
        message: "Detecting panorama features".to_string(),
        current_frame: 0,
        total_frames,
    });
    let mut feature_sets = Vec::with_capacity(total_frames);
    for (index, frame) in input.frames.iter().enumerate() {
        let features = features::detect(&frame.data, frame.width as usize, frame.height as usize);
        if features.points.len() < 4 {
            return Err(StackError::ProcessingFailed(format!(
                "Frame {} has too few usable panorama features",
                frame.id
            )));
        }
        feature_sets.push(features);
        progress(StackProgress {
            phase: StackPhase::Preparing,
            phase_progress: (index + 1) as f32 / total_frames as f32,
            overall_progress: 0.2 * (index + 1) as f32 / total_frames as f32,
            message: format!(
                "Detected features in frame {} of {}",
                index + 1,
                total_frames
            ),
            current_frame: index + 1,
            total_frames,
        });
    }
    let mut pairs: Vec<PairMatches> = Vec::with_capacity(total_frames.saturating_sub(1));
    for index in 1..total_frames {
        let pair = matching::match_pair(
            index - 1,
            &feature_sets[index - 1],
            index,
            &feature_sets[index],
        )
        .ok_or_else(|| {
            StackError::AlignmentFailed(format!(
                "Could not verify panorama frames {} and {}",
                index - 1,
                index
            ))
        })?;
        pairs.push(pair);
        progress(StackProgress {
            phase: StackPhase::Aligning,
            phase_progress: index as f32 / total_frames as f32,
            overall_progress: 0.2 + 0.3 * index as f32 / total_frames as f32,
            message: format!("Verified panorama pair {} of {}", index, total_frames - 1),
            current_frame: index + 1,
            total_frames,
        });
    }
    let layout = projection::layout(&input.frames, &pairs, projection)?;
    let gains = exposure::balance(&input.frames, &pairs);
    let pixels = layout.width * layout.height;
    let mut blender = MultiBandBlend::new(layout.width, layout.height);
    for (index, frame) in input.frames.iter().enumerate() {
        let mut values = Vec::with_capacity(pixels);
        let mut coverage = Vec::with_capacity(pixels);
        let mut weights = Vec::with_capacity(pixels);
        for y in 0..layout.height {
            for x in 0..layout.width {
                let reference = [layout.min_x + x as f64, layout.min_y + y as f64];
                let source = layout.reference_to_frame[index].map_point(reference[0], reference[1]);
                if let Some(rgb) = projection::sample_bilinear(frame, [source.0, source.1]) {
                    values.push(rgb.map(|channel| (channel * gains[index]).max(0.0).cbrt()));
                    coverage.push(1.0);
                    weights.push(feather_weight(frame, source));
                } else {
                    values.push([0.0; 3]);
                    coverage.push(0.0);
                    weights.push(0.0);
                }
            }
        }
        blender.add(values, coverage, weights);
        progress(StackProgress {
            phase: StackPhase::Merging,
            phase_progress: (index + 1) as f32 / total_frames as f32,
            overall_progress: 0.5 + 0.4 * (index + 1) as f32 / total_frames as f32,
            message: format!("Blending panorama frame {} of {}", index + 1, total_frames),
            current_frame: index + 1,
            total_frames,
        });
    }
    progress(StackProgress {
        phase: StackPhase::Refining,
        phase_progress: 0.0,
        overall_progress: 0.9,
        message: "Cropping covered panorama".to_string(),
        current_frame: total_frames,
        total_frames,
    });
    let blended = blender.finish();
    let eroded = crop::erode(layout.width, layout.height, &blended.covered);
    let rectangle = crop::largest_rectangle(layout.width, layout.height, &eroded)
        .or_else(|| crop::largest_rectangle(layout.width, layout.height, &blended.covered))
        .ok_or_else(|| {
            StackError::ProcessingFailed("Panorama has no covered output rectangle".to_string())
        })?;
    let [x0, y0, x1, y1] = rectangle;
    let output_width = x1 - x0;
    let output_height = y1 - y0;
    let mut data = Vec::with_capacity(output_width * output_height * 3);
    for y in y0..y1 {
        for x in x0..x1 {
            let index = (y * layout.width + x) * 3;
            data.extend_from_slice(&blended.data[index..index + 3]);
        }
    }
    let seam_quality = if pairs.is_empty() {
        0.0
    } else {
        let confidence = pairs.iter().map(|pair| pair.confidence).sum::<f32>() / pairs.len() as f32;
        let rmse = pairs.iter().map(|pair| pair.rmse).sum::<f32>() / pairs.len() as f32;
        (confidence / (1.0 + rmse / 4.0)).clamp(0.0, 1.0)
    };
    Ok(PanoramaResult {
        data,
        width: output_width as u32,
        height: output_height as u32,
        seam_quality,
    })
}

fn feather_weight(frame: &crate::pipeline::stack::StackFrame, source: (f64, f64)) -> f32 {
    let width = frame.width as f64;
    let height = frame.height as f64;
    let edge = source
        .0
        .min(source.1)
        .min(width - 1.0 - source.0)
        .min(height - 1.0 - source.1)
        .max(0.0);
    let feather = edge / (width.min(height) * 0.1).max(1.0);
    feather.clamp(0.02, 1.0) as f32
}
