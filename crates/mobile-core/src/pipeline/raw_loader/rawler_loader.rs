use super::{
    is_raw_extension, CaptureMetadata, CfaKind, LoadedRaw, RawDecoder, RawError, SensorSamples,
};
use crate::color_math::{bradford_adaptation, D65_XYZ, DNG_PCS_D50_XYZ};
use crate::matrix::{invert, multiply, Matrix3, IDENTITY3};
use rawler::decoders::{Orientation, RawDecodeParams, RawMetadata};
use rawler::formats::tiff::{Rational, SRational};
use rawler::imgop::xyz::Illuminant;
use rawler::rawimage::{BlackLevel, RawImage, RawImageData, RawPhotometricInterpretation};
use rawler::rawsource::RawSource;
use rawler::CFA;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const MAX_RAW_FILE_BYTES: u64 = 2_000_000_000;
const MAX_RAW_EDGE: usize = 32_768;
const MAX_RAW_PIXELS: usize = 200_000_000;

pub struct RawlerDecoder;

impl RawDecoder for RawlerDecoder {
    fn can_decode(&self, path: &Path) -> bool {
        is_raw_extension(path)
    }

    fn decode(&self, path: &Path) -> Result<LoadedRaw, RawError> {
        catch_unwind(AssertUnwindSafe(|| decode_file(path))).unwrap_or_else(|_| {
            Err(RawError::DecodeFailed(format!(
                "Rawler panicked while decoding {}",
                path.display()
            )))
        })
    }

    fn name(&self) -> &'static str {
        "rawler"
    }
}

fn decode_file(path: &Path) -> Result<LoadedRaw, RawError> {
    let file_metadata = std::fs::metadata(path).map_err(|error| map_io(path, error))?;
    if file_metadata.len() > MAX_RAW_FILE_BYTES {
        return Err(RawError::RefusedFormat(format!(
            "RAW file {} exceeds the {} byte limit",
            path.display(),
            MAX_RAW_FILE_BYTES
        )));
    }
    let source = RawSource::new(path).map_err(|error| map_io(path, error))?;
    let decoder = rawler::get_decoder(&source)
        .map_err(|error| RawError::UnsupportedFormat(format!("{}: {error}", path.display())))?;
    let params = RawDecodeParams::default();
    let header = decoder
        .raw_image(&source, &params, true)
        .map_err(|error| RawError::DecodeFailed(error.to_string()))?;
    validate_header(&header)?;
    let image = decoder
        .raw_image(&source, &params, false)
        .map_err(|error| RawError::DecodeFailed(error.to_string()))?;
    if image.width != header.width
        || image.height != header.height
        || image.cpp != header.cpp
        || image.bps != header.bps
    {
        return Err(RawError::DecodeFailed(
            "Rawler header and pixel dimensions disagree".to_string(),
        ));
    }
    let metadata = decoder
        .raw_metadata(&source, &params)
        .unwrap_or_else(|_| RawMetadata::default());
    adapt(image, metadata)
}

fn map_io(path: &Path, error: std::io::Error) -> RawError {
    if error.kind() == std::io::ErrorKind::NotFound {
        RawError::NotFound(path.display().to_string())
    } else {
        RawError::Io(error)
    }
}

fn validate_dimensions(width: usize, height: usize) -> Result<usize, RawError> {
    if width == 0 || height == 0 {
        return Err(RawError::RefusedFormat(
            "RAW dimensions must be non-zero".to_string(),
        ));
    }
    if width > MAX_RAW_EDGE || height > MAX_RAW_EDGE {
        return Err(RawError::RefusedFormat(format!(
            "RAW dimensions {width}x{height} exceed the {MAX_RAW_EDGE} pixel edge limit"
        )));
    }
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| RawError::RefusedFormat("RAW pixel count overflow".to_string()))?;
    if pixels > MAX_RAW_PIXELS {
        return Err(RawError::RefusedFormat(format!(
            "RAW dimensions {width}x{height} exceed the {MAX_RAW_PIXELS} pixel limit"
        )));
    }
    Ok(pixels)
}

