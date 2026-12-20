use super::{
    camera_color_matrix_to_d50, fold_camera_rows, is_raw_extension, CaptureMetadata, CfaKind,
    ColorIlluminant, LoadedRaw, RawDecoder, RawError, SensorSamples, D65_XYZ, DNG_PCS_D50_XYZ,
};
use crate::matrix::{Matrix3, IDENTITY3};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::path::Path;

const MAX_RAW_FILE_BYTES: u64 = 2_000_000_000;
const MAX_RAW_EDGE: usize = 32_768;
const MAX_RAW_PIXELS: usize = 200_000_000;
const MAX_PITCH_PADDING: usize = 4096;
const MAX_PITCH_ALLOCATION: usize = MAX_RAW_PIXELS * 2 + 64 * 1024 * 1024;
const SHIM_INVALID_ARGUMENT: i32 = 1;
const SHIM_INVALID_BUFFER: i32 = 2;
const SHIM_UNSUPPORTED_CFA: i32 = 3;
const LIBRAW_FILE_UNSUPPORTED: i32 = -2;

pub struct LibRawDecoder;

impl RawDecoder for LibRawDecoder {
    fn can_decode(&self, path: &Path) -> bool {
        is_raw_extension(path)
    }

    fn decode(&self, path: &Path) -> Result<LoadedRaw, RawError> {
        decode_file(path)
    }

    fn name(&self) -> &'static str {
        "libraw"
    }
}

fn decode_file(path: &Path) -> Result<LoadedRaw, RawError> {
    validate_file(path)?;
    let context = LibRawContext::new()?;
    context.open(path)?;
    let header = context.read_header()?;
    let geometry = Geometry::new(&header)?;
    validate_header(&header, &geometry)?;
    let cfa_kind = match_cfa(&header, &geometry)?;
    let monochrome = cfa_kind == CfaKind::Monochrome;
    context.unpack()?;
    let unpacked = context.read_header()?;
    let unpacked_geometry = Geometry::new(&unpacked)?;
    validate_header(&unpacked, &unpacked_geometry)?;
    if geometry_tuple(&unpacked) != geometry_tuple(&header)
        || match_cfa(&unpacked, &unpacked_geometry)? != cfa_kind
    {
        return Err(RawError::DecodeFailed(
            "LibRaw geometry or CFA changed during unpack".to_string(),
        ));
    }
    let color_matrix = if monochrome {
        IDENTITY3
    } else {
        camera_color_matrix(&unpacked)?
    };
    let samples = context.copy_samples(&unpacked)?;
    adapt(unpacked, geometry, cfa_kind, color_matrix, samples)
}

fn validate_file(path: &Path) -> Result<(), RawError> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            RawError::NotFound(path.display().to_string())
        } else {
            RawError::Io(error)
        }
    })?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(RawError::RefusedFormat(format!(
            "RAW input {} is not a non-empty regular file",
            path.display()
        )));
    }
    if metadata.len() > MAX_RAW_FILE_BYTES {
        return Err(RawError::RefusedFormat(format!(
            "RAW file {} exceeds the {MAX_RAW_FILE_BYTES} byte limit",
            path.display()
        )));
    }
    Ok(())
}

struct LibRawContext {
    raw: *mut c_void,
}

impl LibRawContext {
    fn new() -> Result<Self, RawError> {
        let raw = unsafe { ffi::pictrix_libraw_init() };
        if raw.is_null() {
            Err(RawError::DecodeFailed(
                "libraw_init returned a null context".to_string(),
            ))
        } else {
            Ok(Self { raw })
        }
    }

