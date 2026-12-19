pub(crate) const DESCRIPTOR_LENGTH: usize = 128;
pub(crate) type Descriptor = [f32; DESCRIPTOR_LENGTH];

#[derive(Clone, Debug)]
pub(crate) struct FrameFeatures {
    pub(crate) points: Vec<[f64; 2]>,
    pub(crate) descriptors: Vec<Descriptor>,
}

#[derive(Clone)]
struct Candidate {
    point: [f64; 2],
    response: f32,
    descriptor: Descriptor,
}

pub(crate) fn detect(rgb: &[f32], width: usize, height: usize) -> FrameFeatures {
    if width < 32 || height < 32 || rgb.len() != width * height * 3 {
        return FrameFeatures {
            points: Vec::new(),
            descriptors: Vec::new(),
        };
    }
    let gray = luminance_image(rgb, width, height);
    let mut candidates = detect_scale(&gray, width, height, 1.0);
    if width >= 64 && height >= 64 {
        let half_width = width / 2;
        let half_height = height / 2;
        let half = downsample(&gray, width, height, half_width, half_height);
        candidates.extend(detect_scale(&half, half_width, half_height, 2.0));
    }
    candidates.sort_by(|a, b| b.response.total_cmp(&a.response));
    let mut selected: Vec<Candidate> = Vec::new();
    for candidate in candidates {
        if selected.iter().any(|other| {
            let dx = candidate.point[0] - other.point[0];
            let dy = candidate.point[1] - other.point[1];
            dx * dx + dy * dy < 16.0
        }) {
            continue;
        }
        selected.push(candidate);
        if selected.len() == 256 {
            break;
        }
    }
    FrameFeatures {
        points: selected.iter().map(|candidate| candidate.point).collect(),
        descriptors: selected
            .into_iter()
            .map(|candidate| candidate.descriptor)
            .collect(),
    }
}

fn luminance_image(rgb: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut values: Vec<f32> = rgb
        .chunks_exact(3)
        .map(|pixel| {
            ((pixel[0].max(0.0) + 2.0 * pixel[1].max(0.0) + pixel[2].max(0.0)) * 0.25).cbrt()
        })
        .collect();
    let maximum = values.iter().copied().fold(0.0f32, f32::max).max(1e-6);
    for value in &mut values {
        *value = (*value / maximum).clamp(0.0, 1.0);
    }
    debug_assert_eq!(values.len(), width * height);
    values
}

fn downsample(
    source: &[f32],
    width: usize,
    height: usize,
    output_width: usize,
    output_height: usize,
) -> Vec<f32> {
    let mut output = vec![0.0; output_width * output_height];
    for y in 0..output_height {
        let y0 = y * height / output_height;
        let y1 = ((y + 1) * height / output_height).max(y0 + 1).min(height);
        for x in 0..output_width {
            let x0 = x * width / output_width;
            let x1 = ((x + 1) * width / output_width).max(x0 + 1).min(width);
            let mut sum = 0.0;
            let mut count = 0;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    sum += source[sy * width + sx];
                    count += 1;
                }
            }
            output[y * output_width + x] = sum / count.max(1) as f32;
        }
    }
    output
}

fn detect_scale(gray: &[f32], width: usize, height: usize, scale: f64) -> Vec<Candidate> {
    if width < 32 || height < 32 {
        return Vec::new();
    }
    let (gradient_x, gradient_y) = gradients(gray, width, height);
    let mut responses = vec![0.0f32; width * height];
    let mut maximum: f32 = 0.0;
    for y in 4..height - 4 {
        for x in 4..width - 4 {
            let mut xx = 0.0;
            let mut yy = 0.0;
            let mut xy = 0.0;
            for oy in -2isize..=2 {
                for ox in -2isize..=2 {
                    let index = (y as isize + oy) as usize * width + (x as isize + ox) as usize;
                    let gx = gradient_x[index];
                    let gy = gradient_y[index];
                    xx += gx * gx;
                    yy += gy * gy;
                    xy += gx * gy;
                }
            }
            let trace = xx + yy;
            let determinant = xx * yy - xy * xy;
            let response = determinant / (trace + 1e-8);
            responses[y * width + x] = response;
            maximum = maximum.max(response);
        }
    }
    if maximum <= 1e-10 {
        return Vec::new();
    }
    let threshold = maximum * 0.015;
    let mut points = Vec::new();
    for y in 8..height - 8 {
        for x in 8..width - 8 {
            let response = responses[y * width + x];
            if response < threshold {
                continue;
            }
            let mut local_maximum = true;
            for oy in -2isize..=2 {
                for ox in -2isize..=2 {
                    if responses[(y as isize + oy) as usize * width + (x as isize + ox) as usize]
                        > response
                    {
                        local_maximum = false;
                    }
                }
            }
            if local_maximum {
                points.push((x, y, response));
            }
        }
    }
    points.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut selected: Vec<(usize, usize, f32)> = Vec::new();
    for (x, y, response) in points {
        if selected
            .iter()
            .any(|&(other_x, other_y, _)| (x.abs_diff(other_x)).max(y.abs_diff(other_y)) < 5)
        {
            continue;
        }
        selected.push((x, y, response));
        if selected.len() == 192 {
            break;
        }
    }
    selected
        .into_iter()
        .map(|(x, y, response)| Candidate {
            point: [
                (x as f64 + 0.5) * scale - 0.5,
                (y as f64 + 0.5) * scale - 0.5,
            ],
            response,
            descriptor: descriptor(&gradient_x, &gradient_y, width, height, x, y),
        })
        .collect()
}