fn validate_header(image: &RawImage) -> Result<(), RawError> {
    validate_dimensions(image.width, image.height)?;
    if image.cpp != 1 {
        return Err(RawError::RefusedFormat(format!(
            "RAW layouts with {} components per pixel are not supported by SensorSamples",
            image.cpp
        )));
    }
    if image.bps == 0 || image.bps > 16 {
        return Err(RawError::RefusedFormat(format!(
            "RAW bit depth {} is not supported by 16-bit SensorSamples",
            image.bps
        )));
    }
    if image.fuji_rotation_width.is_some() {
        return Err(RawError::RefusedFormat(
            "Fuji rotated sensor geometry is not supported".to_string(),
        ));
    }
    match &image.photometric {
        RawPhotometricInterpretation::Cfa(config) => {
            if !matches!((config.cfa.width, config.cfa.height), (2, 2) | (6, 6)) {
                return Err(RawError::RefusedFormat(format!(
                    "Unsupported CFA period {}x{}",
                    config.cfa.width, config.cfa.height
                )));
            }
        }
        RawPhotometricInterpretation::BlackIsZero => {}
        RawPhotometricInterpretation::LinearRaw => {
            return Err(RawError::RefusedFormat(
                "Linear RGB RAW requires a multi-channel SensorSamples model".to_string(),
            ))
        }
    }
    Ok(())
}

fn adapt(image: RawImage, metadata: RawMetadata) -> Result<LoadedRaw, RawError> {
    validate_header(&image)?;
    let geometry = Geometry::new(&image)?;
    let cfa_kind = match &image.photometric {
        RawPhotometricInterpretation::Cfa(config) => match_cfa(&geometry, &config.cfa)?,
        RawPhotometricInterpretation::BlackIsZero => CfaKind::Monochrome,
        RawPhotometricInterpretation::LinearRaw => {
            return Err(RawError::RefusedFormat(
                "Linear RGB RAW is not supported".to_string(),
            ))
        }
    };
    let monochrome = cfa_kind == CfaKind::Monochrome;
    let color_matrix = if monochrome {
        IDENTITY3
    } else {
        camera_color_matrix(&image)?
    };
    let wb_coeffs = if monochrome {
        [1.0; 4]
    } else {
        normalized_white_balance(&image)?
    };
    let white_level = white_level(&image)?;
    let capture_metadata = capture_metadata(&metadata, image.orientation);
    let camera_make = image.make.clone();
    let camera_model = image.model.clone();
    let lens_make = metadata.exif.lens_make.clone().unwrap_or_default();
    let lens_model = metadata.exif.lens_model.clone().unwrap_or_default();
    let focal_length = capture_metadata.focal_length_mm;
    let aperture = capture_metadata.aperture;
    let focus_distance = capture_metadata.focus_distance_m;
    let bits_per_pixel = image.bps as u8;
    let blacklevel = image.blacklevel.clone();
    let samples = match image.data {
        RawImageData::Integer(samples) => samples,
        RawImageData::Float(_) => {
            return Err(RawError::RefusedFormat(
                "Floating-point RAW requires a floating-point SensorSamples model".to_string(),
            ))
        }
    };
    let (raw_pixels, black_levels) = remap_samples(samples, &blacklevel, geometry, cfa_kind)?;
    if black_levels
        .iter()
        .any(|black| *black >= white_level as f32)
    {
        return Err(RawError::RefusedFormat(
            "RAW white level must exceed every black level".to_string(),
        ));
    }
    Ok(LoadedRaw {
        width: geometry.output_width() as u32,
        height: geometry.output_height() as u32,
        camera_make,
        camera_model,
        lens_make,
        lens_model,
        focal_length,
        aperture,
        focus_distance,
        capture_metadata,
        cfa_kind,
        raw_pixels,
        wb_coeffs,
        black_levels,
        white_level,
        color_matrix,
        bits_per_pixel,
    })
}

#[derive(Clone, Copy)]
struct Geometry {
    sensor_width: usize,
    sensor_height: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    orientation: Orientation,
}