    fn open(&self, path: &Path) -> Result<(), RawError> {
        #[cfg(not(windows))]
        let result = {
            use std::os::unix::ffi::OsStrExt;
            let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| {
                RawError::RefusedFormat("RAW path contains an interior NUL byte".to_string())
            })?;
            unsafe { ffi::pictrix_libraw_open(self.raw, path.as_ptr()) }
        };
        #[cfg(windows)]
        let result = {
            use std::os::windows::ffi::OsStrExt;
            let wide = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect::<Vec<_>>();
            if wide.contains(&0) {
                return Err(RawError::RefusedFormat(
                    "RAW path contains an interior NUL code unit".to_string(),
                ));
            }
            unsafe { ffi::pictrix_libraw_open_wide(self.raw, wide.as_ptr()) }
        };
        check_code(result, "open RAW file")
    }

    fn read_header(&self) -> Result<ffi::PictrixLibRawHeader, RawError> {
        let native_size = unsafe { ffi::pictrix_libraw_header_size() };
        if native_size != std::mem::size_of::<ffi::PictrixLibRawHeader>() {
            return Err(RawError::DecodeFailed(format!(
                "LibRaw shim ABI mismatch: C header is {native_size} bytes, Rust header is {} bytes",
                std::mem::size_of::<ffi::PictrixLibRawHeader>()
            )));
        }
        let mut header: ffi::PictrixLibRawHeader = unsafe { std::mem::zeroed() };
        check_code(
            unsafe { ffi::pictrix_libraw_read_header(self.raw, &mut header) },
            "read RAW header",
        )?;
        Ok(header)
    }

    fn unpack(&self) -> Result<(), RawError> {
        check_code(
            unsafe { ffi::pictrix_libraw_unpack(self.raw) },
            "unpack RAW file",
        )
    }

    fn copy_samples(&self, header: &ffi::PictrixLibRawHeader) -> Result<Vec<u16>, RawError> {
        let width = header.raw_width as usize;
        let height = header.raw_height as usize;
        let length = width
            .checked_mul(height)
            .ok_or_else(|| RawError::RefusedFormat("LibRaw sample count overflow".to_string()))?;
        let mut samples = Vec::new();
        samples.try_reserve_exact(length).map_err(|error| {
            RawError::DecodeFailed(format!("could not allocate LibRaw samples: {error}"))
        })?;
        samples.resize(length, 0);
        check_code(
            unsafe {
                ffi::pictrix_libraw_copy_samples(self.raw, samples.as_mut_ptr(), length, width)
            },
            "copy LibRaw samples",
        )?;
        Ok(samples)
    }
}

impl Drop for LibRawContext {
    fn drop(&mut self) {
        unsafe { ffi::pictrix_libraw_close(self.raw) }
    }
}

fn check_code(code: i32, action: &str) -> Result<(), RawError> {
    match code {
        0 => Ok(()),
        SHIM_UNSUPPORTED_CFA => Err(RawError::RefusedFormat(
            "LibRaw reported an unsupported CFA layout".to_string(),
        )),
        SHIM_INVALID_ARGUMENT | SHIM_INVALID_BUFFER => Err(RawError::DecodeFailed(format!(
            "{action}: invalid LibRaw shim buffer or argument (code {code})"
        ))),
        LIBRAW_FILE_UNSUPPORTED => Err(RawError::UnsupportedFormat(format!(
            "{action}: {}",
            error_message(code)
        ))),
        _ if code > 0 => Err(RawError::DecodeFailed(format!(
            "{action}: LibRaw shim error {code}"
        ))),
        _ => Err(RawError::DecodeFailed(format!(
            "{action}: {}",
            error_message(code)
        ))),
    }
}

fn error_message(code: i32) -> String {
    unsafe { CStr::from_ptr(ffi::pictrix_libraw_error_message(code)) }
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone, Copy)]
struct Geometry {
    sensor_width: usize,
    sensor_height: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    flip: i32,
}

impl Geometry {
    fn new(header: &ffi::PictrixLibRawHeader) -> Result<Self, RawError> {
        let geometry = Self {
            sensor_width: header.raw_width as usize,
            sensor_height: header.raw_height as usize,
            x: header.left_margin as usize,
            y: header.top_margin as usize,
            width: header.width as usize,
            height: header.height as usize,
            flip: header.flip,
        };
        validate_dimensions(geometry.sensor_width, geometry.sensor_height)?;
        validate_dimensions(geometry.output_width(), geometry.output_height())?;
        if !matches!(geometry.flip, 0 | 3 | 5 | 6) {
            return Err(RawError::RefusedFormat(format!(
                "Unsupported LibRaw orientation code {}",
                geometry.flip
            )));
        }
        if geometry.width == 0
            || geometry.height == 0
            || geometry
                .x
                .checked_add(geometry.width)
                .is_none_or(|right| right > geometry.sensor_width)
            || geometry
                .y
                .checked_add(geometry.height)
                .is_none_or(|bottom| bottom > geometry.sensor_height)
        {
            return Err(RawError::RefusedFormat(
                "LibRaw active area is outside the sensor bounds".to_string(),
            ));
        }
        Ok(geometry)
    }

