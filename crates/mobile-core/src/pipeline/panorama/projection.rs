use super::matching::PairMatches;
use crate::pipeline::alignment::Alignment;
use crate::pipeline::stack::{PanoramaProjection, StackError, StackFrame};

pub(crate) struct CanvasLayout {
    pub(crate) min_x: f64,
    pub(crate) min_y: f64,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) reference_to_frame: Vec<Alignment>,
}

pub(crate) fn layout(
    frames: &[StackFrame],
    pairs: &[PairMatches],
    projection: PanoramaProjection,
) -> Result<CanvasLayout, StackError> {
    if matches!(
        projection,
        PanoramaProjection::Cylindrical | PanoramaProjection::Spherical
    ) {
        return Err(StackError::ProcessingFailed(format!(
            "{:?} projection requires the camera-rotation solver, which is not implemented in this baseline",
            projection
        )));
    }
    if frames.is_empty() {
        return Err(StackError::ProcessingFailed(
            "Panorama has no frames".to_string(),
        ));
    }
    let mut frame_to_reference = vec![Alignment::identity(); frames.len()];
    for index in 1..frames.len() {
        let pair = pairs
            .iter()
            .find(|pair| pair.first == index - 1 && pair.second == index)
            .ok_or_else(|| {
                StackError::AlignmentFailed(format!(
                    "No verified transform between frames {} and {}",
                    index - 1,
                    index
                ))
            })?;
        frame_to_reference[index] =
            frame_to_reference[index - 1].compose(&pair.current_to_previous);
    }
    let mut reference_to_frame = Vec::with_capacity(frames.len());
    for transform in &frame_to_reference {
        reference_to_frame.push(transform.inverse().ok_or_else(|| {
            StackError::AlignmentFailed("Panorama transform is not invertible".to_string())
        })?);
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (frame, transform) in frames.iter().zip(&frame_to_reference) {
        let width = frame.width as usize;
        let height = frame.height as usize;
        if width == 0 || height == 0 {
            return Err(StackError::ProcessingFailed(
                "Panorama frame dimensions must be non-zero".to_string(),
            ));
        }
        for point in [
            [0.0, 0.0],
            [(width - 1) as f64, 0.0],
            [0.0, (height - 1) as f64],
            [(width - 1) as f64, (height - 1) as f64],
        ] {
            let (x, y) = transform.map_point(point[0], point[1]);
            if !x.is_finite() || !y.is_finite() {
                return Err(StackError::AlignmentFailed(
                    "Panorama transform maps a corner outside the finite plane".to_string(),
                ));
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let min_x = min_x.floor();
    let min_y = min_y.floor();
    let max_x = max_x.ceil();
    let max_y = max_y.ceil();
    let width = (max_x - min_x + 1.0).max(1.0) as usize;
    let height = (max_y - min_y + 1.0).max(1.0) as usize;
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| StackError::ProcessingFailed("Panorama dimensions overflow".to_string()))?;
    let needed = pixels.saturating_mul(3 * std::mem::size_of::<f32>());
    let available = 256 * 1024 * 1024;
    if pixels > 16_000_000 || needed > available || width > 16_384 || height > 16_384 {
        return Err(StackError::MemoryExceeded { needed, available });
    }
    Ok(CanvasLayout {
        min_x,
        min_y,
        width,
        height,
        reference_to_frame,
    })
}

pub(crate) fn sample_bilinear(frame: &StackFrame, point: [f64; 2]) -> Option<[f32; 3]> {
    let width = frame.width as usize;
    let height = frame.height as usize;
    if width == 0
        || height == 0
        || !point[0].is_finite()
        || !point[1].is_finite()
        || point[0] < 0.0
        || point[1] < 0.0
        || point[0] > (width - 1) as f64
        || point[1] > (height - 1) as f64
    {
        return None;
    }
    let x0 = point[0].floor() as usize;
    let y0 = point[1].floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let fx = (point[0] - x0 as f64) as f32;
    let fy = (point[1] - y0 as f64) as f32;
    let mut result = [0.0f32; 3];
    for (x, y, weight) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        let index = (y * width + x) * 3;
        for channel in 0..3 {
            result[channel] += frame.data[index + channel] * weight;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::panorama::matching::Correspondence;

    fn frame(id: &str) -> StackFrame {
        StackFrame {
            id: id.to_string(),
            data: vec![0.5; 64 * 32 * 3],
            width: 64,
            height: 32,
            exposure: None,
            focus_distance: None,
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn composes_adjacent_transforms_and_bounds() {
        let frames = vec![frame("a"), frame("b")];
        let pair = PairMatches {
            first: 0,
            second: 1,
            correspondences: Vec::<Correspondence>::new(),
            current_to_previous: Alignment::translation(-32.0, 0.0),
            confidence: 1.0,
            rmse: 0.0,
        };
        let layout = layout(&frames, &[pair], PanoramaProjection::Rectilinear).unwrap();
        assert_eq!(layout.width, 96);
        assert_eq!(layout.height, 32);
        assert_eq!(layout.min_x, -32.0);
    }

    #[test]
    fn rejects_unsupported_projection_instead_of_mislabeling() {
        let frames = vec![frame("a"), frame("b")];
        let pair = PairMatches {
            first: 0,
            second: 1,
            correspondences: Vec::new(),
            current_to_previous: Alignment::identity(),
            confidence: 1.0,
            rmse: 0.0,
        };
        assert!(layout(&frames, &[pair], PanoramaProjection::Spherical).is_err());
    }
}
