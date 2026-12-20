use super::raw_loader::{is_raw_extension, load_raw_file, CaptureMetadata, RawError};
use crate::raster::{RasterError, RasterImage};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct LoadedImage {
    pub raster: RasterImage,
    pub capture_metadata: Option<CaptureMetadata>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageLoadError {
    #[error(transparent)]
    Raw(#[from] RawError),
    #[error(transparent)]
    Raster(#[from] RasterError),
}

pub fn load_image(path: &Path, max_dimension: u32) -> Result<LoadedImage, ImageLoadError> {
    if is_raw_extension(path) {
        let raw = load_raw_file(path)?;
        let capture_metadata = raw.capture_metadata.clone();
        let raster = raw.to_raster_image(max_dimension)?;
        Ok(LoadedImage {
            raster,
            capture_metadata: Some(capture_metadata),
        })
    } else {
        Ok(LoadedImage {
            raster: RasterImage::from_path(path, max_dimension)?,
            capture_metadata: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::RasterSourceKind;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/raw")
            .join(name)
    }

    #[test]
    fn loads_raw_pixels_and_capture_metadata_together() {
        let loaded = load_image(&fixture("gain-common.dng"), 32).unwrap();
        assert_eq!((loaded.raster.width, loaded.raster.height), (32, 32));
        assert_eq!(loaded.raster.source_kind, RasterSourceKind::Raw);
        assert!(loaded.capture_metadata.is_some());
    }

    #[test]
    fn loads_rendered_images_without_inventing_capture_metadata() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pixel.png");
        let image = RasterImage::new(1, 1, vec![0.25, 0.5, 0.75]).unwrap();
        std::fs::write(&path, image.encode_png().unwrap()).unwrap();
        let loaded = load_image(&path, 32).unwrap();
        assert_eq!(loaded.raster.source_kind, RasterSourceKind::Rendered);
        assert!(loaded.capture_metadata.is_none());
    }

    #[test]
    fn invalid_raw_is_not_replaced_with_a_synthetic_image() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("broken.dng");
        std::fs::write(&path, b"not a raw image").unwrap();
        assert!(matches!(load_image(&path, 32), Err(ImageLoadError::Raw(_))));
    }
}
