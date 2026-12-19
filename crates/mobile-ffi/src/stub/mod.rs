//! Stub platform implementation for desktop development and testing.
//!
//! This module is compiled when the target is neither Android nor iOS.
//! It provides a functional `Platform` implementation that returns mock data,
//! allowing the full app to run on desktop for UI development and testing.

use mobile_app::platform::{
    BracketConfig, CapturedFrame, DeviceOrientation, FrameMetadata, HapticStyle, ImportResult,
    PanoConfig, PickedDocument, Platform, PlatformError,
};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Stub platform for desktop development.
///
/// Simulates all platform operations with mock data. Camera captures return
/// placeholder frames, file operations use a temporary directory, and sensors
/// report fixed values.
pub struct StubPlatform {
    library_dir: PathBuf,
    captured_frames: Mutex<Vec<CapturedFrame>>,
    pano_active: Mutex<bool>,
    orientation: Mutex<DeviceOrientation>,
}

impl StubPlatform {
    /// Create a new stub platform with the given library directory.
    pub fn new(library_dir: PathBuf) -> Self {
        Self {
            library_dir,
            captured_frames: Mutex::new(Vec::new()),
            pano_active: Mutex::new(false),
            orientation: Mutex::new(DeviceOrientation::Portrait),
        }
    }

    /// Create a stub platform using a temporary directory.
    pub fn temp() -> Self {
        Self::new(std::env::temp_dir().join("pictrix_stub"))
    }

    fn generate_placeholder_frame(width: u32, height: u32, format: &str) -> CapturedFrame {
        // Generate a simple gradient pattern as placeholder image data
        let pixel_count = (width * height) as usize;
        let mut data = Vec::with_capacity(pixel_count * 3);
        for y in 0..height {
            for x in 0..width {
                let r = ((x as f32 / width as f32) * 255.0) as u8;
                let g = ((y as f32 / height as f32) * 255.0) as u8;
                let b = 128u8;
                data.push(r);
                data.push(g);
                data.push(b);
            }
        }

        CapturedFrame {
            data,
            width,
            height,
            format: format.to_string(),
            metadata: FrameMetadata {
                shutter_seconds: 1.0 / 125.0,
                iso: 100.0,
                aperture: 1.8,
                focal_length_mm: 24.0,
                focus_distance_m: 1.0,
                ev_compensation: 0.0,
                timestamp_ms: 0,
                orientation: DeviceOrientation::Portrait,
            },
        }
    }
}

impl Default for StubPlatform {
    fn default() -> Self {
        Self::temp()
    }
}

impl Platform for StubPlatform {
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportResult, PlatformError> {
        let dest = self.library_dir.join(name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| PlatformError::Storage(e.to_string()))?;
        }
        std::fs::copy(path, &dest).map_err(|e| PlatformError::Storage(e.to_string()))?;

        let size_bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