impl Geometry {
    fn new(image: &RawImage) -> Result<Self, RawError> {
        let (x, y, width, height) = image
            .crop_area
            .or(image.active_area)
            .map(|area| (area.x(), area.y(), area.width(), area.height()))
            .unwrap_or((0, 0, image.width, image.height));
        Self::from_parts(
            image.width,
            image.height,
            x,
            y,
            width,
            height,
            image.orientation,
        )
    }

    fn from_parts(
        sensor_width: usize,
        sensor_height: usize,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        orientation: Orientation,
    ) -> Result<Self, RawError> {
        validate_dimensions(sensor_width, sensor_height)?;
        if width == 0
            || height == 0
            || x.checked_add(width)
                .is_none_or(|right| right > sensor_width)
            || y.checked_add(height)
                .is_none_or(|bottom| bottom > sensor_height)
        {
            return Err(RawError::RefusedFormat(
                "RAW crop is outside the sensor bounds".to_string(),
            ));
        }
        let geometry = Self {
            sensor_width,
            sensor_height,
            x,
            y,
            width,
            height,
            orientation,
        };
        validate_dimensions(geometry.output_width(), geometry.output_height())?;
        Ok(geometry)
    }

    fn output_width(&self) -> usize {
        if self.orientation.to_flips().0 {
            self.height
        } else {
            self.width
        }
    }

    fn output_height(&self) -> usize {
        if self.orientation.to_flips().0 {
            self.width
        } else {
            self.height
        }
    }

    fn source(&self, x: usize, y: usize) -> (usize, usize) {
        let (transpose, horizontal, vertical) = self.orientation.to_flips();
        let (x, y) = if transpose { (y, x) } else { (x, y) };
        (
            self.x + if horizontal { self.width - 1 - x } else { x },
            self.y + if vertical { self.height - 1 - y } else { y },
        )
    }
}

fn match_cfa(geometry: &Geometry, cfa: &CFA) -> Result<CfaKind, RawError> {
    for candidate in [
        CfaKind::BayerRggb,
        CfaKind::BayerBggr,
        CfaKind::BayerGrbg,
        CfaKind::BayerGbrg,
        CfaKind::XTrans,
    ] {
        let period = candidate.period();
        if geometry.output_width() < period || geometry.output_height() < period {
            continue;
        }
        let matches = (0..period).all(|y| {
            (0..period).all(|x| {
                let (source_x, source_y) = geometry.source(x, y);
                candidate.color_at(x, y) == cfa.color_at(source_y, source_x)
            })
        });
        if matches {
            return Ok(candidate);
        }
    }
    Err(RawError::RefusedFormat(
        "RAW CFA pattern or oriented CFA phase is not supported".to_string(),
    ))
}

fn remap_samples(
    samples: Vec<u16>,
    blacklevel: &BlackLevel,
    geometry: Geometry,
    cfa_kind: CfaKind,
) -> Result<(SensorSamples, [f32; 4]), RawError> {
    let expected = geometry
        .sensor_width
        .checked_mul(geometry.sensor_height)
        .ok_or_else(|| RawError::RefusedFormat("RAW sample count overflow".to_string()))?;
    if samples.len() != expected {
        return Err(RawError::DecodeFailed(format!(
            "Rawler returned {} samples, expected {expected}",
            samples.len()
        )));
    }
    if blacklevel.cpp != 1
        || blacklevel.width == 0
        || blacklevel.height == 0
        || blacklevel.width > geometry.sensor_width
        || blacklevel.height > geometry.sensor_height
        || blacklevel.levels.len() != blacklevel.width * blacklevel.height
    {
        return Err(RawError::RefusedFormat(
            "Invalid RAW black-level dimensions".to_string(),
        ));
    }
    let black_values = blacklevel.as_vec();
    if !black_values.iter().all(|value| value.is_finite()) {
        return Err(RawError::RefusedFormat(
            "RAW black levels must be finite".to_string(),
        ));
    }
    let black_at = |x: usize, y: usize| {
        black_values[(y % blacklevel.height) * blacklevel.width + x % blacklevel.width]
    };
    let mut output = Vec::with_capacity(geometry.output_width() * geometry.output_height());
    let mut black_levels = [0.0; 4];
    let mut seen = [false; 4];
    for y in 0..geometry.output_height() {
        for x in 0..geometry.output_width() {
            let (source_x, source_y) = geometry.source(x, y);
            output.push(samples[source_y * geometry.sensor_width + source_x]);
            let channel = cfa_kind.channel_at(x, y);
            let black = black_at(source_x, source_y);
            if seen[channel] && (black_levels[channel] - black).abs() > 1e-4 {
                return Err(RawError::RefusedFormat(
                    "Patterned RAW black levels do not match the CFA channels".to_string(),
                ));
            }
            black_levels[channel] = black;
            seen[channel] = true;
        }
    }
    Ok((SensorSamples::new(output), black_levels))
}

