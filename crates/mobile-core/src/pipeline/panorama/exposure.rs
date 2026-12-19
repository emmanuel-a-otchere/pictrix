use super::matching::PairMatches;
use crate::pipeline::stack::StackFrame;

pub(crate) fn balance(frames: &[StackFrame], pairs: &[PairMatches]) -> Vec<f32> {
    let mut log_gains = vec![0.0f64; frames.len()];
    for pair in pairs {
        if pair.first >= frames.len() || pair.second >= frames.len() {
            continue;
        }
        let mut ratios = Vec::new();
        for correspondence in &pair.correspondences {
            let first = sample_luminance(&frames[pair.first], correspondence.first);
            let second = sample_luminance(&frames[pair.second], correspondence.second);
            if first > 1e-6 && second > 1e-6 && first.is_finite() && second.is_finite() {
                ratios.push((first / second).ln() as f64);
            }
        }
        if ratios.is_empty() {
            continue;
        }
        ratios.sort_by(|a, b| a.total_cmp(b));
        let median = ratios[ratios.len() / 2];
        log_gains[pair.second] = log_gains[pair.first] + median;
    }
    let reference = log_gains.first().copied().unwrap_or(0.0);
    log_gains
        .into_iter()
        .map(|gain| (gain - reference).clamp(-1.386_294, 1.386_294).exp() as f32)
        .collect()
}

fn sample_luminance(frame: &StackFrame, point: [f64; 2]) -> f32 {
    let width = frame.width as usize;
    let height = frame.height as usize;
    if width == 0 || height == 0 {
        return 0.0;
    }
    let x = point[0].clamp(0.0, (width - 1) as f64) as usize;
    let y = point[1].clamp(0.0, (height - 1) as f64) as usize;
    let index = (y * width + x) * 3;
    (frame.data[index].max(0.0)
        + 2.0 * frame.data[index + 1].max(0.0)
        + frame.data[index + 2].max(0.0))
        * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::alignment::Alignment;
    use crate::pipeline::panorama::matching::Correspondence;

    fn frame(value: f32) -> StackFrame {
        StackFrame {
            id: String::new(),
            data: vec![value; 16 * 16 * 3],
            width: 16,
            height: 16,
            exposure: None,
            focus_distance: None,
            source_kind: crate::raster::RasterSourceKind::Rendered,
            timestamp_ms: 0,
        }
    }

    #[test]
    fn normalizes_a_constant_exposure_difference() {
        let frames = vec![frame(0.8), frame(0.4)];
        let pair = PairMatches {
            first: 0,
            second: 1,
            correspondences: vec![Correspondence {
                first: [2.0, 2.0],
                second: [2.0, 2.0],
            }],
            current_to_previous: Alignment::identity(),
            confidence: 1.0,
            rmse: 0.0,
        };
        let gains = balance(&frames, &[pair]);
        assert!((gains[0] - 1.0).abs() < 1e-5);
        assert!((gains[1] - 2.0).abs() < 1e-5);
    }
}
