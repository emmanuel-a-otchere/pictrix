//! iOS platform implementation of the `Platform` trait.
//!
//! All OS services are accessed through Objective-C runtime calls to the
//! Swift `PictrixBridge` class provided by the iOS app shell.

use mobile_app::platform::{
    BracketConfig, CapturedFrame, DeviceOrientation, HapticStyle, ImportResult, PanoConfig,
    PickedDocument, Platform, PlatformError,
};
use std::path::{Path, PathBuf};

/// iOS implementation of the Platform trait.
///
/// Uses the Objective-C runtime to call into the Swift `PictrixBridge`
/// class for all OS-specific operations.
pub struct IosPlatform {
    // In a real implementation, this would hold:
    // - Object pointer to the PictrixBridge Swift instance
    // - Cached SEL selectors for frequently called methods
    library_dir: PathBuf,
}

impl IosPlatform {
    /// Create a new iOS platform instance.
    ///
    /// In a real implementation, this would accept the bridge object
    /// pointer from Swift.
    pub fn new(library_dir: PathBuf) -> Self {
        Self { library_dir }
    }
}

impl Platform for IosPlatform {
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportResult, PlatformError> {
        // ObjC: call [PictrixBridge importDocument:path name:name]
        log::info!("[iOS] import_document: {:?} as {}", path, name);
        Err(PlatformError::NotSupported(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn save_library_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<ImportResult, PlatformError> {
        log::info!("[iOS] save_library_document: {} ({})", name, format);
        let _ = data;
        Err(PlatformError::NotSupported(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn export_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<PathBuf, PlatformError> {
        // ObjC: call [PictrixBridge exportDocument:data name:name format:format]
        log::info!("[iOS] export_document: {} ({})", name, format);
        let _ = data;
        Err(PlatformError::NotSupported(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn list_library(&self) -> Result<Vec<ImportResult>, PlatformError> {
        // ObjC: call [PictrixBridge listLibrary]
        log::info!("[iOS] list_library");
        Ok(Vec::new())
    }

    fn delete_document(&self, photo_id: &str) -> Result<(), PlatformError> {
        // ObjC: call [PictrixBridge deleteDocument:photoId]
        log::info!("[iOS] delete_document: {}", photo_id);
        Ok(())
    }

    fn pick_documents(&self, allow_multiple: bool) -> Result<Vec<PickedDocument>, PlatformError> {
        // ObjC: present PHPickerViewController via PictrixBridge
        log::info!("[iOS] pick_documents (multiple={})", allow_multiple);
        Err(PlatformError::NotSupported(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn pick_folder(&self) -> Result<PathBuf, PlatformError> {
        // ObjC: present UIDocumentPickerViewController for folders
        log::info!("[iOS] pick_folder");
        Err(PlatformError::NotSupported(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn camera_available(&self) -> bool {
        // ObjC: call [PictrixBridge isCameraAvailable] via AVFoundation
        log::debug!("[iOS] camera_available");
        false
    }

    fn capture_frame(&self, raw: bool) -> Result<CapturedFrame, PlatformError> {
        // ObjC: call [PictrixBridge captureFrame:raw] via AVFoundation
        log::info!("[iOS] capture_frame (raw={})", raw);
        Err(PlatformError::CameraUnavailable(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn capture_bracket(
        &self,
        config: &BracketConfig,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<CapturedFrame>, PlatformError> {
        // ObjC: call [PictrixBridge captureBracket:config progress:callback]
        log::info!(
            "[iOS] capture_bracket: {} frames, EV step {}",
            config.frame_count,
            config.ev_step
        );
        let _ = progress;
        Err(PlatformError::CameraUnavailable(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn start_panorama(&self, config: &PanoConfig) -> Result<(), PlatformError> {
        // ObjC: call [PictrixBridge startPanorama:config]
        log::info!("[iOS] start_panorama: {:?}", config.direction);
        Err(PlatformError::CameraUnavailable(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn capture_pano_frame(&self) -> Result<CapturedFrame, PlatformError> {
        // ObjC: call [PictrixBridge capturePanoFrame]
        log::debug!("[iOS] capture_pano_frame");
        Err(PlatformError::CameraUnavailable(
            "ObjC bridge not initialized".to_string(),
        ))
    }

    fn stop_panorama(&self) -> Result<Vec<CapturedFrame>, PlatformError> {
        // ObjC: call [PictrixBridge stopPanorama]
        log::info!("[iOS] stop_panorama");
        Ok(Vec::new())
    }

    fn device_orientation(&self) -> DeviceOrientation {
        // ObjC: call [PictrixBridge deviceOrientation] via UIDevice
        DeviceOrientation::Portrait
    }

    fn gyroscope_available(&self) -> bool {
        // ObjC: call [PictrixBridge isGyroscopeAvailable] via CoreMotion
        false
    }

    fn accelerometer_available(&self) -> bool {
        // ObjC: call [PictrixBridge isAccelerometerAvailable] via CoreMotion
        false
    }

    fn show_progress_notification(&self, title: &str, progress: f32) -> Result<(), PlatformError> {
        // ObjC: call [PictrixBridge showProgress:title progress:progress]
        log::info!("[iOS] notification: {} ({:.0}%)", title, progress * 100.0);
        Ok(())
    }

    fn hide_progress_notification(&self) -> Result<(), PlatformError> {
        // ObjC: call [PictrixBridge hideProgress]
        Ok(())
    }

    fn share_file(&self, path: &Path) -> Result<(), PlatformError> {
        // ObjC: call [PictrixBridge shareFile:path] via UIActivityViewController
        log::info!("[iOS] share_file: {:?}", path);
        Ok(())
    }

    fn haptic_feedback(&self, style: HapticStyle) {
        // ObjC: call [PictrixBridge hapticFeedback:style] via UIImpactFeedbackGenerator
        log::debug!("[iOS] haptic: {:?}", style);
    }

    fn platform_name(&self) -> &'static str {
        "ios"
    }

    fn available_storage_bytes(&self) -> Result<u64, PlatformError> {
        // ObjC: call [PictrixBridge availableStorage] via FileManager
        Ok(64 * 1024 * 1024 * 1024) // 64 GB placeholder
    }
}