fn white_level(image: &RawImage) -> Result<u32, RawError> {
    let levels = &image.whitelevel.0;
    if levels.len() != 1 {
        return Err(RawError::RefusedFormat(
            "Single-component RAW must have exactly one white level".to_string(),
        ));
    }
    let Some(&first) = levels.first() else {
        return Err(RawError::RefusedFormat(
            "RAW white level is missing".to_string(),
        ));
    };
    if first == 0 || first > u32::from(u16::MAX) {
        return Err(RawError::RefusedFormat(
            "RAW white level must be a non-zero 16-bit value".to_string(),
        ));
    }
    Ok(first)
}

fn normalized_white_balance(image: &RawImage) -> Result<[f32; 4], RawError> {
    let mut wb = image.wb_coeffs;
    if !wb[..3]
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
    {
        let (illuminant, xyz_to_cam) = selected_xyz_to_cam(image)?;
        let white = illuminant_white(illuminant);
        for channel in 0..3 {
            let row = xyz_to_cam[channel];
            let response = row[0] * white[0] + row[1] * white[1] + row[2] * white[2];
            if !response.is_finite() || response <= 0.0 {
                return Err(RawError::RefusedFormat(
                    "RAW daylight white balance is invalid".to_string(),
                ));
            }
            wb[channel] = 1.0 / response;
        }
    }
    if !wb[3].is_finite() || wb[3] <= 0.0 {
        wb[3] = wb[1];
    }
    let green_reference = (wb[1] + wb[3]) * 0.5;
    if !green_reference.is_finite() || green_reference <= 0.0 {
        return Err(RawError::RefusedFormat(
            "RAW green white balance is invalid".to_string(),
        ));
    }
    Ok(wb.map(|value| value / green_reference))
}

fn illuminant_white(illuminant: Illuminant) -> [f32; 3] {
    if illuminant == Illuminant::D50 {
        DNG_PCS_D50_XYZ
    } else {
        D65_XYZ
    }
}

fn selected_xyz_to_cam(image: &RawImage) -> Result<(Illuminant, Matrix3), RawError> {
    let selected = image
        .color_matrix
        .get(&Illuminant::D50)
        .map(|matrix| (Illuminant::D50, matrix))
        .or_else(|| {
            image
                .color_matrix
                .get(&Illuminant::D65)
                .map(|matrix| (Illuminant::D65, matrix))
        });
    if let Some((illuminant, flat)) = selected {
        Ok((illuminant, matrix_from_flat(flat)?))
    } else if image.xyz_to_cam.iter().flatten().any(|value| *value != 0.0) {
        Ok((Illuminant::D65, fold_camera_rows(image.xyz_to_cam)))
    } else {
        Err(RawError::RefusedFormat(
            "RAW has no D50 or D65 camera color matrix".to_string(),
        ))
    }
}