    fn output_width(&self) -> usize {
        if matches!(self.flip, 5 | 6) {
            self.height
        } else {
            self.width
        }
    }

    fn output_height(&self) -> usize {
        if matches!(self.flip, 5 | 6) {
            self.width
        } else {
            self.height
        }
    }

    fn source(&self, x: usize, y: usize) -> (usize, usize) {
        let (x, y) = match self.flip {
            3 => (self.width - 1 - x, self.height - 1 - y),
            5 => (self.width - 1 - y, x),
            6 => (y, self.height - 1 - x),
            _ => (x, y),
        };
        (self.x + x, self.y + y)
    }
}

fn geometry_tuple(header: &ffi::PictrixLibRawHeader) -> (u32, u32, u32, u32, u32, u32, i32) {
    (
        header.raw_width,
        header.raw_height,
        header.width,
        header.height,
        header.left_margin,
        header.top_margin,
        header.flip,
    )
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

fn validate_header(header: &ffi::PictrixLibRawHeader, geometry: &Geometry) -> Result<(), RawError> {
    if !header.pixel_aspect.is_finite()
        || header.pixel_aspect <= 0.0
        || (header.pixel_aspect - 1.0).abs() > 1e-6
    {
        return Err(RawError::RefusedFormat(format!(
            "LibRaw pixel aspect {} requires unsupported resampling",
            header.pixel_aspect
        )));
    }
    if header.raw_bps == 0 || header.raw_bps > 16 {
        return Err(RawError::RefusedFormat(format!(
            "LibRaw bit depth {} is not supported by 16-bit SensorSamples",
            header.raw_bps
        )));
    }
    if header.patterned_black != 0 {
        return Err(RawError::RefusedFormat(
            "Patterned LibRaw black levels are not supported by LoadedRaw".to_string(),
        ));
    }
    let row_bytes = geometry
        .sensor_width
        .checked_mul(std::mem::size_of::<u16>())
        .ok_or_else(|| RawError::RefusedFormat("LibRaw row size overflow".to_string()))?;
    let pitch = if header.raw_pitch == 0 {
        row_bytes
    } else {
        header.raw_pitch as usize
    };
    if pitch < row_bytes
        || pitch > row_bytes.saturating_add(MAX_PITCH_PADDING)
        || pitch % std::mem::size_of::<u16>() != 0
    {
        return Err(RawError::RefusedFormat(format!(
            "LibRaw raw pitch {pitch} is invalid for row size {row_bytes}"
        )));
    }
    let allocation = pitch
        .checked_mul(geometry.sensor_height)
        .ok_or_else(|| RawError::RefusedFormat("LibRaw pitch allocation overflow".to_string()))?;
    if allocation > MAX_PITCH_ALLOCATION {
        return Err(RawError::RefusedFormat(
            "LibRaw pitched sample allocation exceeds the safe limit".to_string(),
        ));
    }
    Ok(())
}

fn physical_channel(
    header: &ffi::PictrixLibRawHeader,
    x: usize,
    y: usize,
) -> Result<usize, RawError> {
    let period = header.cfa_period as usize;
    if !matches!(period, 1 | 2 | 6) {
        return Err(RawError::RefusedFormat(format!(
            "Unsupported LibRaw CFA period {period}"
        )));
    }
    let index = (y % period) * period + x % period;
    let channel = header.cfa_channels.get(index).copied().unwrap_or(u8::MAX) as usize;
    if channel >= 4 {
        return Err(RawError::RefusedFormat(
            "LibRaw returned an invalid physical CFA channel".to_string(),
        ));
    }
    Ok(channel)
}

fn physical_color(
    header: &ffi::PictrixLibRawHeader,
    x: usize,
    y: usize,
) -> Result<usize, RawError> {
    let channel = physical_channel(header, x, y)?;
    match header.cdesc[channel] as u8 {
        b'R' | b'r' => Ok(0),
        b'G' | b'g' => Ok(1),
        b'B' | b'b' => Ok(2),
        other => Err(RawError::RefusedFormat(format!(
            "Unsupported LibRaw CFA descriptor {:?}",
            char::from(other)
        ))),
    }
}

fn match_cfa(header: &ffi::PictrixLibRawHeader, geometry: &Geometry) -> Result<CfaKind, RawError> {
    let period = header.cfa_period as usize;
    if header.filters == 0 && header.colors == 1 && period == 1 {
        if physical_color(header, 0, 0)? == CfaKind::Monochrome.color_at(0, 0) {
            return Ok(CfaKind::Monochrome);
        }
        return Err(RawError::RefusedFormat(
            "LibRaw monochrome CFA descriptor is invalid".to_string(),
        ));
    }
    for candidate in [
        CfaKind::BayerRggb,
        CfaKind::BayerBggr,
        CfaKind::BayerGrbg,
        CfaKind::BayerGbrg,
        CfaKind::XTrans,
    ] {
        if candidate.period() != period
            || geometry.output_width() < period
            || geometry.output_height() < period
        {
            continue;
        }
        let matches = (0..period).all(|y| {
            (0..period).all(|x| {
                let (source_x, source_y) = geometry.source(x, y);
                physical_color(header, source_x, source_y)
                    .is_ok_and(|color| color == candidate.color_at(x, y))
            })
        });
        if matches {
            return Ok(candidate);
        }
    }
    Err(RawError::RefusedFormat(
        "LibRaw CFA pattern or oriented CFA phase is not supported".to_string(),
    ))
}

fn adapt(
    header: ffi::PictrixLibRawHeader,
    geometry: Geometry,
    cfa_kind: CfaKind,
    color_matrix: Matrix3,
    samples: Vec<u16>,
) -> Result<LoadedRaw, RawError> {
    let expected = geometry.sensor_width * geometry.sensor_height;
    if samples.len() != expected {
        return Err(RawError::DecodeFailed(format!(
            "LibRaw returned {} samples, expected {expected}",
            samples.len()
        )));
    }
    let wb = selected_white_balance(&header)?;
    let mut output = Vec::with_capacity(geometry.output_width() * geometry.output_height());
    let mut black_levels = [0.0f32; 4];
    let mut black_seen = [false; 4];
    let mut wb_sums = [0.0f32; 4];
    let mut wb_counts = [0usize; 4];
    for y in 0..geometry.output_height() {
        for x in 0..geometry.output_width() {
            let (source_x, source_y) = geometry.source(x, y);
            output.push(samples[source_y * geometry.sensor_width + source_x]);
            let physical = physical_channel(&header, source_x, source_y)?;
            let canonical = cfa_kind.channel_at(x, y);
            let black = header.black as f32 + header.cblack[physical] as f32;
            if black_seen[canonical] && (black_levels[canonical] - black).abs() > 1e-4 {
                return Err(RawError::RefusedFormat(
                    "LibRaw black levels do not match the oriented CFA channels".to_string(),
                ));
            }
            black_levels[canonical] = black;
            black_seen[canonical] = true;
            wb_sums[canonical] += wb[physical];
            wb_counts[canonical] += 1;
        }
    }
    let mut wb_coeffs = [1.0f32; 4];
    for channel in 0..4 {
        if wb_counts[channel] > 0 {
            wb_coeffs[channel] = wb_sums[channel] / wb_counts[channel] as f32;
        }
    }
    let green_values = [1, 3]
        .into_iter()
        .filter(|channel| wb_counts[*channel] > 0)
        .map(|channel| wb_coeffs[channel])
        .collect::<Vec<_>>();
    let green_reference = if green_values.is_empty() {
        1.0
    } else {
        green_values.iter().sum::<f32>() / green_values.len() as f32
    };
    if !green_reference.is_finite() || green_reference <= 0.0 {
        return Err(RawError::RefusedFormat(
            "LibRaw green white balance is invalid".to_string(),
        ));
    }
    for channel in 0..4 {
        if wb_counts[channel] > 0 {
            wb_coeffs[channel] /= green_reference;
            if !wb_coeffs[channel].is_finite() || wb_coeffs[channel] <= 0.0 {
                return Err(RawError::RefusedFormat(
                    "LibRaw white balance is invalid".to_string(),
                ));
            }
        }
    }
    let white_level = white_level(&header, &black_levels)?;
    let capture_metadata = capture_metadata(&header);
    Ok(LoadedRaw {
        width: geometry.output_width() as u32,
        height: geometry.output_height() as u32,
        camera_make: text(&header.make),
        camera_model: text(&header.model),
        lens_make: text(&header.lens_make),
        lens_model: text(&header.lens_model),
        focal_length: positive(header.focal_len),
        aperture: positive(header.aperture),
        focus_distance: 0.0,
        capture_metadata,
        cfa_kind,
        raw_pixels: SensorSamples::new(output),
        wb_coeffs,
        black_levels,
        white_level,
        color_matrix,
        bits_per_pixel: header.raw_bps as u8,
    })
}

fn selected_white_balance(header: &ffi::PictrixLibRawHeader) -> Result<[f32; 4], RawError> {
    if header.filters == 0 && header.colors == 1 {
        return Ok([1.0; 4]);
    }
    let mut selected = [1.0f32; 4];
    for channel in 0..3 {
        let camera = header.cam_mul[channel];
        let preview = header.pre_mul[channel];
        selected[channel] = if camera.is_finite() && camera > 0.0 {
            camera
        } else if preview.is_finite() && preview > 0.0 {
            preview
        } else {
            return daylight_white_balance(header);
        };
    }
    let camera = header.cam_mul[3];
    let preview = header.pre_mul[3];
    selected[3] = if camera.is_finite() && camera > 0.0 {
        camera
    } else if preview.is_finite() && preview > 0.0 {
        preview
    } else {
        selected[1]
    };
    Ok(selected)
}

fn daylight_white_balance(header: &ffi::PictrixLibRawHeader) -> Result<[f32; 4], RawError> {
    let (rows, illuminant) = selected_camera_rows(header)?;
    let xyz_to_cam = fold_camera_rows(rows);
    let white = match illuminant {
        ColorIlluminant::D50 => DNG_PCS_D50_XYZ,
        ColorIlluminant::D65 => D65_XYZ,
    };
    let mut wb = [1.0f32; 4];
    for channel in 0..3 {
        let row = xyz_to_cam[channel];
        let response = row[0] * white[0] + row[1] * white[1] + row[2] * white[2];
        if !response.is_finite() || response <= 0.0 {
            return Err(RawError::RefusedFormat(
                "LibRaw daylight white balance is invalid".to_string(),
            ));
        }
        wb[channel] = 1.0 / response;
    }
    wb[3] = wb[1];
    Ok(wb)
}

fn white_level(
    header: &ffi::PictrixLibRawHeader,
    black_levels: &[f32; 4],
) -> Result<u32, RawError> {
    let maximum = if header.maximum > 0 {
        header.maximum
    } else {
        let levels = header
            .linear_max
            .iter()
            .copied()
            .filter(|value| *value > 0)
            .collect::<Vec<_>>();
        if levels.is_empty() {
            65_535
        } else if levels.iter().any(|value| *value != levels[0]) {
            return Err(RawError::RefusedFormat(
                "LibRaw per-channel white levels are not supported without a shared maximum"
                    .to_string(),
            ));
        } else {
            u32::try_from(levels[0]).map_err(|_| {
                RawError::RefusedFormat("LibRaw white level is out of range".to_string())
            })?
        }
    };
    if maximum == 0
        || maximum > u32::from(u16::MAX)
        || black_levels.iter().any(|black| *black >= maximum as f32)
    {
        return Err(RawError::RefusedFormat(
            "LibRaw white level must exceed every black level and fit 16 bits".to_string(),
        ));
    }
    Ok(maximum)
}

fn selected_camera_rows(
    header: &ffi::PictrixLibRawHeader,
) -> Result<([[f32; 3]; 4], ColorIlluminant), RawError> {
    let (source, illuminant) = if header.cam_xyz.iter().flatten().any(|value| *value != 0.0) {
        (header.cam_xyz, ColorIlluminant::D65)
    } else {
        [(23, ColorIlluminant::D50), (21, ColorIlluminant::D65)]
            .into_iter()
            .find_map(|(code, illuminant)| {
                (0..2)
                    .find(|index| {
                        header.dng_illuminant[*index] == code
                            && header.dng_colormatrix[*index]
                                .iter()
                                .flatten()
                                .any(|value| *value != 0.0)
                    })
                    .map(|index| (header.dng_colormatrix[index], illuminant))
            })
            .ok_or_else(|| {
                RawError::RefusedFormat(
                    "LibRaw has no camera color matrix with D50 or D65 illumination".to_string(),
                )
            })?
    };
    let mut rows = [[0.0f32; 3]; 4];
    let mut red = false;
    let mut blue = false;
    let mut greens = 0usize;
    for physical in 0..4 {
        let target = match header.cdesc[physical] as u8 {
            b'R' | b'r' => {
                red = true;
                0
            }
            b'B' | b'b' => {
                blue = true;
                2
            }
            b'G' | b'g' => {
                let target = if greens == 0 { 1 } else { 3 };
                greens += 1;
                target
            }
            other => {
                return Err(RawError::RefusedFormat(format!(
                    "Unsupported LibRaw color descriptor {:?}",
                    char::from(other)
                )))
            }
        };
        if target < 4 {
            rows[target] = source[physical];
        }
    }
    if !red || !blue || greens == 0 || greens > 2 {
        return Err(RawError::RefusedFormat(
            "LibRaw camera color channels are not RGB".to_string(),
        ));
    }
    if greens == 1 {
        rows[3] = rows[1];
    }
    Ok((rows, illuminant))
}

fn camera_color_matrix(header: &ffi::PictrixLibRawHeader) -> Result<Matrix3, RawError> {
    let (rows, illuminant) = selected_camera_rows(header)?;
    camera_color_matrix_to_d50(fold_camera_rows(rows), illuminant)
}

fn positive(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn text(value: &[c_char]) -> String {
    let bytes = value
        .iter()
        .map(|character| *character as u8)
        .take_while(|byte| *byte != 0)
        .collect::<Vec<_>>();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

fn capture_metadata(header: &ffi::PictrixLibRawHeader) -> CaptureMetadata {
    let orientation = match header.flip {
        3 => 3,
        5 => 8,
        6 => 6,
        _ => 1,
    };
    let timestamp_ms = u64::try_from(header.timestamp)
        .unwrap_or(0)
        .saturating_mul(1000);
    let (gps_latitude, gps_longitude) = if header.gps_parsed == 0 {
        (None, None)
    } else {
        (
            gps_coordinate(header.gps_latitude, header.gps_latitude_ref as u8, b'S'),
            gps_coordinate(header.gps_longitude, header.gps_longitude_ref as u8, b'W'),
        )
    };
    CaptureMetadata {
        shutter_seconds: positive(header.shutter),
        iso: positive(header.iso_speed),
        aperture: positive(header.aperture),
        focal_length_mm: positive(header.focal_len),
        focus_distance_m: 0.0,
        ev_compensation: 0.0,
        timestamp_ms,
        orientation,
        gps_latitude,
        gps_longitude,
    }
}

fn gps_coordinate(value: [f32; 3], reference: u8, negative: u8) -> Option<f64> {
    let coordinate = value[0] as f64 + value[1] as f64 / 60.0 + value[2] as f64 / 3600.0;
    if !coordinate.is_finite() {
        return None;
    }
    Some(if reference == negative {
        -coordinate
    } else {
        coordinate
    })
}

#[allow(dead_code, non_camel_case_types, non_snake_case)]
mod ffi {
    use super::{c_char, c_void};

    #[repr(C)]
    pub struct PictrixLibRawHeader {
        pub raw_width: u32,
        pub raw_height: u32,
        pub width: u32,
        pub height: u32,
        pub left_margin: u32,
        pub top_margin: u32,
        pub raw_pitch: u32,
        pub flip: i32,
        pub pixel_aspect: f64,
        pub filters: u32,
        pub colors: i32,
        pub cfa_period: u32,
        pub cfa_channels: [u8; 36],
        pub cdesc: [c_char; 4],
        pub make: [c_char; 128],
        pub model: [c_char; 128],
        pub lens_make: [c_char; 128],
        pub lens_model: [c_char; 128],
        pub iso_speed: f32,
        pub shutter: f32,
        pub aperture: f32,
        pub focal_len: f32,
        pub timestamp: i64,
        pub gps_latitude: [f32; 3],
        pub gps_longitude: [f32; 3],
        pub gps_latitude_ref: c_char,
        pub gps_longitude_ref: c_char,
        pub gps_parsed: c_char,
        pub black: u32,
        pub cblack: [u32; 4],
        pub patterned_black: u32,
        pub maximum: u32,
        pub linear_max: [i64; 4],
        pub cam_mul: [f32; 4],
        pub pre_mul: [f32; 4],
        pub cam_xyz: [[f32; 3]; 4],
        pub dng_illuminant: [u16; 2],
        pub dng_colormatrix: [[[f32; 3]; 4]; 2],
        pub raw_bps: u32,
    }

    extern "C" {
        pub fn pictrix_libraw_header_size() -> usize;
        pub fn pictrix_libraw_init() -> *mut c_void;
        pub fn pictrix_libraw_close(context: *mut c_void);
        pub fn pictrix_libraw_open(context: *mut c_void, path: *const c_char) -> i32;
        #[cfg(windows)]
        pub fn pictrix_libraw_open_wide(context: *mut c_void, path: *const u16) -> i32;
        pub fn pictrix_libraw_read_header(
            context: *mut c_void,
            header: *mut PictrixLibRawHeader,
        ) -> i32;
        pub fn pictrix_libraw_unpack(context: *mut c_void) -> i32;
        pub fn pictrix_libraw_copy_samples(
            context: *mut c_void,
            destination: *mut u16,
            capacity: usize,
            row_samples: usize,
        ) -> i32;
        pub fn pictrix_libraw_error_message(code: i32) -> *const c_char;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::raw_loader::RawlerDecoder;
    use crate::raster::RasterSourceKind;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/raw")
            .join(name)
    }

    #[test]
    fn decodes_the_same_real_dng_samples_as_rawler() {
        let path = fixture("gain-common.dng");
        let expected = RawlerDecoder.decode(&path).unwrap();
        let loaded = LibRawDecoder.decode(&path).unwrap();
        assert_eq!(
            (loaded.width, loaded.height),
            (expected.width, expected.height)
        );
        assert_eq!(loaded.cfa_kind, expected.cfa_kind);
        assert_eq!(&loaded.raw_pixels[..], &expected.raw_pixels[..]);
        assert_eq!(loaded.camera_make, expected.camera_make);
        assert_eq!(loaded.camera_model, expected.camera_model);
        assert_eq!(loaded.wb_coeffs, expected.wb_coeffs);
        assert_eq!(loaded.black_levels, expected.black_levels);
        assert_eq!(loaded.white_level, expected.white_level);
        assert_eq!(loaded.color_matrix, expected.color_matrix);
        assert_eq!(loaded.bits_per_pixel, expected.bits_per_pixel);
        let raster = loaded.to_raster_image(32).unwrap();
        assert_eq!(raster.source_kind, RasterSourceKind::Raw);
        assert!(raster
            .data
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0));
    }

    #[test]
    fn oriented_dng_matches_rawler_samples_and_dimensions() {
        let path = fixture("warp.dng");
        for orientation in 1..=8 {
            let mut bytes = std::fs::read(&path).unwrap();
            patch_orientation(&mut bytes, orientation);
            let directory = tempfile::tempdir().unwrap();
            let oriented = directory.path().join("oriented.dng");
            std::fs::write(&oriented, bytes).unwrap();
            let expected = RawlerDecoder.decode(&oriented).unwrap();
            match LibRawDecoder.decode(&oriented) {
                Ok(loaded) => {
                    assert_eq!(
                        (loaded.width, loaded.height),
                        (expected.width, expected.height),
                        "orientation {orientation} dimensions"
                    );
                    assert_eq!(loaded.cfa_kind, expected.cfa_kind);
                    assert_eq!(
                        &loaded.raw_pixels[..],
                        &expected.raw_pixels[..],
                        "orientation {orientation} samples"
                    );
                    assert_eq!(loaded.capture_metadata.orientation, orientation as u8);
                }
                Err(error) => assert!(
                    matches!(orientation, 2 | 4 | 5 | 7),
                    "orientation {orientation} was unexpectedly rejected: {error}"
                ),
            }
        }
    }

    #[test]
    fn invalid_raw_is_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("broken.dng");
        std::fs::write(&path, b"not a raw image").unwrap();
        assert!(LibRawDecoder.decode(&path).is_err());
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
