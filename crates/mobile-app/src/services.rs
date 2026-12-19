//! Business logic services.
//!
//! Services orchestrate complex workflows using the Platform trait
//! and mobile-core/mobile-gpu engines. They are presentation-independent.

use crate::platform::{BracketConfig, CapturedFrame, PanoConfig, Platform, PlatformError};
use crate::state::{
    CaptureMode, CaptureState, ExportState, LibraryPhoto, LibraryState, MergeJob, MergeJobStatus,
    MergeState, PhotoId,
};
use mobile_core::pipeline::stack::{
    StackFrame, StackInput, StackKind, StackOptions, StackOutput, StackRegistry,
};
use mobile_core::raster::RasterImage;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Generate a unique ID.
fn generate_id(prefix: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("{}-{}", prefix, timestamp)
}

/// Library service — manages photo import, listing, and deletion.
pub struct LibraryService {
    platform: Arc<dyn Platform>,
}

impl LibraryService {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self { platform }
    }

    /// Import a document into the library.
    pub fn import(
        &self,
        state: &mut LibraryState,
        path: &std::path::Path,
        name: &str,
    ) -> Result<PhotoId, PlatformError> {
        let result = self.platform.import_document(path, name)?;
        let photo_id = result.photo_id.clone();

        let photo = LibraryPhoto {
            id: result.photo_id,
            name: result.original_name,
            path: result.local_path.display().to_string(),
            width: 0, // Would be read from image metadata
            height: 0,
            format: result.format,
            size_bytes: result.size_bytes,
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: None,
        };

        state.add_photo(photo);
        Ok(photo_id)
    }

    /// Refresh the library from the platform.
    pub fn refresh(&self, state: &mut LibraryState) -> Result<(), PlatformError> {
        state.loading = true;
        let items = self.platform.list_library()?;

        state.photos.clear();
        for item in items {
            state.add_photo(LibraryPhoto {
                id: item.photo_id,
                name: item.original_name,
                path: item.local_path.display().to_string(),
                width: 0,
                height: 0,
                format: item.format,
                size_bytes: item.size_bytes,
                timestamp_ms: 0,
                has_edits: false,
                stack_kind: None,
                rating: 0,
                favorite: false,
                color_label: None,
                capture_metadata: None,
            });
        }
        state.loading = false;
        Ok(())
    }

    /// Delete a photo from the library.
    pub fn delete(&self, state: &mut LibraryState, photo_id: &str) -> Result<(), PlatformError> {
        self.platform.delete_document(photo_id)?;
        state.remove_photo(photo_id);
        Ok(())
    }

    /// Toggle favorite status.
    pub fn toggle_favorite(&self, state: &mut LibraryState, photo_id: &str) {
        if let Some(photo) = state.get_photo_mut(photo_id) {
            photo.favorite = !photo.favorite;
        }
    }

    /// Set photo rating.
    pub fn set_rating(&self, state: &mut LibraryState, photo_id: &str, rating: u8) {
        if let Some(photo) = state.get_photo_mut(photo_id) {
            photo.rating = rating.min(5);
        }
    }
}

/// Merge service — orchestrates stacking operations.
pub struct MergeService {
    platform: Arc<dyn Platform>,
    registry: StackRegistry,
}