fn camera_color_matrix(image: &RawImage) -> Result<Matrix3, RawError> {
    let (illuminant, xyz_to_cam) = selected_xyz_to_cam(image)?;
    let white = illuminant_white(illuminant);
    let mut normalized = xyz_to_cam;
    for row in &mut normalized {
        let response = row[0] * white[0] + row[1] * white[1] + row[2] * white[2];
        if !response.is_finite() || response.abs() < 1e-12 {
            return Err(RawError::RefusedFormat(
                "RAW camera color matrix has an invalid white response".to_string(),
            ));
        }
        for value in row {
            *value /= response;
        }
    }
    let mut camera_to_xyz = invert(normalized).ok_or_else(|| {
        RawError::RefusedFormat("RAW camera color matrix is singular".to_string())
    })?;
    if illuminant == Illuminant::D65 {
        let adaptation = bradford_adaptation(D65_XYZ, DNG_PCS_D50_XYZ)
            .ok_or_else(|| RawError::RefusedFormat("D65 to D50 adaptation failed".to_string()))?;
        camera_to_xyz = multiply(adaptation, camera_to_xyz);
    }
    if !camera_to_xyz
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        || camera_to_xyz
            .iter()
            .flatten()
            .all(|value| value.abs() < 1e-12)
    {
        return Err(RawError::RefusedFormat(
            "RAW camera color matrix is invalid".to_string(),
        ));
    }
    Ok(camera_to_xyz)
}

fn matrix_from_flat(flat: &[f32]) -> Result<Matrix3, RawError> {
    match flat.len() {
        9 => {
            let mut rows = [[0.0; 3]; 4];
            for row in 0..3 {
                for column in 0..3 {
                    rows[row][column] = flat[row * 3 + column];
                }
            }
            rows[3] = rows[1];
            Ok(fold_camera_rows(rows))
        }
        12 => {
            let mut rows = [[0.0; 3]; 4];
            for row in 0..4 {
                for column in 0..3 {
                    rows[row][column] = flat[row * 3 + column];
                }
            }
            Ok(fold_camera_rows(rows))
        }
        _ => Err(RawError::RefusedFormat(format!(
            "Unsupported RAW color matrix component count {}",
            flat.len()
        ))),
    }
}

fn fold_camera_rows(rows: [[f32; 3]; 4]) -> Matrix3 {
    [
        rows[0],
        [
            (rows[1][0] + rows[3][0]) * 0.5,
            (rows[1][1] + rows[3][1]) * 0.5,
            (rows[1][2] + rows[3][2]) * 0.5,
        ],
        rows[2],
    ]
}

fn positive(value: Option<Rational>) -> f32 {
    value
        .map(|value| value.as_f32())
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(0.0)
}

fn signed(value: Option<SRational>) -> f32 {
    value
        .map(|value| {
            if value.d == 0 {
                f32::NAN
            } else {
                value.n as f32 / value.d as f32
            }
        })
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
}

fn capture_metadata(metadata: &RawMetadata, image_orientation: Orientation) -> CaptureMetadata {
    let exif = &metadata.exif;
    let date = exif
        .date_time_original
        .as_deref()
        .or(exif.create_date.as_deref())
        .or(exif.modify_date.as_deref())
        .map(exif_date_seconds)
        .unwrap_or(0);
    let orientation = exif
        .orientation
        .unwrap_or_else(|| orientation_number(image_orientation));
    let (gps_latitude, gps_longitude) = exif.gps.as_ref().map_or((None, None), |gps| {
        (
            gps.gps_latitude
                .and_then(|value| gps_coordinate(value, gps.gps_latitude_ref.as_deref(), "S")),
            gps.gps_longitude
                .and_then(|value| gps_coordinate(value, gps.gps_longitude_ref.as_deref(), "W")),
        )
    });
    CaptureMetadata {
        shutter_seconds: positive(exif.exposure_time),
        iso: exif
            .iso_speed
            .or_else(|| exif.iso_speed_ratings.map(u32::from))
            .unwrap_or(0) as f32,
        aperture: positive(exif.fnumber),
        focal_length_mm: positive(exif.focal_length),
        focus_distance_m: positive(exif.subject_distance),
        ev_compensation: signed(exif.exposure_bias),
        timestamp_ms: date.saturating_mul(1000),
        orientation: orientation.clamp(1, 8) as u8,
        gps_latitude,
        gps_longitude,
    }
}

