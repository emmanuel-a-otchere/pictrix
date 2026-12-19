use super::basicadj::{temperature_offset_from_kelvin, ExposureParams};
use super::geometry::{apply_geometry, GeometryTransform};
use crate::raster::{RasterError, RasterImage};

pub fn develop_image(
    source: &RasterImage,
    exposure: &ExposureParams,
    geometry: &GeometryTransform,
    max_dimension: u32,
) -> Result<RasterImage, RasterError> {
    let mut params = *exposure;
    params.sanitize();
    let mut data = source.data.clone();
    apply_exposure(&mut data, &params);
    let (data, width, height) = apply_geometry(&data, source.width, source.height, geometry);
    RasterImage::new(width, height, data).map(|image| image.resized(max_dimension))
}

pub fn apply_exposure(data: &mut [f32], params: &ExposureParams) {
    let exposure_gain = 2.0f32.powf(params.exposure);
    let contrast = 1.0 + params.contrast / 100.0;
    let saturation = 1.0 + params.saturation / 100.0;
    let temperature = temperature_offset_from_kelvin(params.white_balance.temperature);
    let tint = params.white_balance.tint / 100.0;
    let red_balance = 2.0f32.powf(temperature * 0.35 + tint * 0.15);
    let blue_balance = 2.0f32.powf(-temperature * 0.35 + tint * 0.15);
    let green_balance = 2.0f32.powf(-tint * 0.3);

    for pixel in data.chunks_exact_mut(3) {
        pixel[0] *= exposure_gain * red_balance;
        pixel[1] *= exposure_gain * green_balance;
        pixel[2] *= exposure_gain * blue_balance;

        let input_luminance = luminance([pixel[0], pixel[1], pixel[2]]);
        let shadow_weight = (1.0 - input_luminance.clamp(0.0, 1.0)).powi(2);
        let highlight_weight = input_luminance.clamp(0.0, 1.0).powi(2);
        let shadow_adjustment = (params.shadows + params.blacks) / 100.0 * 0.25;
        let highlight_adjustment = (params.highlights + params.whites) / 100.0 * 0.25;

        for value in pixel.iter_mut() {
            *value = (*value - 0.18) * contrast + 0.18;
            *value *= 1.0 + shadow_adjustment * shadow_weight;
            *value *= 1.0 + highlight_adjustment * highlight_weight;
            *value = value.max(0.0);
        }

        let adjusted_luminance = luminance([pixel[0], pixel[1], pixel[2]]);
        for value in pixel.iter_mut() {
            *value = adjusted_luminance + (*value - adjusted_luminance) * saturation;
            *value = value.max(0.0);
        }
    }
}

fn luminance(rgb: [f32; 3]) -> f32 {
    rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> RasterImage {
        RasterImage::new(2, 1, vec![0.18, 0.18, 0.18, 0.5, 0.25, 0.125]).unwrap()
    }

    #[test]
    fn neutral_develop_preserves_pixels() {
        let source = source();
        let result = develop_image(
            &source,
            &ExposureParams::neutral(),
            &GeometryTransform::identity(),
            0,
        )
        .unwrap();
        assert_eq!(result, source);
    }

    #[test]
    fn exposure_gain_is_applied_in_linear_space() {
        let source = source();
        let mut params = ExposureParams::neutral();
        params.exposure = 1.0;
        let result = develop_image(&source, &params, &GeometryTransform::identity(), 0).unwrap();
        assert!((result.data[0] - 0.36).abs() < 1e-5);
    }

    #[test]
    fn geometry_is_applied_before_resize() {
        let source = source();
        let mut geometry = GeometryTransform::identity();
        geometry.rotation.degrees = 90.0;
        let result = develop_image(&source, &ExposureParams::neutral(), &geometry, 1).unwrap();
        assert_eq!((result.width, result.height), (1, 1));
        assert_eq!(result.data.len(), 3);
    }
}