impl MergeService {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self {
            platform,
            registry: StackRegistry::new(),
        }
    }

    pub fn default_options(&self, kind: StackKind) -> Result<StackOptions, MergeError> {
        self.registry
            .get(kind)
            .map(|operation| operation.default_options())
            .ok_or(MergeError::UnsupportedKind(kind))
    }

    /// Detect the appropriate stack kind from captured frames.
    pub fn detect_stack_kind(frames: &[CapturedFrame]) -> Option<StackKind> {
        if frames.len() < 2 {
            return None;
        }

        // Check for exposure bracketing (HDR)
        let ev_values: Vec<f32> = frames.iter().map(|f| f.metadata.ev_compensation).collect();
        let ev_varies = ev_values.windows(2).any(|w| (w[0] - w[1]).abs() > 0.1);
        let focus_varies = frames.windows(2).any(|w| {
            (w[0].metadata.focus_distance_m - w[1].metadata.focus_distance_m).abs() > 0.01
        });

        if ev_varies && !focus_varies {
            return Some(StackKind::Hdr);
        }
        if focus_varies && !ev_varies {
            return Some(StackKind::Focus);
        }

        // Check timing for burst (rapid succession)
        let time_diffs: Vec<u64> = frames
            .windows(2)
            .map(|w| {
                w[1].metadata
                    .timestamp_ms
                    .saturating_sub(w[0].metadata.timestamp_ms)
            })
            .collect();
        let avg_interval = if time_diffs.is_empty() {
            0
        } else {
            time_diffs.iter().sum::<u64>() / time_diffs.len() as u64
        };

        if avg_interval > 0 && avg_interval < 500 {
            // Rapid capture = burst or night
            let avg_iso = frames.iter().map(|f| f.metadata.iso).sum::<f32>() / frames.len() as f32;
            if avg_iso > 800.0 {
                return Some(StackKind::Night);
            }
            return Some(StackKind::Burst);
        }

        // Default to panorama for sequential non-bracket captures
        Some(StackKind::Panorama)
    }

    /// Start a merge job.
    pub fn start_merge(
        &self,
        state: &mut MergeState,
        kind: StackKind,
        frame_ids: Vec<PhotoId>,
        frames_data: Vec<StackFrame>,
        options: StackOptions,
    ) -> Result<JobId, MergeError> {
        let operation = self
            .registry
            .get(kind)
            .ok_or(MergeError::UnsupportedKind(kind))?;

        let input = StackInput {
            frames: frames_data,
            options,
        };

        operation.validate(&input)?;

        let job_id = generate_id("merge");
        let job = MergeJob {
            id: job_id.clone(),
            kind,
            status: MergeJobStatus::Queued,
            progress: 0.0,
            phase: "Queued".to_string(),
            frame_ids,
            result_photo_id: None,
            error_message: None,
            created_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        };

        state.add_job(job);
        Ok(job_id)
    }

    /// Execute a merge job (blocking — call from a background thread).
    pub fn execute_merge(
        &self,
        state: &mut MergeState,
        job_id: &str,
        frames_data: Vec<StackFrame>,
        options: StackOptions,
        progress_callback: &mut dyn FnMut(f32, &str),
    ) -> Result<StackOutput, MergeError> {
        // Find the job to get its kind
        let kind = state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .map(|j| j.kind)
            .ok_or_else(|| MergeError::JobNotFound(job_id.to_string()))?;

        let operation = self
            .registry
            .get(kind)
            .ok_or(MergeError::UnsupportedKind(kind))?;

        state.update_job(job_id, MergeJobStatus::Running, 0.0, "Starting");

        let input = StackInput {
            frames: frames_data,
            options,
        };

        let result = operation.execute(&input, &mut |progress| {
            state.update_job(
                job_id,
                MergeJobStatus::Running,
                progress.overall_progress,
                progress.phase.label(),
            );
            progress_callback(progress.overall_progress, progress.phase.label());
        });

        match result {
            Ok(output) => {
                state.update_job(job_id, MergeJobStatus::Complete, 1.0, "Complete");
                if let Some(job) = state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.result_photo_id = Some(generate_id("result"));
                }
                Ok(output)
            }
            Err(e) => {
                state.update_job(job_id, MergeJobStatus::Failed, 0.0, "Failed");
                if let Some(job) = state.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.error_message = Some(e.to_string());
                }
                Err(MergeError::ProcessingFailed(e.to_string()))
            }
        }
    }

    pub fn save_output(
        &self,
        output: &StackOutput,
        job_id: &str,
    ) -> Result<LibraryPhoto, MergeError> {
        let image = RasterImage::new(output.width, output.height, output.data.clone())
            .map_err(|error| MergeError::ProcessingFailed(error.to_string()))?;
        let bytes = image
            .encode_tiff(output.master_samples())
            .map_err(|error| MergeError::ProcessingFailed(error.to_string()))?;
        let name = format!("pictrix-{}-{}.tiff", output.kind.label(), job_id)
            .replace(' ', "-")
            .to_lowercase();
        let saved = self.platform.save_library_document(&bytes, &name, "tiff")?;
        Ok(LibraryPhoto {
            id: saved.photo_id,
            name: saved.original_name,
            path: saved.local_path.display().to_string(),
            width: output.width,
            height: output.height,
            format: saved.format,
            size_bytes: saved.size_bytes,
            timestamp_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            has_edits: false,
            stack_kind: Some(output.kind),
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: None,
        })
    }

    /// Cancel a merge job.
    pub fn cancel_merge(&self, state: &mut MergeState, job_id: &str) {
        state.update_job(job_id, MergeJobStatus::Cancelled, 0.0, "Cancelled");
    }
}