fn orientation_number(orientation: Orientation) -> u16 {
    match orientation {
        Orientation::Normal | Orientation::Unknown => 1,
        Orientation::HorizontalFlip => 2,
        Orientation::Rotate180 => 3,
        Orientation::VerticalFlip => 4,
        Orientation::Transpose => 5,
        Orientation::Rotate90 => 6,
        Orientation::Transverse => 7,
        Orientation::Rotate270 => 8,
    }
}

fn gps_coordinate(value: [Rational; 3], reference: Option<&str>, negative: &str) -> Option<f64> {
    let degrees = value[0].as_f32() as f64;
    let minutes = value[1].as_f32() as f64;
    let seconds = value[2].as_f32() as f64;
    let coordinate = degrees + minutes / 60.0 + seconds / 3600.0;
    if !coordinate.is_finite() {
        return None;
    }
    Some(
        if reference.is_some_and(|value| value.starts_with(negative)) {
            -coordinate
        } else {
            coordinate
        },
    )
}

fn exif_date_seconds(value: &str) -> u64 {
    let bytes = value.as_bytes();
    if bytes.len() < 19
        || bytes[4] != b':'
        || bytes[7] != b':'
        || bytes[10] != b' '
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return 0;
    }
    let number = |start: usize, len: usize| -> Option<u32> {
        let end = start.checked_add(len)?;
        let digits = bytes.get(start..end)?;
        if !digits.iter().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        digits.iter().try_fold(0u32, |value, digit| {
            value.checked_mul(10)?.checked_add(u32::from(digit - b'0'))
        })
    };
    let parsed = (|| {
        Some((
            number(0, 4)?,
            number(5, 2)?,
            number(8, 2)?,
            number(11, 2)?,
            number(14, 2)?,
            number(17, 2)?,
        ))
    })();
    let Some((year, month, day, hour, minute, second)) = parsed else {
        return 0;
    };
    if year < 1970
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return 0;
    }
    let days = days_from_civil(year as i64, month, day);
    if days < 0 {
        return 0;
    }
    (days as u64)
        .saturating_mul(86_400)
        .saturating_add(u64::from(hour) * 3600 + u64::from(minute) * 60 + u64::from(second))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day = day as i64;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::raw_loader::load_raw_file;
    use crate::raster::RasterSourceKind;
    use rawler::exif::Exif;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/raw")
            .join(name)
    }

    fn direct_image(path: &Path) -> RawImage {
        let source = RawSource::new(path).unwrap();
        rawler::get_decoder(&source)
            .unwrap()
            .raw_image(&source, &RawDecodeParams::default(), false)
            .unwrap()
    }

    #[test]
    fn decodes_real_dng_samples_metadata_and_raster() {
        let path = fixture("gain-common.dng");
        let loaded = load_raw_file(&path).unwrap();
        assert_eq!((loaded.width, loaded.height), (64, 64));
        assert_eq!(loaded.camera_make, "Test");
        assert_eq!(loaded.camera_model, "Camera");
        assert_eq!(loaded.cfa_kind, CfaKind::BayerRggb);
        assert_eq!(loaded.raw_pixels.len(), 64 * 64);
        assert_eq!(loaded.white_level, 16_383);
        assert_eq!(loaded.bits_per_pixel, 16);
        assert!(loaded
            .wb_coeffs
            .iter()
            .all(|value| value.is_finite() && *value > 0.0));
        assert!(loaded
            .color_matrix
            .iter()
            .flatten()
            .all(|value| value.is_finite()));

        let direct = direct_image(&path);
        let RawImageData::Integer(expected) = direct.data else {
            panic!("expected integer fixture")
        };
        assert_eq!(&loaded.raw_pixels[..], expected.as_slice());

        let raster = loaded.to_raster_image(32).unwrap();
        assert_eq!((raster.width, raster.height), (32, 32));
        assert_eq!(raster.source_kind, RasterSourceKind::Raw);
        assert_eq!(raster.data.len(), 32 * 32 * 3);
        assert!(raster
            .data
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0));
        assert!(raster.data.iter().any(|value| *value > 0.0));
    }

    #[test]
    fn orientation_patch_remaps_samples_and_cfa_phase() {
        let path = fixture("warp.dng");
        let direct = direct_image(&path);
        let RawImageData::Integer(expected) = &direct.data else {
            panic!("expected integer fixture")
        };
        let RawPhotometricInterpretation::Cfa(config) = &direct.photometric else {
            panic!("expected CFA fixture")
        };
        let mut bytes = std::fs::read(&path).unwrap();
        patch_orientation(&mut bytes, 6);
        let directory = tempfile::tempdir().unwrap();
        let oriented = directory.path().join("oriented.dng");
        std::fs::write(&oriented, bytes).unwrap();

        let loaded = load_raw_file(&oriented).unwrap();
        assert_eq!((loaded.width, loaded.height), (64, 96));
        assert_eq!(loaded.capture_metadata.orientation, 6);
        assert_eq!(loaded.raw_pixels.len(), 64 * 96);
        for (x, y, source_x, source_y) in [
            (0, 0, 0, 63),
            (63, 0, 0, 0),
            (0, 95, 95, 63),
            (63, 95, 95, 0),
        ] {
            assert_eq!(
                loaded.raw_pixels[y * 64 + x],
                expected[source_y * 96 + source_x]
            );
            let (actual_x, actual_y) =
                Geometry::from_parts(96, 64, 0, 0, 96, 64, Orientation::Rotate90)
                    .unwrap()
                    .source(x, y);
            assert_eq!((actual_x, actual_y), (source_x, source_y));
            assert_eq!(
                loaded.cfa_kind.color_at(x, y),
                config.cfa.color_at(source_y, source_x)
            );
        }
    }

    #[test]
    fn metadata_adapter_reads_exif_and_gps() {
        let metadata = RawMetadata {
            exif: Exif {
                exposure_time: Some(Rational::new(1, 125)),
                fnumber: Some(Rational::new(28, 10)),
                iso_speed: Some(200),
                focal_length: Some(Rational::new(50, 1)),
                subject_distance: Some(Rational::new(2, 1)),
                exposure_bias: Some(SRational::new(-1, 2)),
                date_time_original: Some("2024:02:29 12:34:56".to_string()),
                orientation: Some(6),
                ..Exif::default()
            },
            ..RawMetadata::default()
        };
        let capture = capture_metadata(&metadata, Orientation::Normal);
        assert_eq!(capture.shutter_seconds, 1.0 / 125.0);
        assert_eq!(capture.aperture, 2.8);
        assert_eq!(capture.iso, 200.0);
        assert_eq!(capture.focal_length_mm, 50.0);
        assert_eq!(capture.focus_distance_m, 2.0);
        assert_eq!(capture.ev_compensation, -0.5);
        assert_eq!(capture.timestamp_ms, 1_709_210_096_000);
        assert_eq!(capture.orientation, 6);
    }

    #[test]
    fn geometry_rejects_out_of_bounds_crops() {
        assert!(Geometry::from_parts(64, 64, 60, 60, 10, 10, Orientation::Normal).is_err());
        assert_eq!(exif_date_seconds("not a date"), 0);
        assert_eq!(exif_date_seconds("1969:12:31 23:59:59"), 0);
        assert_eq!(exif_date_seconds("2023:02:29 12:00:00"), 0);
        assert_eq!(exif_date_seconds("2024x02x29 12:34:56"), 0);
    }

    fn patch_orientation(bytes: &mut [u8], orientation: u16) {
        assert_eq!(&bytes[0..2], b"II");
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(bytes[ifd..ifd + 2].try_into().unwrap()) as usize;
        for index in 0..count {
            let entry = ifd + 2 + index * 12;
            let tag = u16::from_le_bytes(bytes[entry..entry + 2].try_into().unwrap());
            if tag == 0x0112 {
                bytes[entry + 8..entry + 10].copy_from_slice(&orientation.to_le_bytes());
                return;
            }
        }
        panic!("orientation tag not found");
    }
}