fn gradients(gray: &[f32], width: usize, height: usize) -> (Vec<f32>, Vec<f32>) {
    let mut gx = vec![0.0; gray.len()];
    let mut gy = vec![0.0; gray.len()];
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = y * width + x;
            gx[index] = (gray[index - 1] - gray[index + 1]) * 0.5;
            gy[index] = (gray[index - width] - gray[index + width]) * 0.5;
        }
    }
    (gx, gy)
}

fn descriptor(
    gradient_x: &[f32],
    gradient_y: &[f32],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
) -> Descriptor {
    let mut histogram = [0.0f32; 36];
    for oy in -8isize..=8 {
        for ox in -8isize..=8 {
            let sx = (x as isize + ox).clamp(0, width as isize - 1) as usize;
            let sy = (y as isize + oy).clamp(0, height as isize - 1) as usize;
            let index = sy * width + sx;
            let magnitude = gradient_x[index].hypot(gradient_y[index]);
            let angle = gradient_y[index]
                .atan2(gradient_x[index])
                .rem_euclid(std::f32::consts::TAU);
            let bin = ((angle / std::f32::consts::TAU) * 36.0) as usize % 36;
            histogram[bin] += magnitude;
        }
    }
    let (orientation_bin, _) = histogram
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap_or((0, &0.0));
    let orientation = orientation_bin as f32 / 36.0 * std::f32::consts::TAU;
    let (sin, cos) = orientation.sin_cos();
    let mut descriptor = [0.0f32; DESCRIPTOR_LENGTH];
    for oy in -8isize..=7 {
        for ox in -8isize..=7 {
            let sx = (x as isize + ox).clamp(0, width as isize - 1) as usize;
            let sy = (y as isize + oy).clamp(0, height as isize - 1) as usize;
            let index = sy * width + sx;
            let magnitude = gradient_x[index].hypot(gradient_y[index]);
            let rx = cos * ox as f32 + sin * oy as f32;
            let ry = -sin * ox as f32 + cos * oy as f32;
            let cell_x = ((rx + 8.0) / 4.0).floor().clamp(0.0, 3.0) as usize;
            let cell_y = ((ry + 8.0) / 4.0).floor().clamp(0.0, 3.0) as usize;
            let angle = (gradient_y[index].atan2(gradient_x[index]) - orientation)
                .rem_euclid(std::f32::consts::TAU);
            let bin = ((angle / std::f32::consts::TAU) * 8.0) as usize % 8;
            descriptor[(cell_y * 4 + cell_x) * 8 + bin] += magnitude;
        }
    }
    normalize_descriptor(&mut descriptor);
    descriptor
}

fn normalize_descriptor(descriptor: &mut Descriptor) {
    let norm = descriptor
        .iter()
        .map(|value| value * value)
        .sum::<f32>()
        .sqrt();
    if norm > 1e-12 {
        for value in descriptor.iter_mut() {
            *value = (*value / norm).min(0.2);
        }
    }
    let norm = descriptor
        .iter()
        .map(|value| value * value)
        .sum::<f32>()
        .sqrt();
    if norm > 1e-12 {
        for value in descriptor.iter_mut() {
            *value = (*value / norm).sqrt();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_frame_has_no_features() {
        let features = detect(&vec![0.5; 64 * 64 * 3], 64, 64);
        assert!(features.points.is_empty());
    }

    #[test]
    fn textured_frame_has_normalized_descriptors() {
        let mut rgb = vec![0.0; 64 * 64 * 3];
        for y in 0..64 {
            for x in 0..64 {
                let value = if (x / 3 + y / 5) % 2 == 0 { 0.9 } else { 0.1 };
                rgb[(y * 64 + x) * 3..(y * 64 + x) * 3 + 3].copy_from_slice(&[value, value, value]);
            }
        }
        let features = detect(&rgb, 64, 64);
        assert!(!features.points.is_empty());
        assert_eq!(features.points.len(), features.descriptors.len());
        assert!(features.descriptors.iter().flatten().all(|v| v.is_finite()));
    }
}
