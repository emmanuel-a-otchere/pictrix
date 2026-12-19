//! Platform abstraction trait.
//!
//! Defines the `Platform` trait that abstracts all OS-specific services.
//! Android and iOS each provide an implementation. All business logic
//! in `services/` and state management in `state/` uses this trait
//! instead of calling OS APIs directly.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Result of importing a document into the library.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportResult {
    /// Unique photo identifier within the app.
    pub photo_id: String,
    /// Local path to the imported file.
    pub local_path: PathBuf,
    /// Original file name.
    pub original_name: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// MIME type or format identifier.
    pub format: String,
}

/// A document picked by the user via the system document picker.
#[derive(Clone, Debug)]
pub struct PickedDocument {
    /// Temporary or content URI path.
    pub path: PathBuf,
    /// Display name.
    pub name: String,
    /// File size if known.
    pub size_bytes: Option<u64>,
}

/// A captured frame from the camera.
#[derive(Clone, Debug)]
pub struct CapturedFrame {
    /// Frame data as encoded bytes (JPEG/RAW).
    pub data: Vec<u8>,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
    /// Format identifier (e.g., "jpeg", "raw", "dng").
    pub format: String,
    /// Capture metadata.
    pub metadata: FrameMetadata,
}

/// Metadata for a captured frame.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FrameMetadata {
    /// Shutter speed in seconds.
    pub shutter_seconds: f32,
    /// ISO sensitivity.
    pub iso: f32,
    /// Aperture f-number.
    pub aperture: f32,
    /// Focal length in mm.
    pub focal_length_mm: f32,
    /// Focus distance in meters (0.0 = unknown).
    pub focus_distance_m: f32,
    /// Exposure compensation in EV.
    pub ev_compensation: f32,
    /// Timestamp (Unix ms).
    pub timestamp_ms: u64,
    /// Device orientation at capture.
    pub orientation: DeviceOrientation,
}

/// Device orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceOrientation {
    #[default]
    Portrait,
    PortraitUpsideDown,
    LandscapeLeft,
    LandscapeRight,
    FaceUp,
    FaceDown,
}

impl DeviceOrientation {
    /// Rotation angle in degrees for image correction.
    pub fn rotation_degrees(&self) -> f32 {
        match self {
            DeviceOrientation::Portrait => 0.0,
            DeviceOrientation::PortraitUpsideDown => 180.0,
            DeviceOrientation::LandscapeLeft => 90.0,
            DeviceOrientation::LandscapeRight => 270.0,
            DeviceOrientation::FaceUp => 0.0,
            DeviceOrientation::FaceDown => 180.0,
        }
    }
}

/// Configuration for bracket capture (HDR, focus stacking).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BracketConfig {
    /// Number of frames to capture.
    pub frame_count: u32,
    /// EV step between frames (for HDR).
    pub ev_step: f32,
    /// Focus distance step in meters (for focus stacking).
    pub focus_step_m: Option<f32>,
    /// Starting focus distance in meters (for focus stacking).
    pub focus_start_m: Option<f32>,
    /// Whether to capture in RAW format.
    pub raw_format: bool,
}

impl BracketConfig {
    /// Create an HDR bracket configuration.
    pub fn hdr(frame_count: u32, ev_step: f32) -> Self {
        Self {
            frame_count,
            ev_step,
            focus_step_m: None,
            focus_start_m: None,
            raw_format: true,
        }
    }

    /// Create a focus bracket configuration.
    pub fn focus(frame_count: u32, start_m: f32, step_m: f32) -> Self {
        Self {
            frame_count,
            ev_step: 0.0,
            focus_step_m: Some(step_m),
            focus_start_m: Some(start_m),
            raw_format: true,
        }
    }

    /// Compute the EV offset for a given frame index.
    pub fn ev_for_frame(&self, index: u32) -> f32 {
        let center = (self.frame_count as i32 - 1) / 2;
        (index as i32 - center) as f32 * self.ev_step
    }

    /// Compute the focus distance for a given frame index.
    pub fn focus_for_frame(&self, index: u32) -> Option<f32> {
        match (self.focus_start_m, self.focus_step_m) {
            (Some(start), Some(step)) => Some(start + index as f32 * step),
            _ => None,
        }
    }
}

/// Configuration for panorama capture.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PanoConfig {
    /// Direction of panorama capture.
    pub direction: PanoDirection,
    /// Minimum overlap fraction between frames (0.0 - 1.0).
    pub min_overlap: f32,
    /// Maximum number of frames.
    pub max_frames: u32,
    /// Whether to auto-trigger on overlap detection.
    pub auto_trigger: bool,
}

/// Panorama capture direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanoDirection {
    Horizontal,
    Vertical,
    Spherical,
}

impl Default for PanoConfig {
    fn default() -> Self {
        Self {
            direction: PanoDirection::Horizontal,
            min_overlap: 0.3,
            max_frames: 20,
            auto_trigger: true,
        }
    }
}

/// Platform service errors.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Camera unavailable: {0}")]
    CameraUnavailable(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Capture failed: {0}")]
    CaptureFailed(String),

    #[error("Operation not supported on this platform: {0}")]
    NotSupported(String),

    #[error("Operation cancelled")]
    Cancelled,
}