/// Capture service — orchestrates camera capture sessions.
pub struct CaptureService {
    platform: Arc<dyn Platform>,
}

impl CaptureService {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self { platform }
    }

    /// Capture a single photo.
    pub fn capture_photo(
        &self,
        state: &mut CaptureState,
        library: &mut LibraryState,
        raw: bool,
    ) -> Result<PhotoId, PlatformError> {
        if !self.platform.camera_available() {
            return Err(PlatformError::CameraUnavailable(
                "Camera not available".to_string(),
            ));
        }

        let frame = self.platform.capture_frame(raw)?;
        let photo_id = generate_id("photo");

        // In a real implementation, frame.data would be saved to storage
        // and the path would be used here
        let photo = LibraryPhoto {
            id: photo_id.clone(),
            name: format!("{}.{}", photo_id, frame.format),
            path: format!("/captures/{}.{}", photo_id, frame.format),
            width: frame.width,
            height: frame.height,
            format: frame.format.clone(),
            size_bytes: frame.data.len() as u64,
            timestamp_ms: frame.metadata.timestamp_ms,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: Some(frame.metadata.clone()),
        };

        library.add_photo(photo);
        state.record_frame(photo_id.clone());

        Ok(photo_id)
    }

    /// Start a bracket capture session (HDR or focus).
    pub fn start_bracket_capture(
        &self,
        state: &mut CaptureState,
        config: &BracketConfig,
    ) -> Result<(), PlatformError> {
        if !self.platform.camera_available() {
            return Err(PlatformError::CameraUnavailable(
                "Camera not available".to_string(),
            ));
        }

        let mode = if config.focus_step_m.is_some() {
            CaptureMode::Focus
        } else {
            CaptureMode::Hdr
        };

        state.start_session(mode, config.frame_count);
        Ok(())
    }

    /// Execute a bracket capture (blocking — call from background thread).
    pub fn execute_bracket_capture(
        &self,
        state: &mut CaptureState,
        library: &mut LibraryState,
        config: &BracketConfig,
        progress_callback: &mut dyn FnMut(u32, u32),
    ) -> Result<Vec<PhotoId>, PlatformError> {
        let frames = self.platform.capture_bracket(config, progress_callback)?;

        let mut photo_ids = Vec::new();
        for frame in &frames {
            let photo_id = generate_id("bracket");
            let photo = LibraryPhoto {
                id: photo_id.clone(),
                name: format!("{}.{}", photo_id, frame.format),
                path: format!("/captures/{}.{}", photo_id, frame.format),
                width: frame.width,
                height: frame.height,
                format: frame.format.clone(),
                size_bytes: frame.data.len() as u64,
                timestamp_ms: frame.metadata.timestamp_ms,
                has_edits: false,
                stack_kind: None,
                rating: 0,
                favorite: false,
                color_label: None,
                capture_metadata: Some(frame.metadata.clone()),
            };
            library.add_photo(photo);
            state.record_frame(photo_id.clone());
            photo_ids.push(photo_id);
        }

        state.end_session();
        Ok(photo_ids)
    }

    /// Start a panorama capture session.
    pub fn start_panorama(
        &self,
        state: &mut CaptureState,
        config: &PanoConfig,
    ) -> Result<(), PlatformError> {
        self.platform.start_panorama(config)?;
        state.start_session(CaptureMode::Panorama, config.max_frames);
        Ok(())
    }

    /// Capture the next panorama frame.
    pub fn capture_pano_frame(
        &self,
        state: &mut CaptureState,
        library: &mut LibraryState,
    ) -> Result<PhotoId, PlatformError> {
        let frame = self.platform.capture_pano_frame()?;
        let photo_id = generate_id("pano");

        let photo = LibraryPhoto {
            id: photo_id.clone(),
            name: format!("{}.{}", photo_id, frame.format),
            path: format!("/captures/{}.{}", photo_id, frame.format),
            width: frame.width,
            height: frame.height,
            format: frame.format.clone(),
            size_bytes: frame.data.len() as u64,
            timestamp_ms: frame.metadata.timestamp_ms,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: Some(frame.metadata.clone()),
        };

        library.add_photo(photo);
        state.record_frame(photo_id.clone());

        Ok(photo_id)
    }

    /// Stop panorama capture and return frame IDs.
    pub fn stop_panorama(&self, state: &mut CaptureState) -> Result<Vec<PhotoId>, PlatformError> {
        let _frames = self.platform.stop_panorama()?;
        let ids = state.session_frame_ids.clone();
        state.end_session();
        Ok(ids)
    }
}

