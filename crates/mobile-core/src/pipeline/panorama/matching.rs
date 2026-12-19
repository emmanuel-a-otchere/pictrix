use super::features::{Descriptor, FrameFeatures};
use super::geometry::verify;
use crate::pipeline::alignment::Alignment;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Correspondence {
    pub(crate) first: [f64; 2],
    pub(crate) second: [f64; 2],
}

#[derive(Clone, Debug)]
pub(crate) struct PairMatches {
    pub(crate) first: usize,
    pub(crate) second: usize,
    pub(crate) correspondences: Vec<Correspondence>,
    pub(crate) current_to_previous: Alignment,
    pub(crate) confidence: f32,
    pub(crate) rmse: f32,
}

pub(crate) fn match_pair(
    first_index: usize,
    first: &FrameFeatures,
    second_index: usize,
    second: &FrameFeatures,
) -> Option<PairMatches> {
    let mut candidates = Vec::new();
    for (first_index_in_frame, query) in first.descriptors.iter().enumerate() {
        let Some((second_index_in_frame, best, second_best)) =
            nearest_two(query, &second.descriptors)
        else {
            continue;
        };
        if second_best <= 1e-12 || best > 0.64 * second_best {
            continue;
        }
        let Some((reverse, _, _)) = nearest_two(
            &second.descriptors[second_index_in_frame],
            &first.descriptors,
        ) else {
            continue;
        };
        if reverse == first_index_in_frame {
            candidates.push((first_index_in_frame, second_index_in_frame));
        }
    }
    if candidates.len() < 4 {
        return None;
    }
    let first_points: Vec<[f64; 2]> = candidates
        .iter()
        .map(|&(first_index, _)| first.points[first_index])
        .collect();
    let second_points: Vec<[f64; 2]> = candidates
        .iter()
        .map(|&(_, second_index)| second.points[second_index])
        .collect();
    let geometry = verify(&second_points, &first_points)?;
    let correspondences = geometry
        .inliers
        .iter()
        .map(|&index| Correspondence {
            first: first_points[index],
            second: second_points[index],
        })
        .collect();
    Some(PairMatches {
        first: first_index,
        second: second_index,
        correspondences,
        current_to_previous: geometry.alignment,
        confidence: geometry.confidence,
        rmse: geometry.rmse,
    })
}

fn nearest_two(query: &Descriptor, descriptors: &[Descriptor]) -> Option<(usize, f32, f32)> {
    if descriptors.len() < 2 {
        return None;
    }
    let mut best = (0, f32::INFINITY, f32::INFINITY);
    for (index, descriptor) in descriptors.iter().enumerate() {
        let distance = query
            .iter()
            .zip(descriptor)
            .map(|(a, b)| {
                let difference = a - b;
                difference * difference
            })
            .sum::<f32>();
        if distance < best.1 {
            best = (index, distance, best.1);
        } else if distance < best.2 {
            best.2 = distance;
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(offset: f64) -> FrameFeatures {
        let points = vec![
            [10.0 + offset, 10.0],
            [30.0 + offset, 10.0],
            [10.0 + offset, 30.0],
            [30.0 + offset, 30.0],
            [20.0 + offset, 20.0],
        ];
        let mut descriptors = Vec::new();
        for index in 0..points.len() {
            let mut descriptor = [0.0; super::super::features::DESCRIPTOR_LENGTH];
            descriptor[index] = 1.0;
            descriptor[index + 1] = 0.8;
            descriptors.push(descriptor);
        }
        FrameFeatures {
            points,
            descriptors,
        }
    }

    #[test]
    fn matches_and_verifies_translated_points() {
        let first = features(0.0);
        let second = features(4.0);
        let pair = match_pair(0, &first, 1, &second).unwrap();
        assert_eq!(pair.first, 0);
        assert_eq!(pair.second, 1);
        assert!(pair.correspondences.len() >= 4);
        let projected = pair.current_to_previous.map_point(24.0, 20.0);
        assert!((projected.0 - 20.0).abs() < 1e-5);
    }
}
