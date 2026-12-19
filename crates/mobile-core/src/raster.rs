use crate::color_math::{linear_srgb_to_rec2020, rec2020_to_linear_srgb, srgb_decode, srgb_encode};
use image::codecs::tiff::{TiffDecoder, TiffEncoder};
use image::{
    ColorType, DynamicImage, ExtendedColorType, GenericImageView, ImageDecoder, ImageEncoder,
    ImageFormat,
};
use std::io::Cursor;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RasterSourceKind {
    Raw,
    SceneRaster,
    #[default]
    Rendered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MasterSamples {
    Float32,
    Integer16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
    pub source_kind: RasterSourceKind,
}

#[derive(Debug, thiserror::Error)]
pub enum RasterError {
    #[error("Invalid image dimensions")]
    InvalidDimensions,
    #[error("Invalid image buffer length: expected {expected}, got {actual}")]
    InvalidBufferLength { expected: usize, actual: usize },
    #[error("Image decoding failed: {0}")]
    Decode(String),
    #[error("Image encoding failed: {0}")]
    Encode(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TiffTransfer {
    Srgb,
    LinearSrgb,
    LinearRec2020,
}

impl RasterImage {
    pub fn new(width: u32, height: u32, data: Vec<f32>) -> Result<Self, RasterError> {
        if width == 0 || height == 0 {
            return Err(RasterError::InvalidDimensions);
        }
        let expected = width as usize * height as usize * 3;
        if data.len() != expected {
            return Err(RasterError::InvalidBufferLength {
                expected,
                actual: data.len(),
            });
        }
        Ok(Self {
            width,
            height,
            data,
            source_kind: RasterSourceKind::Rendered,
        })
    }

    pub fn with_source_kind(mut self, source_kind: RasterSourceKind) -> Self {
        self.source_kind = source_kind;
        self
    }

    pub fn from_path(path: &Path, max_dimension: u32) -> Result<Self, RasterError> {
        let bytes = std::fs::read(path).map_err(|error| RasterError::Decode(error.to_string()))?;
        Self::from_bytes(&bytes, max_dimension)
    }

    pub fn from_bytes(bytes: &[u8], max_dimension: u32) -> Result<Self, RasterError> {
        if image::guess_format(bytes).ok() == Some(ImageFormat::Tiff) {
            return Self::from_tiff(bytes, max_dimension);
        }
        let image = image::load_from_memory(bytes)
            .map_err(|error| RasterError::Decode(error.to_string()))?;
        Self::from_dynamic(image, max_dimension)
    }

    fn from_tiff(bytes: &[u8], max_dimension: u32) -> Result<Self, RasterError> {
        let mut decoder = TiffDecoder::new(Cursor::new(bytes))
            .map_err(|error| RasterError::Decode(error.to_string()))?;
        let (width, height) = decoder.dimensions();
        let color_type = decoder.color_type();
        let icc = decoder
            .icc_profile()
            .map_err(|error| RasterError::Decode(error.to_string()))?;
        let rec2020 = icc.as_deref().is_some_and(crate::icc::is_linear_rec2020);
        let floating = matches!(color_type, ColorType::Rgb32F | ColorType::Rgba32F);
        if floating && icc.is_some() && !rec2020 {
            return Err(RasterError::Decode(
                "Floating-point TIFF has an unsupported ICC profile".to_string(),
            ));
        }
        let transfer = if rec2020 {
            TiffTransfer::LinearRec2020
        } else if floating {
            TiffTransfer::LinearSrgb
        } else {
            TiffTransfer::Srgb
        };
        let byte_len = usize::try_from(decoder.total_bytes())
            .map_err(|_| RasterError::Decode("TIFF is too large".to_string()))?;
        let mut raw = vec![0u8; byte_len];
        decoder
            .read_image(&mut raw)
            .map_err(|error| RasterError::Decode(error.to_string()))?;
        let channels = color_type.channel_count() as usize;
        let gray = !color_type.has_color();
        let mut data = match color_type {
            ColorType::L8 | ColorType::La8 | ColorType::Rgb8 | ColorType::Rgba8 => {
                decode_samples(&raw, channels, gray, transfer, |value| value as f32 / 255.0)
            }
            ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16 => {
                let samples: Vec<u16> = raw
                    .chunks_exact(2)
                    .map(|bytes| u16::from_ne_bytes([bytes[0], bytes[1]]))
                    .collect();
                decode_samples(&samples, channels, gray, transfer, |value| {
                    value as f32 / f32::from(u16::MAX)
                })
            }
            ColorType::Rgb32F | ColorType::Rgba32F => {
                let samples: Vec<f32> = raw
                    .chunks_exact(4)
                    .map(|bytes| f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                    .collect();
                decode_samples(&samples, channels, gray, transfer, |value| value)
            }
            _ => {
                return Err(RasterError::Decode(format!(
                    "Unsupported TIFF color type: {color_type:?}"
                )))
            }
        };
        if transfer == TiffTransfer::LinearRec2020 {
            for pixel in data.chunks_exact_mut(3) {
                let converted = rec2020_to_linear_srgb([pixel[0], pixel[1], pixel[2]]);
                pixel.copy_from_slice(&converted);
            }
        }
        let source_kind = if floating {
            RasterSourceKind::SceneRaster
        } else {
            RasterSourceKind::Rendered
        };
        Ok(Self::new(width, height, data)?
            .with_source_kind(source_kind)
            .resized(max_dimension))
    }

    pub fn from_dynamic(image: DynamicImage, max_dimension: u32) -> Result<Self, RasterError> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Err(RasterError::InvalidDimensions);
        }
        let source_kind = if matches!(
            image,
            DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_)
        ) {
            RasterSourceKind::SceneRaster
        } else {
            RasterSourceKind::Rendered
        };
        let image = if max_dimension > 0 && width.max(height) > max_dimension {
            let scale = max_dimension as f32 / width.max(height) as f32;
            let resized_width = (width as f32 * scale).round().max(1.0) as u32;
            let resized_height = (height as f32 * scale).round().max(1.0) as u32;
            image.resize_exact(
                resized_width,
                resized_height,
                image::imageops::FilterType::Lanczos3,
            )
        } else {
            image
        };
        let data = if source_kind == RasterSourceKind::SceneRaster {
            image
                .to_rgb32f()
                .pixels()
                .flat_map(|pixel| pixel.0)
                .collect()
        } else {
            image
                .to_rgb8()
                .pixels()
                .flat_map(|pixel| {
                    [
                        srgb_decode(pixel[0] as f32 / 255.0),
                        srgb_decode(pixel[1] as f32 / 255.0),
                        srgb_decode(pixel[2] as f32 / 255.0),
                    ]
                })
                .collect()
        };
        Self::new(image.width(), image.height(), data)
            .map(|image| image.with_source_kind(source_kind))
    }

    pub fn resized(&self, max_dimension: u32) -> Self {
        if max_dimension == 0 || self.width.max(self.height) <= max_dimension {
            return self.clone();
        }
        let scale = max_dimension as f32 / self.width.max(self.height) as f32;
        let width = (self.width as f32 * scale).round().max(1.0) as u32;
        let height = (self.height as f32 * scale).round().max(1.0) as u32;
        let mut data = vec![0.0; width as usize * height as usize * 3];
        for y in 0..height {
            let source_y = (y as f32 + 0.5) / scale - 0.5;
            for x in 0..width {
                let source_x = (x as f32 + 0.5) / scale - 0.5;
                let destination = (y as usize * width as usize + x as usize) * 3;
                for channel in 0..3 {
                    data[destination + channel] = self.sample_bilinear(source_x, source_y, channel);
                }
            }
        }
        Self {
            width,
            height,
            data,
            source_kind: self.source_kind,
        }
    }

    pub fn sample_bilinear(&self, x: f32, y: f32, channel: usize) -> f32 {
        let x = x.clamp(0.0, self.width.saturating_sub(1) as f32);
        let y = y.clamp(0.0, self.height.saturating_sub(1) as f32);
        let x0 = x.floor() as u32;
        let y0 = y.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let sample = |px: u32, py: u32| {
            self.data[(py as usize * self.width as usize + px as usize) * 3 + channel]
        };
        let top = sample(x0, y0) * (1.0 - fx) + sample(x1, y0) * fx;
        let bottom = sample(x0, y1) * (1.0 - fx) + sample(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    pub fn to_srgb_bytes(&self) -> Vec<u8> {
        self.data
            .iter()
            .map(|value| (srgb_encode(*value) * 255.0).round() as u8)
            .collect()
    }

    pub fn to_display_bytes(&self) -> Vec<u8> {
        let maximum = self.data.iter().copied().fold(0.0f32, f32::max).max(1.0);
        self.data
            .iter()
            .map(|value| {
                let mapped = if maximum > 1.0 {
                    *value / maximum
                } else {
                    *value
                };
                (srgb_encode(mapped) * 255.0).round() as u8
            })
            .collect()
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, RasterError> {
        self.encode(ImageFormat::Png)
    }

    pub fn encode_jpeg(&self, quality: u8) -> Result<Vec<u8>, RasterError> {
        let rgb = image::RgbImage::from_raw(self.width, self.height, self.to_display_bytes())
            .ok_or(RasterError::InvalidDimensions)?;
        let mut bytes = Cursor::new(Vec::new());
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality);
        ImageEncoder::write_image(
            encoder,
            rgb.as_raw(),
            self.width,
            self.height,
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| RasterError::Encode(error.to_string()))?;
        Ok(bytes.into_inner())
    }

    pub fn encode_tiff(&self, samples: MasterSamples) -> Result<Vec<u8>, RasterError> {
        if !self.data.iter().all(|value| value.is_finite()) {
            return Err(RasterError::Encode(
                "TIFF samples must be finite".to_string(),
            ));
        }
        let mut rec2020 = Vec::with_capacity(self.data.len());
        for pixel in self.data.chunks_exact(3) {
            let pixel = if samples == MasterSamples::Integer16 {
                [
                    pixel[0].clamp(0.0, 1.0),
                    pixel[1].clamp(0.0, 1.0),
                    pixel[2].clamp(0.0, 1.0),
                ]
            } else {
                [pixel[0], pixel[1], pixel[2]]
            };
            rec2020.extend_from_slice(&linear_srgb_to_rec2020(pixel));
        }
        let mut bytes = Cursor::new(Vec::new());
        let mut encoder = TiffEncoder::new(&mut bytes);
        encoder
            .set_icc_profile(crate::icc::linear_rec2020())
            .map_err(|error| RasterError::Encode(error.to_string()))?;
        match samples {
            MasterSamples::Float32 => {
                let raw: Vec<u8> = rec2020
                    .iter()
                    .flat_map(|value| value.to_ne_bytes())
                    .collect();
                encoder.write_image(&raw, self.width, self.height, ExtendedColorType::Rgb32F)
            }
            MasterSamples::Integer16 => {
                let raw: Vec<u8> = rec2020
                    .iter()
                    .map(|value| (value.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16)
                    .flat_map(|value| value.to_ne_bytes())
                    .collect();
                encoder.write_image(&raw, self.width, self.height, ExtendedColorType::Rgb16)
            }
        }
        .map_err(|error| RasterError::Encode(error.to_string()))?;
        Ok(bytes.into_inner())
    }

    fn encode(&self, format: ImageFormat) -> Result<Vec<u8>, RasterError> {
        let rgb = image::RgbImage::from_raw(self.width, self.height, self.to_display_bytes())
            .ok_or(RasterError::InvalidDimensions)?;
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(rgb)
            .write_to(&mut bytes, format)
            .map_err(|error| RasterError::Encode(error.to_string()))?;
        Ok(bytes.into_inner())
    }
}

fn decode_samples<T: Copy>(
    samples: &[T],
    channels: usize,
    gray: bool,
    transfer: TiffTransfer,
    normalize: impl Fn(T) -> f32,
) -> Vec<f32> {
    let mut data = Vec::with_capacity(samples.len() / channels * 3);
    for pixel in samples.chunks_exact(channels) {
        if gray {
            let value = decode_transfer(normalize(pixel[0]), transfer);
            data.extend_from_slice(&[value, value, value]);
        } else {
            for &sample in &pixel[..3] {
                data.push(decode_transfer(normalize(sample), transfer));
            }
        }
    }
    data
}

fn decode_transfer(value: f32, transfer: TiffTransfer) -> f32 {
    match transfer {
        TiffTransfer::Srgb => srgb_decode(value),
        TiffTransfer::LinearSrgb | TiffTransfer::LinearRec2020 => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> RasterImage {
        RasterImage::new(
            2,
            2,
            vec![
                0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.5, 0.25, 0.125, 0.1, 0.2, 0.3,
            ],
        )
        .unwrap()
    }

    #[test]
    fn validates_buffer_length() {
        assert!(matches!(
            RasterImage::new(2, 2, vec![0.0; 3]),
            Err(RasterError::InvalidBufferLength {
                expected: 12,
                actual: 3
            })
        ));
    }

    #[test]
    fn srgb_bytes_round_trip_through_png() {
        let source = image();
        let encoded = source.encode_png().unwrap();
        let decoded = RasterImage::from_bytes(&encoded, 0).unwrap();
        assert_eq!((decoded.width, decoded.height), (2, 2));
        assert_eq!(decoded.source_kind, RasterSourceKind::Rendered);
        for (actual, expected) in decoded.data.iter().zip(source.data.iter()) {
            assert!((actual - expected).abs() < 0.02);
        }
    }

    #[test]
    fn float_tiff_round_trip_preserves_hdr_and_rec2020_color() {
        let source = RasterImage::new(2, 1, vec![0.1, 0.2, 0.3, 2.0, 4.0, 0.5]).unwrap();
        let encoded = source.encode_tiff(MasterSamples::Float32).unwrap();
        let mut decoder = TiffDecoder::new(Cursor::new(&encoded)).unwrap();
        assert_eq!(decoder.color_type(), ColorType::Rgb32F);
        let icc = decoder.icc_profile().unwrap().unwrap();
        assert!(crate::icc::is_linear_rec2020(&icc));

        let decoded = RasterImage::from_bytes(&encoded, 0).unwrap();
        assert_eq!(decoded.source_kind, RasterSourceKind::SceneRaster);
        for (actual, expected) in decoded.data.iter().zip(&source.data) {
            assert!(
                (actual - expected).abs() < 0.00003,
                "{actual} != {expected}"
            );
        }
        assert!(decoded.data[3] > 1.0 && decoded.data[4] > 1.0);
    }

    #[test]
    fn integer_tiff_round_trip_preserves_linear_values_within_quantization() {
        let source = image();
        let encoded = source.encode_tiff(MasterSamples::Integer16).unwrap();
        let mut decoder = TiffDecoder::new(Cursor::new(&encoded)).unwrap();
        assert_eq!(decoder.color_type(), ColorType::Rgb16);
        assert!(crate::icc::is_linear_rec2020(
            &decoder.icc_profile().unwrap().unwrap()
        ));

        let decoded = RasterImage::from_bytes(&encoded, 0).unwrap();
        assert_eq!(decoded.source_kind, RasterSourceKind::Rendered);
        for (actual, expected) in decoded.data.iter().zip(&source.data) {
            assert!(
                (actual - expected).abs() < 0.00004,
                "{actual} != {expected}"
            );
        }
    }

    #[test]
    fn integer_tiff_clamps_display_referred_samples() {
        let source = RasterImage::new(1, 1, vec![-0.5, 0.5, 2.0]).unwrap();
        let encoded = source.encode_tiff(MasterSamples::Integer16).unwrap();
        let decoded = RasterImage::from_bytes(&encoded, 0).unwrap();
        assert!(decoded.data[0].abs() < 0.00004);
        assert!((decoded.data[1] - 0.5).abs() < 0.00004);
        assert!((decoded.data[2] - 1.0).abs() < 0.00004);
    }

    #[test]
    fn tiff_encoding_rejects_non_finite_samples() {
        let source = RasterImage::new(1, 1, vec![0.0, f32::NAN, 1.0]).unwrap();
        assert!(matches!(
            source.encode_tiff(MasterSamples::Float32),
            Err(RasterError::Encode(_))
        ));
    }

    #[test]
    fn resize_preserves_dimensions_finite_values_and_source_kind() {
        let source = image().with_source_kind(RasterSourceKind::SceneRaster);
        let resized = source.resized(1);
        assert_eq!((resized.width, resized.height), (1, 1));
        assert_eq!(resized.data.len(), 3);
        assert!(resized.data.iter().all(|value| value.is_finite()));
        assert_eq!(resized.source_kind, RasterSourceKind::SceneRaster);
    }

    #[test]
    fn display_bytes_compress_hdr_without_changing_normal_white() {
        let mut hdr = image();
        hdr.data[3] = 4.0;
        hdr.data[4] = 4.0;
        hdr.data[5] = 4.0;
        let bytes = hdr.to_display_bytes();
        assert_eq!(bytes.len(), 12);
        assert_eq!(&bytes[3..6], &[255, 255, 255]);
    }
}