/// Platform abstraction trait.
///
/// All OS-specific functionality is accessed through this trait.
/// Implementations are provided by `mobile-ffi` for each platform.
pub trait Platform: Send + Sync {
    // === Storage ===

    /// Import a document into the app's library.
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportResult, PlatformError>;

    fn save_library_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<ImportResult, PlatformError>;

    /// Export data to the system (share sheet, save dialog).
    fn export_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<PathBuf, PlatformError>;

    /// List all photos in the library.
    fn list_library(&self) -> Result<Vec<ImportResult>, PlatformError>;

    /// Delete a photo from the library.
    fn delete_document(&self, photo_id: &str) -> Result<(), PlatformError>;

    // === Pickers ===

    /// Open the system document picker for images.
    fn pick_documents(&self, allow_multiple: bool) -> Result<Vec<PickedDocument>, PlatformError>;

    /// Open the system folder picker.
    fn pick_folder(&self) -> Result<PathBuf, PlatformError>;

    // === Camera ===

    /// Check if camera is available.
    fn camera_available(&self) -> bool;

    /// Capture a single frame.
    fn capture_frame(&self, raw: bool) -> Result<CapturedFrame, PlatformError>;

    /// Capture a bracket sequence (HDR or focus stacking).
    fn capture_bracket(
        &self,
        config: &BracketConfig,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<CapturedFrame>, PlatformError>;

    /// Start panorama capture session.
    fn start_panorama(&self, config: &PanoConfig) -> Result<(), PlatformError>;

    /// Capture next panorama frame (called when overlap is detected).
    fn capture_pano_frame(&self) -> Result<CapturedFrame, PlatformError>;

    /// Stop panorama capture session.
    fn stop_panorama(&self) -> Result<Vec<CapturedFrame>, PlatformError>;

    // === Sensors ===

    /// Get current device orientation.
    fn device_orientation(&self) -> DeviceOrientation;

    /// Check if gyroscope is available.
    fn gyroscope_available(&self) -> bool;

    /// Check if accelerometer is available.
    fn accelerometer_available(&self) -> bool;

    // === Notifications ===

    /// Show a progress notification (for background operations).
    fn show_progress_notification(&self, title: &str, progress: f32) -> Result<(), PlatformError>;

    /// Hide the progress notification.
    fn hide_progress_notification(&self) -> Result<(), PlatformError>;

    // === Sharing ===

    /// Share a file via the system share sheet.
    fn share_file(&self, path: &Path) -> Result<(), PlatformError>;

    // === Haptics ===

    /// Trigger haptic feedback.
    fn haptic_feedback(&self, style: HapticStyle);

    // === App info ===

    /// Get the platform name ("android" or "ios").
    fn platform_name(&self) -> &'static str;

    /// Get available storage space in bytes.
    fn available_storage_bytes(&self) -> Result<u64, PlatformError>;
}

/// Haptic feedback style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticStyle {
    Light,
    Medium,
    Heavy,
    Success,
    Warning,
    Error,
}

/// A mock platform implementation for testing.
pub struct MockPlatform {
    pub camera_available: bool,
    pub gyroscope_available: bool,
    pub orientation: DeviceOrientation,
}

impl Default for MockPlatform {
    fn default() -> Self {
        Self {
            camera_available: true,
            gyroscope_available: true,
            orientation: DeviceOrientation::Portrait,
        }
    }
}

impl Platform for MockPlatform {
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportResult, PlatformError> {
        Ok(ImportResult {
            photo_id: format!("mock-{}", name),
            local_path: path.to_path_buf(),
            original_name: name.to_string(),
            size_bytes: 1024,
            format: "jpeg".to_string(),
        })
    }

    fn save_library_document(
        &self,
        data: &[u8],
        name: &str,
        format: &str,
    ) -> Result<ImportResult, PlatformError> {
        Ok(ImportResult {
            photo_id: format!("mock-{}", name),
            local_path: PathBuf::from(format!("/tmp/{}", name)),
            original_name: name.to_string(),
            size_bytes: data.len() as u64,
            format: format.to_string(),
        })
    }

    fn export_document(
        &self,
        _data: &[u8],
        name: &str,
        _format: &str,
    ) -> Result<PathBuf, PlatformError> {
        Ok(PathBuf::from(format!("/tmp/{}", name)))
    }

    fn list_library(&self) -> Result<Vec<ImportResult>, PlatformError> {
        Ok(Vec::new())
    }

    fn delete_document(&self, _photo_id: &str) -> Result<(), PlatformError> {
        Ok(())
    }

    fn pick_documents(&self, _allow_multiple: bool) -> Result<Vec<PickedDocument>, PlatformError> {
        Ok(Vec::new())
    }

    fn pick_folder(&self) -> Result<PathBuf, PlatformError> {
        Ok(PathBuf::from("/tmp"))
    }

    fn camera_available(&self) -> bool {
        self.camera_available
    }

