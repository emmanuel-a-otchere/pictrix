use crate::pipeline::pyramid::{filter_masked, Plane, Resample};

const WEIGHT_EPSILON: f32 = 1e-12;

pub(crate) struct BlendOutput {
    pub(crate) data: Vec<f32>,
    pub(crate) covered: Vec<bool>,
}

pub(crate) struct MultiBandBlend {
    width: usize,
    height: usize,
    sums: Vec<Plane<[f32; 3]>>,
    weights: Vec<Plane<f32>>,
    range: Vec<[f32; 2]>,
}

impl MultiBandBlend {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let mut sizes = vec![(width, height)];
        while sizes.len() < 7 {
            let &(w, h) = sizes.last().unwrap();
            if w.min(h) < 16 {
                break;
            }
            sizes.push((w.div_ceil(2), h.div_ceil(2)));
        }
        let sums = sizes
            .iter()
            .map(|&(w, h)| Plane {
                width: w,
                height: h,
                data: vec![[0.0; 3]; w * h],
            })
            .collect();
        let weights = sizes
            .iter()
            .map(|&(w, h)| Plane {
                width: w,
                height: h,
                data: vec![0.0; w * h],
            })
            .collect();
        Self {
            width,
            height,
            sums,
            weights,
            range: vec![[f32::INFINITY, f32::NEG_INFINITY]; width * height],
        }
    }

    pub(crate) fn add(&mut self, values: Vec<[f32; 3]>, coverage: Vec<f32>, weight: Vec<f32>) {
        debug_assert_eq!(values.len(), self.width * self.height);
        debug_assert_eq!(coverage.len(), values.len());
        debug_assert_eq!(weight.len(), values.len());
        for ((range, value), &covered) in self.range.iter_mut().zip(&values).zip(&coverage) {
            if covered > 0.0 {
                let luminance = luminance(*value);
                range[0] = range[0].min(luminance);
                range[1] = range[1].max(luminance);
            }
        }
        let mut image = Plane {
            width: self.width,
            height: self.height,
            data: values,
        };
        let mut mask = Plane {
            width: self.width,
            height: self.height,
            data: coverage,
        };
        let mut weight = Plane {
            width: self.width,
            height: self.height,
            data: weight,
        };
        for level in 0..self.sums.len() - 1 {
            let (coarse, coarse_mask) = filter_masked(&image, &mask, Resample::Reduce);
            let expanded = filter_masked(
                &coarse,
                &coarse_mask,
                Resample::Expand {
                    width: image.width,
                    height: image.height,
                },
            )
            .0;
            let detail: Vec<[f32; 3]> = image
                .data
                .iter()
                .zip(&expanded.data)
                .map(|(value, low)| [value[0] - low[0], value[1] - low[1], value[2] - low[2]])
                .collect();
            accumulate(
                &mut self.sums[level],
                &mut self.weights[level],
                &detail,
                &mask,
                &weight,
            );
            let coarse_weight = weight.reduce();
            image = coarse;
            mask = coarse_mask;
            weight = coarse_weight;
        }
        let base = self.sums.len() - 1;
        accumulate(
            &mut self.sums[base],
            &mut self.weights[base],
            &image.data,
            &mask,
            &weight,
        );
    }

    pub(crate) fn finish(self) -> BlendOutput {
        let covered = self
            .weights
            .first()
            .map(|weights| {
                weights
                    .data
                    .iter()
                    .map(|&weight| weight > WEIGHT_EPSILON)
                    .collect()
            })
            .unwrap_or_default();
        let mut normalized = Vec::with_capacity(self.sums.len());
        for (mut sums, weights) in self.sums.into_iter().zip(self.weights) {
            let mask = Plane {
                width: weights.width,
                height: weights.height,
                data: weights
                    .data
                    .iter()
                    .map(|&weight| if weight > WEIGHT_EPSILON { 1.0 } else { 0.0 })
                    .collect(),
            };
            for (value, &weight) in sums.data.iter_mut().zip(&weights.data) {
                *value = if weight > WEIGHT_EPSILON {
                    value.map(|channel| channel / weight)
                } else {
                    [0.0; 3]
                };
            }
            normalized.push((sums, mask));
        }
        let mut levels = normalized.into_iter().rev();
        let Some((mut image, mut mask)) = levels.next() else {
            return BlendOutput {
                data: Vec::new(),
                covered,
            };
        };
        for (detail, detail_mask) in levels {
            let expanded = filter_masked(
                &image,
                &mask,
                Resample::Expand {
                    width: detail.width,
                    height: detail.height,
                },
            )
            .0;
            image = Plane {
                width: detail.width,
                height: detail.height,
                data: expanded
                    .data
                    .into_iter()
                    .zip(detail.data)
                    .zip(&detail_mask.data)
                    .map(|((low, detail), &mask)| {
                        if mask > 0.0 {
                            [low[0] + detail[0], low[1] + detail[1], low[2] + detail[2]]
                        } else {
                            [0.0; 3]
                        }
                    })
                    .collect(),
            };
            mask = detail_mask;
        }
        let mut data = Vec::with_capacity(self.width * self.height * 3);
        for (value, range) in image.data.into_iter().zip(self.range) {
            if range[0] > range[1] {
                data.extend_from_slice(&[0.0; 3]);
                continue;
            }
            let luminance = luminance(value);
            let shift = luminance.clamp(range[0], range[1]) - luminance;
            data.extend(value.map(|channel| {
                let corrected = channel + shift;
                corrected * corrected * corrected
            }));
        }
        BlendOutput { data, covered }
    }
}

fn accumulate(
    sums: &mut Plane<[f32; 3]>,
    weights: &mut Plane<f32>,
    detail: &[[f32; 3]],
    mask: &Plane<f32>,
    weight: &Plane<f32>,
) {
    for (((sum, total), value), (&mask, &weight)) in sums
        .data
        .iter_mut()
        .zip(&mut weights.data)
        .zip(detail)
        .zip(mask.data.iter().zip(&weight.data))
    {
        if mask > 0.0 && weight > 0.0 {
            for channel in 0..3 {
                sum[channel] += value[channel] * weight;
            }
            *total += weight;
        }
    }
}

fn luminance(rgb: [f32; 3]) -> f32 {
    (rgb[0] + 2.0 * rgb[1] + rgb[2]) * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blends_covered_constant_frames_without_holes() {
        let width = 32;
        let height = 32;
        let mut blend = MultiBandBlend::new(width, height);
        let values = vec![[0.25f32.cbrt(); 3]; width * height];
        let coverage = vec![1.0; width * height];
        let weight = vec![1.0; width * height];
        blend.add(values, coverage, weight);
        let values = vec![[0.75f32.cbrt(); 3]; width * height];
        blend.add(values, vec![1.0; width * height], vec![1.0; width * height]);
        let output = blend.finish();
        assert_eq!(output.data.len(), width * height * 3);
        assert!(output.covered.iter().all(|&covered| covered));
        assert!(output
            .data
            .iter()
            .all(|value| value.is_finite() && *value > 0.0));
        let average = output.data.iter().sum::<f32>() / output.data.len() as f32;
        assert!((average - 0.5).abs() < 0.08);
    }

    #[test]
    fn uncovered_pixels_stay_empty() {
        let mut blend = MultiBandBlend::new(16, 16);
        blend.add(
            vec![[0.5f32.cbrt(); 3]; 256],
            vec![0.0; 256],
            vec![0.0; 256],
        );
        let output = blend.finish();
        assert!(output.covered.iter().all(|&covered| !covered));
        assert!(output.data.iter().all(|&value| value == 0.0));
    }
}