/// Export service — handles photo export.
pub struct ExportService {
    platform: Arc<dyn Platform>,
}

impl ExportService {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self { platform }
    }

    /// Export a photo (blocking — call from background thread).
    pub fn export(
        &self,
        state: &mut ExportState,
        image_data: &[u8],
        name: &str,
        progress_callback: &mut dyn FnMut(f32),
    ) -> Result<std::path::PathBuf, PlatformError> {
        state.update_progress(0.1);
        progress_callback(0.1);

        let format_str = state.format.extension();
        state.update_progress(0.3);
        progress_callback(0.3);

        let path = self
            .platform
            .export_document(image_data, name, format_str)?;

        state.update_progress(0.9);
        progress_callback(0.9);

        state.complete_export();
        progress_callback(1.0);

        Ok(path)
    }

    /// Share an exported file.
    pub fn share(&self, path: &std::path::Path) -> Result<(), PlatformError> {
        self.platform.share_file(path)
    }
}

/// Merge service errors.
#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    #[error("Unsupported stack kind: {0:?}")]
    UnsupportedKind(StackKind),

    #[error("Job not found: {0}")]
    JobNotFound(String),

    #[error("Validation failed: {0}")]
    ValidationFailed(String),

    #[error("Processing failed: {0}")]
    ProcessingFailed(String),

    #[error("Platform storage failed: {0}")]
    Platform(#[from] PlatformError),
}

impl From<mobile_core::pipeline::stack::StackError> for MergeError {
    fn from(e: mobile_core::pipeline::stack::StackError) -> Self {
        MergeError::ValidationFailed(e.to_string())
    }
}