    fn capture_frame(&self, _raw: bool) -> Result<CapturedFrame, PlatformError> {
        Ok(CapturedFrame {
            data: vec![0u8; 1024],
            width: 64,
            height: 64,
            format: "jpeg".to_string(),
            metadata: FrameMetadata::default(),
        })
    }

    fn capture_bracket(
        &self,
        config: &BracketConfig,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<CapturedFrame>, PlatformError> {
        let mut frames = Vec::new();
        for i in 0..config.frame_count {
            progress(i + 1, config.frame_count);
            frames.push(CapturedFrame {
                data: vec![0u8; 1024],
                width: 64,
                height: 64,
                format: "jpeg".to_string(),
                metadata: FrameMetadata {
                    ev_compensation: config.ev_for_frame(i),
                    focus_distance_m: config.focus_for_frame(i).unwrap_or(0.0),
                    ..FrameMetadata::default()
                },
            });
        }
        Ok(frames)
    }

    fn start_panorama(&self, _config: &PanoConfig) -> Result<(), PlatformError> {
        Ok(())
    }

    fn capture_pano_frame(&self) -> Result<CapturedFrame, PlatformError> {
        self.capture_frame(false)
    }

    fn stop_panorama(&self) -> Result<Vec<CapturedFrame>, PlatformError> {
        Ok(Vec::new())
    }

    fn device_orientation(&self) -> DeviceOrientation {
        self.orientation
    }

    fn gyroscope_available(&self) -> bool {
        self.gyroscope_available
    }

    fn accelerometer_available(&self) -> bool {
        true
    }

    fn show_progress_notification(
        &self,
        _title: &str,
        _progress: f32,
    ) -> Result<(), PlatformError> {
        Ok(())
    }

    fn hide_progress_notification(&self) -> Result<(), PlatformError> {
        Ok(())
    }

    fn share_file(&self, _path: &Path) -> Result<(), PlatformError> {
        Ok(())
    }

    fn haptic_feedback(&self, _style: HapticStyle) {}

    fn platform_name(&self) -> &'static str {
        "mock"
    }

    fn available_storage_bytes(&self) -> Result<u64, PlatformError> {
        Ok(1024 * 1024 * 1024) // 1GB
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_orientation_rotation() {
        assert_eq!(DeviceOrientation::Portrait.rotation_degrees(), 0.0);
        assert_eq!(DeviceOrientation::LandscapeLeft.rotation_degrees(), 90.0);
        assert_eq!(
            DeviceOrientation::PortraitUpsideDown.rotation_degrees(),
            180.0
        );
        assert_eq!(DeviceOrientation::LandscapeRight.rotation_degrees(), 270.0);
    }

    #[test]
    fn test_bracket_config_hdr() {
        let config = BracketConfig::hdr(5, 2.0);
        assert_eq!(config.frame_count, 5);
        assert_eq!(config.ev_step, 2.0);
        assert!(config.raw_format);

        // EV offsets: -4, -2, 0, +2, +4
        assert_eq!(config.ev_for_frame(0), -4.0);
        assert_eq!(config.ev_for_frame(1), -2.0);
        assert_eq!(config.ev_for_frame(2), 0.0);
        assert_eq!(config.ev_for_frame(3), 2.0);
        assert_eq!(config.ev_for_frame(4), 4.0);
    }

    #[test]
    fn test_bracket_config_focus() {
        let config = BracketConfig::focus(3, 0.5, 0.5);
        assert_eq!(config.focus_for_frame(0), Some(0.5));
        assert_eq!(config.focus_for_frame(1), Some(1.0));
        assert_eq!(config.focus_for_frame(2), Some(1.5));
    }

    #[test]
    fn test_pano_config_default() {
        let config = PanoConfig::default();
        assert_eq!(config.direction, PanoDirection::Horizontal);
        assert_eq!(config.min_overlap, 0.3);
        assert!(config.auto_trigger);
    }

    #[test]
    fn test_mock_platform() {
        let platform = MockPlatform::default();
        assert!(platform.camera_available());
        assert!(platform.gyroscope_available());
        assert_eq!(platform.platform_name(), "mock");

        let frame = platform.capture_frame(false).unwrap();
        assert_eq!(frame.width, 64);
        assert_eq!(frame.height, 64);
    }

    #[test]
    fn test_mock_platform_bracket() {
        let platform = MockPlatform::default();
        let config = BracketConfig::hdr(3, 2.0);

        let mut progress_calls = Vec::new();
        let frames = platform
            .capture_bracket(&config, &mut |current, total| {
                progress_calls.push((current, total));
            })
            .unwrap();

        assert_eq!(frames.len(), 3);
        assert_eq!(progress_calls.len(), 3);
        assert_eq!(frames[0].metadata.ev_compensation, -2.0);
        assert_eq!(frames[1].metadata.ev_compensation, 0.0);
        assert_eq!(frames[2].metadata.ev_compensation, 2.0);
    }

    #[test]
    fn test_mock_platform_import() {
        let platform = MockPlatform::default();
        let result = platform
            .import_document(Path::new("/tmp/photo.jpg"), "photo.jpg")
            .unwrap();
        assert_eq!(result.original_name, "photo.jpg");
        assert_eq!(result.format, "jpeg");
    }
}
