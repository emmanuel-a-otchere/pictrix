pub(crate) const KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];

pub(crate) trait Texel: Copy {
    const ZERO: Self;
    fn add_weighted(self, weight: f32, sum: Self) -> Self;
}

impl Texel for f32 {
    const ZERO: Self = 0.0;

    fn add_weighted(self, weight: f32, sum: Self) -> Self {
        sum + weight * self
    }
}

impl Texel for [f32; 3] {
    const ZERO: Self = [0.0; 3];

    fn add_weighted(self, weight: f32, sum: Self) -> Self {
        [
            sum[0] + weight * self[0],
            sum[1] + weight * self[1],
            sum[2] + weight * self[2],
        ]
    }
}

pub(crate) struct Plane<T> {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) data: Vec<T>,
}

impl<T: Texel> Plane<T> {
    fn separable<F>(&self, width: usize, height: usize, taps: F) -> Self
    where
        F: Fn(usize, usize) -> [(usize, f32); 5],
    {
        let mut rows = vec![T::ZERO; width * self.height];
        for y in 0..self.height {
            let source = &self.data[y * self.width..(y + 1) * self.width];
            let row = &mut rows[y * width..(y + 1) * width];
            for (x, out) in row.iter_mut().enumerate() {
                *out = taps(x, self.width)
                    .into_iter()
                    .fold(T::ZERO, |sum, (i, w)| source[i].add_weighted(w, sum));
            }
        }
        let mut data = vec![T::ZERO; width * height];
        for y in 0..height {
            let row_taps = taps(y, self.height);
            let row = &mut data[y * width..(y + 1) * width];
            for (x, out) in row.iter_mut().enumerate() {
                *out = row_taps.into_iter().fold(T::ZERO, |sum, (i, w)| {
                    rows[i * width + x].add_weighted(w, sum)
                });
            }
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub(crate) fn reduce(&self) -> Self {
        self.separable(
            self.width.div_ceil(2),
            self.height.div_ceil(2),
            |i, size| {
                std::array::from_fn(|k| {
                    (
                        clamp_index(2 * i as isize + k as isize - 2, size),
                        KERNEL[k],
                    )
                })
            },
        )
    }

    pub(crate) fn expand(&self, width: usize, height: usize) -> Self {
        self.separable(width, height, |i, size| {
            let n = (i / 2) as isize;
            if i % 2 == 0 {
                [
                    (clamp_index(n - 1, size), 0.125),
                    (clamp_index(n, size), 0.75),
                    (clamp_index(n + 1, size), 0.125),
                    (0, 0.0),
                    (0, 0.0),
                ]
            } else {
                [
                    (clamp_index(n, size), 0.5),
                    (clamp_index(n + 1, size), 0.5),
                    (0, 0.0),
                    (0, 0.0),
                    (0, 0.0),
                ]
            }
        })
    }

    pub(crate) fn blur5(&self) -> Self {
        self.separable(self.width, self.height, |i, size| {
            std::array::from_fn(|k| (clamp_index(i as isize + k as isize - 2, size), KERNEL[k]))
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Resample {
    Reduce,
    Expand { width: usize, height: usize },
}

impl Resample {
    fn apply<T: Texel>(self, plane: &Plane<T>) -> Plane<T> {
        match self {
            Self::Reduce => plane.reduce(),
            Self::Expand { width, height } => plane.expand(width, height),
        }
    }
}

pub(crate) fn filter_masked(
    values: &Plane<[f32; 3]>,
    mask: &Plane<f32>,
    filter: Resample,
) -> (Plane<[f32; 3]>, Plane<f32>) {
    let premultiplied = Plane {
        width: values.width,
        height: values.height,
        data: values
            .data
            .iter()
            .zip(&mask.data)
            .map(|(v, &m)| v.map(|c| c * m))
            .collect(),
    };
    let mut filtered = filter.apply(&premultiplied);
    let mut weights = filter.apply(mask);
    for (value, weight) in filtered.data.iter_mut().zip(&mut weights.data) {
        if *weight > 1e-6 {
            *value = value.map(|c| c / *weight);
            *weight = 1.0;
        } else {
            *value = [0.0; 3];
            *weight = 0.0;
        }
    }
    (filtered, weights)
}

impl Plane<f32> {
    pub(crate) fn fully_covered(&self, reach: usize) -> Option<Vec<bool>> {
        let covered: Vec<bool> = self.data.iter().map(|&c| c > 1.0 - 1e-4).collect();
        if covered.iter().all(|&c| c) {
            return None;
        }
        let (width, height) = (self.width, self.height);
        let mut horizontal = vec![false; covered.len()];
        for y in 0..height {
            for x in 0..width {
                let row = y * width;
                horizontal[row + x] = covered
                    [row + x.saturating_sub(reach)..=row + (x + reach).min(width - 1)]
                    .iter()
                    .all(|&c| c);
            }
        }
        let mut result = vec![false; covered.len()];
        for y in 0..height {
            for x in 0..width {
                result[y * width + x] = (y.saturating_sub(reach)..=(y + reach).min(height - 1))
                    .all(|sy| horizontal[sy * width + x]);
            }
        }
        Some(result)
    }
}

fn clamp_index(index: isize, size: usize) -> usize {
    index.clamp(0, size as isize - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laplacian_pyramid_reconstructs_odd_sizes() {
        let width = 37;
        let height = 29;
        let source = Plane {
            width,
            height,
            data: (0..width * height)
                .map(|i| [i as f32 * 0.01, (i % 7) as f32, 1.0 - i as f32 * 0.001])
                .collect(),
        };
        let reduced = source.reduce();
        let expanded = reduced.expand(width, height);
        let detail: Vec<[f32; 3]> = source
            .data
            .iter()
            .zip(&expanded.data)
            .map(|(&a, &b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]])
            .collect();
        for ((&original, &low), &high) in source.data.iter().zip(&expanded.data).zip(&detail) {
            for c in 0..3 {
                assert!((low[c] + high[c] - original[c]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn masked_filter_does_not_bleed_uncovered_values() {
        let values = Plane {
            width: 3,
            height: 1,
            data: vec![[100.0; 3], [2.0; 3], [100.0; 3]],
        };
        let mask = Plane {
            width: 3,
            height: 1,
            data: vec![0.0, 1.0, 0.0],
        };
        let (filtered, weights) = filter_masked(
            &values,
            &mask,
            Resample::Expand {
                width: 3,
                height: 1,
            },
        );
        assert!(filtered.data.iter().flatten().all(|v| v.is_finite()));
        assert_eq!(weights.data, vec![1.0, 1.0, 1.0]);
        assert!(filtered
            .data
            .iter()
            .all(|v| v.iter().all(|c| c.abs() < 10.0)));
    }
}
