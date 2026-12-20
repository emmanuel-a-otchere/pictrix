use design_components::photo::histogram::HistogramData;
use mobile_app::state::LibraryPhoto;
use mobile_core::pipeline::basicadj::ExposureParams;
use mobile_core::pipeline::develop::develop_image;
use mobile_core::pipeline::geometry::GeometryTransform;
use mobile_core::pipeline::image_loader::load_image;
use mobile_core::raster::RasterImage;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone)]
pub struct RenderedPreview {
    pub texture: egui::TextureHandle,
    pub histogram: HistogramData,
    pub width: u32,
    pub height: u32,
}

struct CacheEntry {
    path: String,
    source: Result<RasterImage, String>,
    revision: u64,
    rendered: Option<Result<RenderedPreview, String>>,
}

impl CacheEntry {
    fn new(photo: &LibraryPhoto) -> Self {
        let source = load_image(Path::new(&photo.path), 2048)
            .map(|loaded| loaded.raster)
            .map_err(|error| error.to_string());
        Self {
            path: photo.path.clone(),
            source,
            revision: u64::MAX,
            rendered: None,
        }
    }
}

#[derive(Default)]
pub struct PreviewCache {
    entries: HashMap<String, CacheEntry>,
}

impl PreviewCache {
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        photo: &LibraryPhoto,
        revision: u64,
        exposure: ExposureParams,
        geometry: GeometryTransform,
    ) -> Result<RenderedPreview, String> {
        let entry = self
            .entries
            .entry(photo.id.clone())
            .or_insert_with(|| CacheEntry::new(photo));
        if entry.path != photo.path {
            *entry = CacheEntry::new(photo);
        }
        if entry.revision == revision {
            if let Some(rendered) = &entry.rendered {
                return rendered.clone();
            }
        }

        let result = match &entry.source {
            Err(error) => Err(error.clone()),
            Ok(source) => develop_image(source, &exposure, &geometry, 1024)
                .map_err(|error| error.to_string())
                .map(|image| render(ctx, &photo.id, &image)),
        };
        entry.revision = revision;
        entry.rendered = Some(result.clone());
        result
    }

    pub fn remove(&mut self, photo_id: &str) {
        self.entries.remove(photo_id);
    }
}

fn render(ctx: &egui::Context, photo_id: &str, image: &RasterImage) -> RenderedPreview {
    let bytes = image.to_srgb_bytes();
    let color_image =
        egui::ColorImage::from_rgb([image.width as usize, image.height as usize], &bytes);
    let texture = ctx.load_texture(
        format!("pictrix-develop-{}", photo_id),
        color_image,
        egui::TextureOptions::LINEAR,
    );
    RenderedPreview {
        texture,
        histogram: histogram(&bytes),
        width: image.width,
        height: image.height,
    }
}

fn histogram(bytes: &[u8]) -> HistogramData {
    let mut data = HistogramData::default();
    for pixel in bytes.chunks_exact(3) {
        let red = pixel[0] as usize;
        let green = pixel[1] as usize;
        let blue = pixel[2] as usize;
        data.red[red] += 1;
        data.green[green] += 1;
        data.blue[blue] += 1;
        let luminance = (0.2126 * pixel[0] as f32
            + 0.7152 * pixel[1] as f32
            + 0.0722 * pixel[2] as f32)
            .round() as usize;
        data.luminance[luminance.min(255)] += 1;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use mobile_core::raster::RasterSourceKind;
    use std::path::PathBuf;

    fn raw_photo() -> LibraryPhoto {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../mobile-core/tests/fixtures/raw/gain-common.dng");
        LibraryPhoto {
            id: "raw".to_string(),
            name: "gain-common.dng".to_string(),
            path: path.display().to_string(),
            width: 64,
            height: 64,
            format: "dng".to_string(),
            size_bytes: 0,
            timestamp_ms: 0,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: None,
        }
    }

    #[test]
    fn develop_source_loads_a_real_raw_file() {
        let entry = CacheEntry::new(&raw_photo());
        let source = entry.source.unwrap();
        assert_eq!(source.source_kind, RasterSourceKind::Raw);
        let developed = develop_image(
            &source,
            &ExposureParams::neutral(),
            &GeometryTransform::identity(),
            32,
        )
        .unwrap();
        assert_eq!((developed.width, developed.height), (32, 32));
    }

    #[test]
    fn histogram_uses_all_channels() {
        let data = histogram(&[255, 0, 128, 0, 255, 64]);
        assert_eq!(data.red[255], 1);
        assert_eq!(data.green[255], 1);
        assert_eq!(data.blue[128], 1);
        assert_eq!(data.luminance.iter().sum::<u32>(), 2);
    }
}