        Ok(ImportResult {
            photo_id: format!("stub-{}", name),
            local_path: dest,
            original_name: name.to_string(),
            size_bytes,
            format: "jpeg".to_string(),
        })
    }

    fn save_library_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<ImportResult, PlatformError> {
        let dest = self.library_dir.join(name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| PlatformError::Storage(e.to_string()))?;
        }
        std::fs::write(&dest, data).map_err(|e| PlatformError::Storage(e.to_string()))?;
        Ok(ImportResult {
            photo_id: format!("stub-{}", name),
            local_path: dest,
            original_name: name.to_string(),
            size_bytes: data.len() as u64,
            format: format.to_string(),
        })
    }

    fn export_document(
        &self,
        data: &[u8],
        name: &str,
        _format: &str,
    ) -> Result<PathBuf, PlatformError> {
        let dest = self.library_dir.join("exports").join(name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| PlatformError::Storage(e.to_string()))?;
        }
        std::fs::write(&dest, data).map_err(|e| PlatformError::Storage(e.to_string()))?;
        Ok(dest)
    }

    fn list_library(&self) -> Result<Vec<ImportResult>, PlatformError> {
        let mut results = Vec::new();
        if self.library_dir.exists() {
            if let Ok(entries) = std::fs::read_dir(&self.library_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        results.push(ImportResult {
                            photo_id: format!("stub-{}", name),
                            local_path: path,
                            original_name: name,
                            size_bytes: size,
                            format: "jpeg".to_string(),
                        });
                    }
                }
            }
        }
        Ok(results)
    }

    fn delete_document(&self, photo_id: &str) -> Result<(), PlatformError> {
        let name = photo_id.strip_prefix("stub-").unwrap_or(photo_id);
        let path = self.library_dir.join(name);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| PlatformError::Storage(e.to_string()))?;
        }
        Ok(())
    }

    fn pick_documents(&self, _allow_multiple: bool) -> Result<Vec<PickedDocument>, PlatformError> {
        // Stub: return empty — desktop file picker would be implemented by the
        // desktop shell, not this crate
        Ok(Vec::new())
    }

    fn pick_folder(&self) -> Result<PathBuf, PlatformError> {
        Ok(self.library_dir.clone())
    }

    fn camera_available(&self) -> bool {
        true
    }

    fn capture_frame(&self, raw: bool) -> Result<CapturedFrame, PlatformError> {
        let format = if raw { "dng" } else { "jpeg" };
        let frame = Self::generate_placeholder_frame(4032, 3024, format);
        if let Ok(mut frames) = self.captured_frames.lock() {
            frames.push(frame.clone());
        }
        Ok(frame)
    }

    fn capture_bracket(
        &self,
        config: &BracketConfig,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<CapturedFrame>, PlatformError> {
        let mut frames = Vec::new();
        for i in 0..config.frame_count {
            progress(i + 1, config.frame_count);
            let format = if config.raw_format { "dng" } else { "jpeg" };
            let mut frame = Self::generate_placeholder_frame(4032, 3024, format);
            frame.metadata.ev_compensation = config.ev_for_frame(i);
            if let Some(focus) = config.focus_for_frame(i) {
                frame.metadata.focus_distance_m = focus;
            }
            frames.push(frame);
        }
        if let Ok(mut captured) = self.captured_frames.lock() {
            captured.extend(frames.iter().cloned());
        }
        Ok(frames)
    }

    fn start_panorama(&self, _config: &PanoConfig) -> Result<(), PlatformError> {
        if let Ok(mut active) = self.pano_active.lock() {
            *active = true;
        }
        Ok(())
    }

    fn capture_pano_frame(&self) -> Result<CapturedFrame, PlatformError> {
        self.capture_frame(false)
    }

    fn stop_panorama(&self) -> Result<Vec<CapturedFrame>, PlatformError> {
        if let Ok(mut active) = self.pano_active.lock() {
            *active = false;
        }
        if let Ok(mut frames) = self.captured_frames.lock() {
            Ok(std::mem::take(&mut *frames))
        } else {
            Ok(Vec::new())
        }
    }

    fn device_orientation(&self) -> DeviceOrientation {
        self.orientation
            .lock()
            .map(|o| *o)
            .unwrap_or(DeviceOrientation::Portrait)
    }

    fn gyroscope_available(&self) -> bool {
        false
    }

    fn accelerometer_available(&self) -> bool {
        false
    }

    fn show_progress_notification(&self, title: &str, progress: f32) -> Result<(), PlatformError> {
        log::info!("[Stub] Notification: {} ({:.0}%)", title, progress * 100.0);
        Ok(())
    }

    fn hide_progress_notification(&self) -> Result<(), PlatformError> {
        log::info!("[Stub] Hide notification");
        Ok(())
    }

    fn share_file(&self, path: &Path) -> Result<(), PlatformError> {
        log::info!("[Stub] Share file: {:?}", path);
        Ok(())
    }

    fn haptic_feedback(&self, style: HapticStyle) {
        log::debug!("[Stub] Haptic: {:?}", style);
    }

    fn platform_name(&self) -> &'static str {
        "stub"
    }

    fn available_storage_bytes(&self) -> Result<u64, PlatformError> {
        Ok(16 * 1024 * 1024 * 1024) // 16 GB
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stub_platform_name() {
        let platform = StubPlatform::temp();
        assert_eq!(platform.platform_name(), "stub");
    }

    #[test]
    fn test_stub_capture_frame() {
        let platform = StubPlatform::temp();
        let frame = platform.capture_frame(false).unwrap();
        assert_eq!(frame.width, 4032);
        assert_eq!(frame.height, 3024);
        assert_eq!(frame.format, "jpeg");
        assert!(!frame.data.is_empty());
    }

    #[test]
    fn test_stub_capture_raw() {
        let platform = StubPlatform::temp();
        let frame = platform.capture_frame(true).unwrap();
        assert_eq!(frame.format, "dng");
    }

    #[test]
    fn test_stub_bracket_capture() {
        let platform = StubPlatform::temp();
        let config = BracketConfig::hdr(3, 2.0);
        let mut progress_calls = 0;
        let frames = platform
            .capture_bracket(&config, &mut |_, _| {
                progress_calls += 1;
            })
            .unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(progress_calls, 3);
        assert_eq!(frames[0].metadata.ev_compensation, -2.0);
        assert_eq!(frames[1].metadata.ev_compensation, 0.0);
        assert_eq!(frames[2].metadata.ev_compensation, 2.0);
    }

    #[test]
    fn test_stub_panorama_session() {
        let platform = StubPlatform::temp();
        platform.start_panorama(&PanoConfig::default()).unwrap();
        let frame = platform.capture_pano_frame().unwrap();
        assert!(frame.width > 0);
        let frames = platform.stop_panorama().unwrap();
        assert!(!frames.is_empty());
    }

    #[test]
    fn test_stub_storage() {
        let platform = StubPlatform::temp();
        assert!(platform.available_storage_bytes().unwrap() > 0);
    }

    fn merge_output(
        kind: mobile_core::pipeline::stack::StackKind,
        source_kind: mobile_core::raster::RasterSourceKind,
        data: Vec<f32>,
    ) -> mobile_core::pipeline::stack::StackOutput {
        mobile_core::pipeline::stack::StackOutput {
            data,
            width: 2,
            height: 1,
            kind,
            source_kind,
            frame_count: 2,
            elapsed_ms: 0,
            metadata: mobile_core::pipeline::stack::StackMetadata::default(),
        }
    }

    #[test]
    fn merge_service_saves_float_focus_master_that_develop_reopens() {
        use mobile_app::services::MergeService;
        use mobile_core::pipeline::basicadj::ExposureParams;
        use mobile_core::pipeline::develop::develop_image;
        use mobile_core::pipeline::geometry::GeometryTransform;
        use mobile_core::pipeline::stack::StackKind;
        use mobile_core::raster::{RasterImage, RasterSourceKind};
        use std::sync::Arc;

        let root = std::env::temp_dir().join(format!("pictrix-focus-tiff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let service = MergeService::new(Arc::new(StubPlatform::new(root.clone())));
        let output = merge_output(
            StackKind::Focus,
            RasterSourceKind::Rendered,
            vec![0.1, 0.2, 0.3, 2.0, 4.0, 0.5],
        );
        let saved = service.save_output(&output, "FocusJob").unwrap();
        assert_eq!(saved.format, "tiff");
        assert!(saved.name.ends_with(".tiff"));

        let reopened = RasterImage::from_path(Path::new(&saved.path), 0).unwrap();
        assert_eq!(reopened.source_kind, RasterSourceKind::SceneRaster);
        let developed = develop_image(
            &reopened,
            &ExposureParams::neutral(),
            &GeometryTransform::identity(),
            0,
        )
        .unwrap();
        for (actual, expected) in developed.data.iter().zip(&output.data) {
            assert!(
                (actual - expected).abs() < 0.00003,
                "{actual} != {expected}"
            );
        }
        assert!(developed.data[3] > 1.0 && developed.data[4] > 1.0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn merge_service_saves_rendered_panorama_as_integer_tiff() {
        use mobile_app::services::MergeService;
        use mobile_core::pipeline::stack::StackKind;
        use mobile_core::raster::{RasterImage, RasterSourceKind};
        use std::sync::Arc;

        let root = std::env::temp_dir().join(format!("pictrix-pano-tiff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let service = MergeService::new(Arc::new(StubPlatform::new(root.clone())));
        let output = merge_output(
            StackKind::Panorama,
            RasterSourceKind::Rendered,
            vec![0.1, 0.2, 0.3, 0.5, 0.25, 0.125],
        );
        let saved = service.save_output(&output, "PanoJob").unwrap();
        let reopened = RasterImage::from_path(Path::new(&saved.path), 0).unwrap();
        assert_eq!(reopened.source_kind, RasterSourceKind::Rendered);
        for (actual, expected) in reopened.data.iter().zip(&output.data) {
            assert!(
                (actual - expected).abs() < 0.00004,
                "{actual} != {expected}"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
