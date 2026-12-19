//! Android platform implementation of the `Platform` trait.
//!
//! All OS services are accessed through JNI calls to the Kotlin
//! `PictrixBridge` class provided by the Android app shell.

use mobile_app::platform::{
    BracketConfig, CapturedFrame, DeviceOrientation, HapticStyle, ImportResult, PanoConfig,
    PickedDocument, Platform, PlatformError,
};
use std::path::{Path, PathBuf};

/// Android implementation of the Platform trait.
///
/// Uses JNI to call into the Kotlin `PictrixBridge` class for all
/// OS-specific operations.
pub struct AndroidPlatform {
    // In a real implementation, this would hold:
    // - jni::JavaVM reference
    // - jni::JObject for the PictrixBridge instance
    // - Cached method IDs for frequently called methods
    library_dir: PathBuf,
}

impl AndroidPlatform {
    /// Create a new Android platform instance.
    ///
    /// In a real implementation, this would accept the JNI environment
    /// and initialize the bridge to Kotlin.
    pub fn new(library_dir: PathBuf) -> Self {
        Self { library_dir }
    }
}

impl Platform for AndroidPlatform {
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportResult, PlatformError> {
        // JNI: call PictrixBridge.importDocument(path, name)
        log::info!("[Android] import_document: {:?} as {}", path, name);
        Err(PlatformError::NotSupported(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn save_library_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<ImportResult, PlatformError> {
        log::info!("[Android] save_library_document: {} ({})", name, format);
        let _ = data;
        Err(PlatformError::NotSupported(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn export_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<PathBuf, PlatformError> {
        // JNI: call PictrixBridge.exportDocument(data, name, format)
        log::info!("[Android] export_document: {} ({})", name, format);
        let _ = data;
        Err(PlatformError::NotSupported(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn list_library(&self) -> Result<Vec<ImportResult>, PlatformError> {
        // JNI: call PictrixBridge.listLibrary()
        log::info!("[Android] list_library");
        Ok(Vec::new())
    }

    fn delete_document(&self, photo_id: &str) -> Result<(), PlatformError> {
        // JNI: call PictrixBridge.deleteDocument(photoId)
        log::info!("[Android] delete_document: {}", photo_id);
        Ok(())
    }

    fn pick_documents(&self, allow_multiple: bool) -> Result<Vec<PickedDocument>, PlatformError> {
        // JNI: launch ACTION_OPEN_DOCUMENT intent via PictrixBridge
        log::info!("[Android] pick_documents (multiple={})", allow_multiple);
        Err(PlatformError::NotSupported(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn pick_folder(&self) -> Result<PathBuf, PlatformError> {
        // JNI: launch ACTION_OPEN_DOCUMENT_TREE intent
        log::info!("[Android] pick_folder");
        Err(PlatformError::NotSupported(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn camera_available(&self) -> bool {
        // JNI: call PictrixBridge.isCameraAvailable()
        log::debug!("[Android] camera_available");
        false
    }

    fn capture_frame(&self, raw: bool) -> Result<CapturedFrame, PlatformError> {
        // JNI: call PictrixBridge.captureFrame(raw) via CameraX
        log::info!("[Android] capture_frame (raw={})", raw);
        Err(PlatformError::CameraUnavailable(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn capture_bracket(
        &self,
        config: &BracketConfig,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<CapturedFrame>, PlatformError> {
        // JNI: call PictrixBridge.captureBracket(configJson, progressCallback)
        log::info!(
            "[Android] capture_bracket: {} frames, EV step {}",
            config.frame_count,
            config.ev_step
        );
        let _ = progress;
        Err(PlatformError::CameraUnavailable(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn start_panorama(&self, config: &PanoConfig) -> Result<(), PlatformError> {
        // JNI: call PictrixBridge.startPanorama(configJson)
        log::info!("[Android] start_panorama: {:?}", config.direction);
        Err(PlatformError::CameraUnavailable(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn capture_pano_frame(&self) -> Result<CapturedFrame, PlatformError> {
        // JNI: call PictrixBridge.capturePanoFrame()
        log::debug!("[Android] capture_pano_frame");
        Err(PlatformError::CameraUnavailable(
            "JNI bridge not initialized".to_string(),
        ))
    }

    fn stop_panorama(&self) -> Result<Vec<CapturedFrame>, PlatformError> {
        // JNI: call PictrixBridge.stopPanorama()
        log::info!("[Android] stop_panorama");
        Ok(Vec::new())
    }

    fn device_orientation(&self) -> DeviceOrientation {
        // JNI: call PictrixBridge.getDeviceOrientation()
        DeviceOrientation::Portrait
    }

    fn gyroscope_available(&self) -> bool {
        // JNI: call PictrixBridge.isGyroscopeAvailable()
        false
    }

    fn accelerometer_available(&self) -> bool {
        // JNI: call PictrixBridge.isAccelerometerAvailable()
        false
    }

    fn show_progress_notification(&self, title: &str, progress: f32) -> Result<(), PlatformError> {
        // JNI: call PictrixBridge.showProgressNotification(title, progress)
        log::info!(
            "[Android] notification: {} ({:.0}%)",
            title,
            progress * 100.0
        );
        Ok(())
    }

    fn hide_progress_notification(&self) -> Result<(), PlatformError> {
        // JNI: call PictrixBridge.hideProgressNotification()
        Ok(())
    }

    fn share_file(&self, path: &Path) -> Result<(), PlatformError> {
        // JNI: call PictrixBridge.shareFile(path) via Intent.ACTION_SEND
        log::info!("[Android] share_file: {:?}", path);
        Ok(())
    }

    fn haptic_feedback(&self, style: HapticStyle) {
        // JNI: call PictrixBridge.hapticFeedback(styleOrdinal)
        log::debug!("[Android] haptic: {:?}", style);
    }

    fn platform_name(&self) -> &'static str {
        "android"
    }

    fn available_storage_bytes(&self) -> Result<u64, PlatformError> {
        // JNI: call PictrixBridge.getAvailableStorage()
        Ok(32 * 1024 * 1024 * 1024) // 32 GB placeholder
    }
}
