use crate::pipeline::alignment::Alignment;

type Matrix3 = [[f64; 3]; 3];

#[derive(Clone, Debug)]
pub(crate) struct GeometryEstimate {
    pub(crate) alignment: Alignment,
    pub(crate) inliers: Vec<usize>,
    pub(crate) rmse: f32,
    pub(crate) confidence: f32,
}

pub(crate) fn verify(source: &[[f64; 2]], destination: &[[f64; 2]]) -> Option<GeometryEstimate> {
    if source.len() != destination.len() || source.len() < 4 {
        return None;
    }
    let count = source.len();
    let required = if count < 12 { 4 } else { 8 };
    let tolerance = 4.0f64;
    let mut random = Random::new(0x5eed_1234);
    let mut best: Option<(Vec<usize>, f64)> = None;
    let iterations = if count == 4 { 1 } else { 160 };
    for _ in 0..iterations {
        let indices = if count == 4 {
            vec![0, 1, 2, 3]
        } else {
            random.sample_four(count)
        };
        let source_sample: Vec<[f64; 2]> = indices.iter().map(|&index| source[index]).collect();
        let destination_sample: Vec<[f64; 2]> =
            indices.iter().map(|&index| destination[index]).collect();
        let Some(candidate) = fit_homography(&source_sample, &destination_sample) else {
            continue;
        };
        let inliers = inlier_indices(&candidate, source, destination, tolerance);
        if inliers.len() < required {
            continue;
        }
        let error = reprojection_error(&candidate, source, destination, &inliers);
        if best.as_ref().is_none_or(|(best_inliers, best_error)| {
            inliers.len() > best_inliers.len()
                || (inliers.len() == best_inliers.len() && error < *best_error)
        }) {
            best = Some((inliers, error));
        }
    }
    let (initial_inliers, _) = best?;
    let source_inliers: Vec<[f64; 2]> =
        initial_inliers.iter().map(|&index| source[index]).collect();
    let destination_inliers: Vec<[f64; 2]> = initial_inliers
        .iter()
        .map(|&index| destination[index])
        .collect();
    let refined = match fit_homography(&source_inliers, &destination_inliers) {
        Some(alignment) => alignment,
        None => fit_homography(source, destination)?,
    };
    let inliers = inlier_indices(&refined, source, destination, tolerance);
    if inliers.len() < required || inliers.len() * 5 < count {
        return None;
    }
    let rmse = reprojection_error(&refined, source, destination, &inliers) as f32;
    let confidence = (inliers.len() as f32 / count as f32) / (1.0 + rmse.max(0.0));
    Some(GeometryEstimate {
        alignment: refined,
        inliers,
        rmse,
        confidence: confidence.clamp(0.0, 1.0),
    })
}

fn inlier_indices(
    alignment: &Alignment,
    source: &[[f64; 2]],
    destination: &[[f64; 2]],
    tolerance: f64,
) -> Vec<usize> {
    source
        .iter()
        .zip(destination)
        .enumerate()
        .filter_map(|(index, (&source, &destination))| {
            let projected = apply(alignment, source)?;
            let distance = (projected[0] - destination[0]).hypot(projected[1] - destination[1]);
            (distance <= tolerance).then_some(index)
        })
        .collect()
}

fn reprojection_error(
    alignment: &Alignment,
    source: &[[f64; 2]],
    destination: &[[f64; 2]],
    inliers: &[usize],
) -> f64 {
    if inliers.is_empty() {
        return f64::INFINITY;
    }
    let sum = inliers
        .iter()
        .filter_map(|&index| {
            let projected = apply(alignment, source[index])?;
            Some(
                (projected[0] - destination[index][0]).powi(2)
                    + (projected[1] - destination[index][1]).powi(2),
            )
        })
        .sum::<f64>();
    (sum / inliers.len() as f64).sqrt()
}

