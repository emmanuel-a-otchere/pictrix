use crate::color_math::{srgb_decode, srgb_encode};
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::io::Cursor;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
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
        })
    }

    pub fn from_path(path: &Path, max_dimension: u32) -> Result<Self, RasterError> {
        let image = image::open(path).map_err(|error| RasterError::Decode(error.to_string()))?;
        Self::from_dynamic(image, max_dimension)
    }

    pub fn from_bytes(bytes: &[u8], max_dimension: u32) -> Result<Self, RasterError> {
        let image = image::load_from_memory(bytes)
            .map_err(|error| RasterError::Decode(error.to_string()))?;
        Self::from_dynamic(image, max_dimension)
    }

    pub fn from_dynamic(image: DynamicImage, max_dimension: u32) -> Result<Self, RasterError> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Err(RasterError::InvalidDimensions);
        }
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
        let rgb = image.to_rgb8();
        let data = rgb
            .pixels()
            .flat_map(|pixel| {
                [
                    srgb_decode(pixel[0] as f32 / 255.0),
                    srgb_decode(pixel[1] as f32 / 255.0),
                    srgb_decode(pixel[2] as f32 / 255.0),
                ]
            })
            .collect();
        Self::new(image.width(), image.height(), data)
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
        image::ImageEncoder::write_image(
            encoder,
            rgb.as_raw(),
            self.width,
            self.height,
            image::ExtendedColorType::Rgb8,
        )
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
        for (actual, expected) in decoded.data.iter().zip(source.data.iter()) {
            assert!((actual - expected).abs() < 0.02);
        }
    }

    #[test]
    fn resize_preserves_dimensions_and_finite_values() {
        let resized = image().resized(1);
        assert_eq!((resized.width, resized.height), (1, 1));
        assert_eq!(resized.data.len(), 3);
        assert!(resized.data.iter().all(|value| value.is_finite()));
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
