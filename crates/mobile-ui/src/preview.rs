use design_components::photo::histogram::HistogramData;
use mobile_app::state::LibraryPhoto;
use mobile_core::pipeline::basicadj::ExposureParams;
use mobile_core::pipeline::develop::develop_image;
use mobile_core::pipeline::geometry::GeometryTransform;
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
        let source =
            RasterImage::from_path(Path::new(&photo.path), 2048).map_err(|error| error.to_string());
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

    #[test]
    fn histogram_uses_all_channels() {
        let data = histogram(&[255, 0, 128, 0, 255, 64]);
        assert_eq!(data.red[255], 1);
        assert_eq!(data.green[255], 1);
        assert_eq!(data.blue[128], 1);
        assert_eq!(data.luminance.iter().sum::<u32>(), 2);
    }
}