fn fit_homography(source: &[[f64; 2]], destination: &[[f64; 2]]) -> Option<Alignment> {
    if source.len() != destination.len() || source.len() < 4 {
        return None;
    }
    let (source_normalized, source_transform) = normalize_points(source)?;
    let (destination_normalized, destination_transform) = normalize_points(destination)?;
    let mut normal = [[0.0f64; 8]; 8];
    let mut right = [0.0f64; 8];
    for (&source, &destination) in source_normalized.iter().zip(&destination_normalized) {
        let [x, y] = source;
        let [u, v] = destination;
        let rows = [
            ([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
            ([0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
        ];
        for (row, value) in rows {
            for r in 0..8 {
                right[r] += row[r] * value;
                for c in 0..8 {
                    normal[r][c] += row[r] * row[c];
                }
            }
        }
    }
    let h = solve_linear(normal, right)?;
    let normalized = [[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], 1.0]];
    let destination_inverse = invert_normalization(&destination_transform);
    let matrix = multiply(
        &multiply(&destination_inverse, &normalized),
        &source_transform,
    );
    (matrix.iter().flatten().all(|value| value.is_finite()) && matrix[2][2].abs() > 1e-12)
        .then_some(Alignment { matrix })
}

fn normalize_points(points: &[[f64; 2]]) -> Option<(Vec<[f64; 2]>, Matrix3)> {
    if points.is_empty() {
        return None;
    }
    let center = points.iter().fold([0.0; 2], |mut sum, point| {
        sum[0] += point[0];
        sum[1] += point[1];
        sum
    });
    let center = [
        center[0] / points.len() as f64,
        center[1] / points.len() as f64,
    ];
    let mean_distance = points
        .iter()
        .map(|point| (point[0] - center[0]).hypot(point[1] - center[1]))
        .sum::<f64>()
        / points.len() as f64;
    if !mean_distance.is_finite() || mean_distance < 1e-9 {
        return None;
    }
    let scale = 2.0f64.sqrt() / mean_distance;
    let transform = [
        [scale, 0.0, -scale * center[0]],
        [0.0, scale, -scale * center[1]],
        [0.0, 0.0, 1.0],
    ];
    let normalized = points
        .iter()
        .map(|point| {
            [
                (point[0] - center[0]) * scale,
                (point[1] - center[1]) * scale,
            ]
        })
        .collect();
    Some((normalized, transform))
}

fn invert_normalization(transform: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let scale = transform[0][0];
    let center_x = -transform[0][2] / scale;
    let center_y = -transform[1][2] / scale;
    [
        [1.0 / scale, 0.0, center_x],
        [0.0, 1.0 / scale, center_y],
        [0.0, 0.0, 1.0],
    ]
}

fn multiply(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|index| a[row][index] * b[index][column]).sum())
    })
}

fn apply(alignment: &Alignment, point: [f64; 2]) -> Option<[f64; 2]> {
    let matrix = &alignment.matrix;
    let w = matrix[2][0] * point[0] + matrix[2][1] * point[1] + matrix[2][2];
    if !w.is_finite() || w.abs() < 1e-12 {
        return None;
    }
    let x = (matrix[0][0] * point[0] + matrix[0][1] * point[1] + matrix[0][2]) / w;
    let y = (matrix[1][0] * point[0] + matrix[1][1] * point[1] + matrix[1][2]) / w;
    (x.is_finite() && y.is_finite()).then_some([x, y])
}

fn solve_linear(mut matrix: [[f64; 8]; 8], mut right: [f64; 8]) -> Option<[f64; 8]> {
    for column in 0..8 {
        let pivot = (column..8)
            .max_by(|&a, &b| matrix[a][column].abs().total_cmp(&matrix[b][column].abs()))?;
        if matrix[pivot][column].abs() < 1e-10 {
            return None;
        }
        if pivot != column {
            matrix.swap(pivot, column);
            right.swap(pivot, column);
        }
        let divisor = matrix[column][column];
        for value in &mut matrix[column] {
            *value /= divisor;
        }
        right[column] /= divisor;
        for row in 0..8 {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            if factor == 0.0 {
                continue;
            }
            for c in column..8 {
                matrix[row][c] -= factor * matrix[column][c];
            }
            right[row] -= factor * right[column];
        }
    }
    Some(right)
}

struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as usize
    }

    fn sample_four(&mut self, count: usize) -> Vec<usize> {
        let mut indices = Vec::with_capacity(4);
        while indices.len() < 4 {
            let index = self.next() % count;
            if !indices.contains(&index) {
                indices.push(index);
            }
        }
        indices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_a_translation() {
        let source = [
            [0.0, 0.0],
            [10.0, 0.0],
            [0.0, 10.0],
            [10.0, 10.0],
            [4.0, 7.0],
        ];
        let destination: Vec<[f64; 2]> = source
            .iter()
            .map(|point| [point[0] + 3.0, point[1] - 2.0])
            .collect();
        let estimate = verify(&source, &destination).unwrap();
        let projected = apply(&estimate.alignment, source[4]).unwrap();
        assert!((projected[0] - 7.0).abs() < 1e-6);
        assert!((projected[1] - 5.0).abs() < 1e-6);
    }

    #[test]
    fn rejects_degenerate_correspondences() {
        let source = [[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [3.0, 3.0]];
        assert!(verify(&source, &source).is_none());
    }
}