// Re-export JobId from state
pub use crate::state::JobId;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::MockPlatform;

    fn make_captured_frame(ev: f32, focus: f32, timestamp: u64, iso: f32) -> CapturedFrame {
        CapturedFrame {
            data: vec![0u8; 100],
            width: 64,
            height: 64,
            format: "jpeg".to_string(),
            metadata: crate::platform::FrameMetadata {
                ev_compensation: ev,
                focus_distance_m: focus,
                timestamp_ms: timestamp,
                iso,
                ..Default::default()
            },
        }
    }

    #[test]
    fn test_detect_hdr() {
        let frames = vec![
            make_captured_frame(-2.0, 0.0, 1000, 100.0),
            make_captured_frame(0.0, 0.0, 2000, 100.0),
            make_captured_frame(2.0, 0.0, 3000, 100.0),
        ];
        assert_eq!(
            MergeService::detect_stack_kind(&frames),
            Some(StackKind::Hdr)
        );
    }

    #[test]
    fn test_detect_focus() {
        let frames = vec![
            make_captured_frame(0.0, 0.5, 1000, 100.0),
            make_captured_frame(0.0, 1.0, 2000, 100.0),
            make_captured_frame(0.0, 2.0, 3000, 100.0),
        ];
        assert_eq!(
            MergeService::detect_stack_kind(&frames),
            Some(StackKind::Focus)
        );
    }

    #[test]
    fn test_detect_burst() {
        let frames = vec![
            make_captured_frame(0.0, 0.0, 1000, 100.0),
            make_captured_frame(0.0, 0.0, 1100, 100.0),
            make_captured_frame(0.0, 0.0, 1200, 100.0),
            make_captured_frame(0.0, 0.0, 1300, 100.0),
        ];
        assert_eq!(
            MergeService::detect_stack_kind(&frames),
            Some(StackKind::Burst)
        );
    }

    #[test]
    fn test_detect_night() {
        let frames = vec![
            make_captured_frame(0.0, 0.0, 1000, 1600.0),
            make_captured_frame(0.0, 0.0, 1100, 1600.0),
            make_captured_frame(0.0, 0.0, 1200, 1600.0),
        ];
        assert_eq!(
            MergeService::detect_stack_kind(&frames),
            Some(StackKind::Night)
        );
    }

    #[test]
    fn test_detect_insufficient_frames() {
        let frames = vec![make_captured_frame(0.0, 0.0, 1000, 100.0)];
        assert_eq!(MergeService::detect_stack_kind(&frames), None);
    }

    #[test]
    fn test_library_service_import() {
        let platform = Arc::new(MockPlatform::default());
        let service = LibraryService::new(platform);
        let mut state = LibraryState::new();

        let id = service
            .import(
                &mut state,
                std::path::Path::new("/tmp/test.jpg"),
                "test.jpg",
            )
            .unwrap();

        assert!(!id.is_empty());
        assert_eq!(state.photos.len(), 1);
    }

    #[test]
    fn test_library_service_favorite() {
        let platform = Arc::new(MockPlatform::default());
        let service = LibraryService::new(platform);
        let mut state = LibraryState::new();

        let id = service
            .import(
                &mut state,
                std::path::Path::new("/tmp/test.jpg"),
                "test.jpg",
            )
            .unwrap();

        assert!(!state.get_photo(&id).unwrap().favorite);
        service.toggle_favorite(&mut state, &id);
        assert!(state.get_photo(&id).unwrap().favorite);
    }

    #[test]
    fn test_capture_service_photo() {
        let platform = Arc::new(MockPlatform::default());
        let service = CaptureService::new(platform);
        let mut capture_state = CaptureState::new();
        let mut library_state = LibraryState::new();

        let id = service
            .capture_photo(&mut capture_state, &mut library_state, false)
            .unwrap();

        assert!(!id.is_empty());
        assert_eq!(library_state.photos.len(), 1);
        assert_eq!(capture_state.frames_captured, 1);
    }

    #[test]
    fn test_capture_service_bracket() {
        let platform = Arc::new(MockPlatform::default());
        let service = CaptureService::new(platform);
        let mut capture_state = CaptureState::new();
        let mut library_state = LibraryState::new();

        let config = BracketConfig::hdr(3, 2.0);
        service
            .start_bracket_capture(&mut capture_state, &config)
            .unwrap();
        assert!(capture_state.session_active);
        assert_eq!(capture_state.mode, CaptureMode::Hdr);

        let ids = service
            .execute_bracket_capture(
                &mut capture_state,
                &mut library_state,
                &config,
                &mut |_, _| {},
            )
            .unwrap();

        assert_eq!(ids.len(), 3);
        assert_eq!(library_state.photos.len(), 3);
        assert!(!capture_state.session_active);
    }

    #[test]
    fn test_export_service() {
        let platform = Arc::new(MockPlatform::default());
        let service = ExportService::new(platform);
        let mut state = ExportState::new();

        state.start_export("photo-1".to_string());

        let path = service
            .export(&mut state, &[0u8; 100], "test", &mut |_| {})
            .unwrap();

        assert!(!state.exporting);
        assert_eq!(state.progress, 1.0);
        assert!(path.to_string_lossy().contains("test"));
    }
}
