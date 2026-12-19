//! Application state management.
//!
//! All application state is owned here and mutated through explicit actions.
//! The UI layer reads state but never mutates it directly.

use crate::platform::FrameMetadata;
use mobile_core::pipeline::basicadj::ExposureParams;
use mobile_core::pipeline::geometry::GeometryTransform;
use mobile_core::pipeline::stack::StackKind;
use serde::{Deserialize, Serialize};

/// Unique identifier for a photo in the library.
pub type PhotoId = String;

/// Unique identifier for a job.
pub type JobId = String;

/// Top-level application state container.
pub struct AppState {
    pub library: LibraryState,
    pub develop: DevelopState,
    pub merge: MergeState,
    pub capture: CaptureState,
    pub export: ExportState,
    pub settings: SettingsState,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            library: LibraryState::new(),
            develop: DevelopState::new(),
            merge: MergeState::new(),
            capture: CaptureState::new(),
            export: ExportState::new(),
            settings: SettingsState::new(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

// === Library State ===

/// A photo entry in the library.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibraryPhoto {
    pub id: PhotoId,
    pub name: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub size_bytes: u64,
    pub timestamp_ms: u64,
    pub has_edits: bool,
    pub stack_kind: Option<StackKind>,
    pub rating: u8,
    pub favorite: bool,
    pub color_label: Option<String>,
    #[serde(default)]
    pub capture_metadata: Option<FrameMetadata>,
}

/// Library browsing state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LibraryState {
    /// All photos in the library.
    pub photos: Vec<LibraryPhoto>,
    /// Currently selected photo IDs.
    pub selection: Vec<PhotoId>,
    /// Active filter.
    pub filter: LibraryFilter,
    /// Sort order.
    pub sort: LibrarySort,
    /// Scroll position (for restoration).
    pub scroll_offset: f32,
    /// Whether the library is loading.
    pub loading: bool,
}

/// Library filter options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryFilter {
    #[default]
    All,
    Raw,
    Edited,
    Favorites,
    Hdr,
    FocusStack,
    Panorama,
    Burst,
    Night,
}

impl LibraryFilter {
    pub fn label(&self) -> &'static str {
        match self {
            LibraryFilter::All => "All",
            LibraryFilter::Raw => "RAW",
            LibraryFilter::Edited => "Edited",
            LibraryFilter::Favorites => "Favorites",
            LibraryFilter::Hdr => "HDR",
            LibraryFilter::FocusStack => "Focus",
            LibraryFilter::Panorama => "Pano",
            LibraryFilter::Burst => "Burst",
            LibraryFilter::Night => "Night",
        }
    }

    /// Check if a photo matches this filter.
    pub fn matches(&self, photo: &LibraryPhoto) -> bool {
        match self {
            LibraryFilter::All => true,
            LibraryFilter::Raw => photo.format == "raw" || photo.format == "dng",
            LibraryFilter::Edited => photo.has_edits,
            LibraryFilter::Favorites => photo.favorite,
            LibraryFilter::Hdr => photo.stack_kind == Some(StackKind::Hdr),
            LibraryFilter::FocusStack => photo.stack_kind == Some(StackKind::Focus),
            LibraryFilter::Panorama => photo.stack_kind == Some(StackKind::Panorama),
            LibraryFilter::Burst => photo.stack_kind == Some(StackKind::Burst),
            LibraryFilter::Night => photo.stack_kind == Some(StackKind::Night),
        }
    }
}

/// Library sort order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibrarySort {
    #[default]
    DateNewest,
    DateOldest,
    NameAscending,
    NameDescending,
    RatingDescending,
}

impl LibraryState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Get filtered and sorted photos.
    pub fn visible_photos(&self) -> Vec<&LibraryPhoto> {
        let mut photos: Vec<&LibraryPhoto> = self
            .photos
            .iter()
            .filter(|p| self.filter.matches(p))
            .collect();

        match self.sort {
            LibrarySort::DateNewest => photos.sort_by_key(|a| std::cmp::Reverse(a.timestamp_ms)),
            LibrarySort::DateOldest => photos.sort_by_key(|a| a.timestamp_ms),
            LibrarySort::NameAscending => photos.sort_by(|a, b| a.name.cmp(&b.name)),
            LibrarySort::NameDescending => photos.sort_by(|a, b| b.name.cmp(&a.name)),
            LibrarySort::RatingDescending => photos.sort_by_key(|a| std::cmp::Reverse(a.rating)),
        }

        photos
    }

    /// Add a photo to the library.
    pub fn add_photo(&mut self, photo: LibraryPhoto) {
        self.photos.push(photo);
    }

    /// Remove a photo from the library.
    pub fn remove_photo(&mut self, id: &str) {
        self.photos.retain(|p| p.id != id);
        self.selection.retain(|s| s != id);
    }

    /// Toggle selection of a photo.
    pub fn toggle_selection(&mut self, id: &str) {
        if let Some(pos) = self.selection.iter().position(|s| s == id) {
            self.selection.remove(pos);
        } else {
            self.selection.push(id.to_string());
        }
    }

    /// Clear selection.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    /// Get a photo by ID.
    pub fn get_photo(&self, id: &str) -> Option<&LibraryPhoto> {
        self.photos.iter().find(|p| p.id == id)
    }

    /// Get a mutable photo by ID.
    pub fn get_photo_mut(&mut self, id: &str) -> Option<&mut LibraryPhoto> {
        self.photos.iter_mut().find(|p| p.id == id)
    }
}

// === Develop State ===

/// A single edit action for undo/redo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditAction {
    /// Description of the edit.
    pub description: String,
    /// Timestamp of the edit.
    pub timestamp_ms: u64,
    /// Serialized state before the edit (for undo).
    pub previous_exposure: ExposureParams,
    pub previous_geometry: GeometryTransform,
}

/// Develop (photo editing) state.
#[derive(Clone, Debug)]
pub struct DevelopState {
    /// Currently open photo ID.
    pub photo_id: Option<PhotoId>,
    /// Current exposure adjustments.
    pub exposure: ExposureParams,
    /// Current geometry transform.
    pub geometry: GeometryTransform,
    /// Active tool.
    pub active_tool: DevelopTool,
    /// Undo stack.
    pub undo_stack: Vec<EditAction>,
    /// Redo stack.
    pub redo_stack: Vec<EditAction>,
    /// Whether the image is loading.
    pub loading: bool,
    /// Zoom level (1.0 = fit).
    pub zoom: f32,
    /// Pan offset.
    pub pan_offset: (f32, f32),
    /// Whether histogram is visible.
    pub show_histogram: bool,
    /// Whether before/after compare is active.
    pub comparing: bool,
    pub revision: u64,
}

/// Active tool in Develop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DevelopTool {
    #[default]
    Adjust,
    Crop,
    Rotate,
    Mask,
    Healing,
    AiDenoise,
}

impl DevelopTool {
    pub fn label(&self) -> &'static str {
        match self {
            DevelopTool::Adjust => "Adjust",
            DevelopTool::Crop => "Crop",
            DevelopTool::Rotate => "Rotate",
            DevelopTool::Mask => "Mask",
            DevelopTool::Healing => "Healing",
            DevelopTool::AiDenoise => "AI Denoise",
        }
    }
}

impl DevelopState {
    pub fn new() -> Self {
        Self {
            photo_id: None,
            exposure: ExposureParams::neutral(),
            geometry: GeometryTransform::identity(),
            active_tool: DevelopTool::Adjust,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            loading: false,
            zoom: 1.0,
            pan_offset: (0.0, 0.0),
            show_histogram: true,
            comparing: false,
            revision: 0,
        }
    }

    /// Open a photo for editing.
    pub fn open_photo(&mut self, photo_id: PhotoId) {
        self.photo_id = Some(photo_id);
        self.exposure = ExposureParams::neutral();
        self.geometry = GeometryTransform::identity();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.zoom = 1.0;
        self.pan_offset = (0.0, 0.0);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Close the current photo.
    pub fn close_photo(&mut self) {
        self.photo_id = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    /// Apply an exposure change, recording it in the undo stack.
    pub fn apply_exposure_change(&mut self, new_exposure: ExposureParams, description: &str) {
        if let Some(_photo_id) = &self.photo_id {
            let action = EditAction {
                description: description.to_string(),
                timestamp_ms: 0, // Would be set by caller with real timestamp
                previous_exposure: self.exposure,
                previous_geometry: self.geometry,
            };
            self.undo_stack.push(action);
            self.redo_stack.clear();
            self.exposure = new_exposure;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Apply a geometry change, recording it in the undo stack.
    pub fn apply_geometry_change(&mut self, new_geometry: GeometryTransform, description: &str) {
        if self.photo_id.is_some() {
            let action = EditAction {
                description: description.to_string(),
                timestamp_ms: 0,
                previous_exposure: self.exposure,
                previous_geometry: self.geometry,
            };
            self.undo_stack.push(action);
            self.redo_stack.clear();
            self.geometry = new_geometry;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Undo the last edit.
    pub fn undo(&mut self) -> bool {
        if let Some(action) = self.undo_stack.pop() {
            let current_exposure = self.exposure;
            let current_geometry = self.geometry;

            self.exposure = action.previous_exposure;
            self.geometry = action.previous_geometry;

            self.redo_stack.push(EditAction {
                description: action.description,
                timestamp_ms: action.timestamp_ms,
                previous_exposure: current_exposure,
                previous_geometry: current_geometry,
            });
            self.revision = self.revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Redo the last undone edit.
    pub fn redo(&mut self) -> bool {
        if let Some(action) = self.redo_stack.pop() {
            let current_exposure = self.exposure;
            let current_geometry = self.geometry;

            self.exposure = action.previous_exposure;
            self.geometry = action.previous_geometry;

            self.undo_stack.push(EditAction {
                description: action.description,
                timestamp_ms: action.timestamp_ms,
                previous_exposure: current_exposure,
                previous_geometry: current_geometry,
            });
            self.revision = self.revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Check if undo is available.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Check if redo is available.
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Check if there are unsaved changes.
    pub fn has_unsaved_changes(&self) -> bool {
        !self.exposure.is_neutral() || !self.geometry.is_identity()
    }
}

impl Default for DevelopState {
    fn default() -> Self {
        Self::new()
    }
}

// === Merge State ===

/// Status of a merge job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeJobStatus {
    Queued,
    Running,
    Complete,
    Failed,
    Cancelled,
}

/// A merge job entry.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MergeJob {
    pub id: JobId,
    pub kind: StackKind,
    pub status: MergeJobStatus,
    pub progress: f32,
    pub phase: String,
    pub frame_ids: Vec<PhotoId>,
    pub result_photo_id: Option<PhotoId>,
    pub error_message: Option<String>,
    pub created_at_ms: u64,
}

/// Merge hub state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MergeState {
    /// Active and recent merge jobs.
    pub jobs: Vec<MergeJob>,
    /// Currently selected frame IDs for a new merge.
    pub pending_frames: Vec<PhotoId>,
    /// Detected stack kind for pending frames.
    pub detected_kind: Option<StackKind>,
    #[serde(default)]
    pub last_error: Option<String>,
}

impl MergeState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new merge job.
    pub fn add_job(&mut self, job: MergeJob) {
        self.jobs.push(job);
    }

    /// Update a job's status.
    pub fn update_job(&mut self, id: &str, status: MergeJobStatus, progress: f32, phase: &str) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.status = status;
            job.progress = progress;
            job.phase = phase.to_string();
        }
    }

    /// Get active (running or queued) jobs.
    pub fn active_jobs(&self) -> Vec<&MergeJob> {
        self.jobs
            .iter()
            .filter(|j| matches!(j.status, MergeJobStatus::Queued | MergeJobStatus::Running))
            .collect()
    }

    /// Get completed jobs.
    pub fn completed_jobs(&self) -> Vec<&MergeJob> {
        self.jobs
            .iter()
            .filter(|j| j.status == MergeJobStatus::Complete)
            .collect()
    }

    /// Get the count of active jobs (for tab badge).
    pub fn active_count(&self) -> usize {
        self.active_jobs().len()
    }
}

// === Capture State ===

/// Capture mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureMode {
    #[default]
    Photo,
    Hdr,
    Panorama,
    Focus,
    Burst,
    Night,
}

impl CaptureMode {
    pub fn label(&self) -> &'static str {
        match self {
            CaptureMode::Photo => "Photo",
            CaptureMode::Hdr => "HDR",
            CaptureMode::Panorama => "Panorama",
            CaptureMode::Focus => "Focus",
            CaptureMode::Burst => "Burst",
            CaptureMode::Night => "Night",
        }
    }

    /// Convert to StackKind for merge operations.
    pub fn to_stack_kind(&self) -> Option<StackKind> {
        match self {
            CaptureMode::Photo => None,
            CaptureMode::Hdr => Some(StackKind::Hdr),
            CaptureMode::Panorama => Some(StackKind::Panorama),
            CaptureMode::Focus => Some(StackKind::Focus),
            CaptureMode::Burst => Some(StackKind::Burst),
            CaptureMode::Night => Some(StackKind::Night),
        }
    }
}

/// Capture session state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CaptureState {
    /// Current capture mode.
    pub mode: CaptureMode,
    /// Whether a capture session is active.
    pub session_active: bool,
    /// Frames captured in the current session.
    pub frames_captured: u32,
    /// Target frame count (for bracket modes).
    pub target_frames: u32,
    /// Whether the camera is initializing.
    pub camera_initializing: bool,
    /// Last error message.
    pub last_error: Option<String>,
    /// Captured frame IDs in the current session.
    pub session_frame_ids: Vec<PhotoId>,
}

impl CaptureState {
    pub fn new() -> Self {
        Self {
            mode: CaptureMode::Photo,
            session_active: false,
            frames_captured: 0,
            target_frames: 1,
            camera_initializing: false,
            last_error: None,
            session_frame_ids: Vec::new(),
        }
    }

    /// Start a capture session.
    pub fn start_session(&mut self, mode: CaptureMode, target_frames: u32) {
        self.mode = mode;
        self.session_active = true;
        self.frames_captured = 0;
        self.target_frames = target_frames;
        self.session_frame_ids.clear();
        self.last_error = None;
    }

    /// Record a captured frame.
    pub fn record_frame(&mut self, photo_id: PhotoId) {
        self.frames_captured += 1;
        self.session_frame_ids.push(photo_id);
    }

    /// Check if the session is complete.
    pub fn is_complete(&self) -> bool {
        self.session_active && self.frames_captured >= self.target_frames
    }

    /// End the capture session.
    pub fn end_session(&mut self) {
        self.session_active = false;
    }

    /// Get capture progress (0.0 - 1.0).
    pub fn progress(&self) -> f32 {
        if self.target_frames == 0 {
            0.0
        } else {
            self.frames_captured as f32 / self.target_frames as f32
        }
    }
}

// === Export State ===

/// Export format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    #[default]
    Jpeg,
    Png,
    Tiff,
    Heif,
}

impl ExportFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            ExportFormat::Jpeg => "jpg",
            ExportFormat::Png => "png",
            ExportFormat::Tiff => "tiff",
            ExportFormat::Heif => "heic",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ExportFormat::Jpeg => "JPEG",
            ExportFormat::Png => "PNG",
            ExportFormat::Tiff => "TIFF",
            ExportFormat::Heif => "HEIF",
        }
    }
}

/// Export state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportState {
    /// Photo being exported.
    pub photo_id: Option<PhotoId>,
    /// Export format.
    pub format: ExportFormat,
    /// Quality (1-100, for JPEG/HEIF).
    pub quality: u8,
    /// Resolution scale (1.0 = full).
    pub scale: f32,
    /// Whether an export is in progress.
    pub exporting: bool,
    /// Export progress (0.0 - 1.0).
    pub progress: f32,
    /// Last error.
    pub last_error: Option<String>,
}

impl ExportState {
    pub fn new() -> Self {
        Self {
            photo_id: None,
            format: ExportFormat::Jpeg,
            quality: 90,
            scale: 1.0,
            exporting: false,
            progress: 0.0,
            last_error: None,
        }
    }

    /// Start an export.
    pub fn start_export(&mut self, photo_id: PhotoId) {
        self.photo_id = Some(photo_id);
        self.exporting = true;
        self.progress = 0.0;
        self.last_error = None;
    }

    /// Update export progress.
    pub fn update_progress(&mut self, progress: f32) {
        self.progress = progress.clamp(0.0, 1.0);
    }

    /// Complete the export.
    pub fn complete_export(&mut self) {
        self.exporting = false;
        self.progress = 1.0;
    }

    /// Fail the export.
    pub fn fail_export(&mut self, error: &str) {
        self.exporting = false;
        self.last_error = Some(error.to_string());
    }
}

impl Default for ExportState {
    fn default() -> Self {
        Self::new()
    }
}

// === Settings State ===

/// Application settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsState {
    /// Active theme ID.
    pub theme_id: String,
    /// Follow system dark mode.
    pub follow_system_theme: bool,
    /// Default capture mode.
    pub default_capture_mode: CaptureMode,
    /// Default HDR bracket count.
    pub hdr_bracket_count: u32,
    /// Default HDR EV step.
    pub hdr_ev_step: f32,
    /// Enable GPU acceleration.
    pub gpu_enabled: bool,
    /// Memory budget tier (0=low, 1=mid, 2=high).
    pub memory_tier: u8,
    /// Enable haptic feedback.
    pub haptic_enabled: bool,
    /// Default export format.
    pub default_export_format: ExportFormat,
    /// Default export quality.
    pub default_export_quality: u8,
}

impl SettingsState {
    pub fn new() -> Self {
        Self {
            theme_id: "plain-grey-dark".to_string(),
            follow_system_theme: true,
            default_capture_mode: CaptureMode::Photo,
            hdr_bracket_count: 3,
            hdr_ev_step: 2.0,
            gpu_enabled: true,
            memory_tier: 1,
            haptic_enabled: true,
            default_export_format: ExportFormat::Jpeg,
            default_export_quality: 90,
        }
    }
}

impl Default for SettingsState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_photo(id: &str, name: &str, timestamp: u64) -> LibraryPhoto {
        LibraryPhoto {
            id: id.to_string(),
            name: name.to_string(),
            path: format!("/photos/{}", name),
            width: 4000,
            height: 3000,
            format: "raw".to_string(),
            size_bytes: 1024 * 1024,
            timestamp_ms: timestamp,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: None,
        }
    }

    #[test]
    fn test_library_state_add_remove() {
        let mut state = LibraryState::new();
        state.add_photo(make_photo("1", "a.jpg", 1000));
        state.add_photo(make_photo("2", "b.jpg", 2000));
        assert_eq!(state.photos.len(), 2);

        state.remove_photo("1");
        assert_eq!(state.photos.len(), 1);
        assert_eq!(state.photos[0].id, "2");
    }

    #[test]
    fn test_library_filter() {
        let mut state = LibraryState::new();
        let mut photo = make_photo("1", "a.jpg", 1000);
        photo.has_edits = true;
        photo.favorite = true;
        photo.stack_kind = Some(StackKind::Hdr);
        state.add_photo(photo);
        state.add_photo(make_photo("2", "b.jpg", 2000));

        state.filter = LibraryFilter::Edited;
        assert_eq!(state.visible_photos().len(), 1);

        state.filter = LibraryFilter::Favorites;
        assert_eq!(state.visible_photos().len(), 1);

        state.filter = LibraryFilter::Hdr;
        assert_eq!(state.visible_photos().len(), 1);

        state.filter = LibraryFilter::All;
        assert_eq!(state.visible_photos().len(), 2);
    }

    #[test]
    fn test_library_sort() {
        let mut state = LibraryState::new();
        state.add_photo(make_photo("1", "b.jpg", 1000));
        state.add_photo(make_photo("2", "a.jpg", 2000));
        state.add_photo(make_photo("3", "c.jpg", 3000));

        state.sort = LibrarySort::DateNewest;
        let photos = state.visible_photos();
        assert_eq!(photos[0].id, "3");

        state.sort = LibrarySort::NameAscending;
        let photos = state.visible_photos();
        assert_eq!(photos[0].name, "a.jpg");
    }

    #[test]
    fn test_library_selection() {
        let mut state = LibraryState::new();
        state.toggle_selection("1");
        state.toggle_selection("2");
        assert_eq!(state.selection.len(), 2);

        state.toggle_selection("1");
        assert_eq!(state.selection.len(), 1);
        assert_eq!(state.selection[0], "2");

        state.clear_selection();
        assert!(state.selection.is_empty());
    }

    #[test]
    fn test_develop_state_open_close() {
        let mut state = DevelopState::new();
        assert!(state.photo_id.is_none());

        state.open_photo("photo-1".to_string());
        assert_eq!(state.photo_id, Some("photo-1".to_string()));

        state.close_photo();
        assert!(state.photo_id.is_none());
    }

    #[test]
    fn test_develop_state_undo_redo() {
        let mut state = DevelopState::new();
        state.open_photo("photo-1".to_string());

        // Apply first edit
        let mut exp1 = ExposureParams::neutral();
        exp1.exposure = 1.0;
        state.apply_exposure_change(exp1, "Exposure +1");
        assert_eq!(state.exposure.exposure, 1.0);
        assert!(state.can_undo());

        // Apply second edit
        let mut exp2 = exp1;
        exp2.contrast = 50.0;
        state.apply_exposure_change(exp2, "Contrast +50");
        assert_eq!(state.exposure.contrast, 50.0);

        // Undo
        assert!(state.undo());
        assert_eq!(state.exposure.contrast, 0.0);
        assert_eq!(state.exposure.exposure, 1.0);
        assert!(state.can_redo());

        // Undo again
        assert!(state.undo());
        assert_eq!(state.exposure.exposure, 0.0);
        assert!(!state.can_undo());

        // Redo
        assert!(state.redo());
        assert_eq!(state.exposure.exposure, 1.0);
    }

    #[test]
    fn test_develop_state_undo_clears_redo() {
        let mut state = DevelopState::new();
        state.open_photo("photo-1".to_string());

        let mut exp = ExposureParams::neutral();
        exp.exposure = 1.0;
        state.apply_exposure_change(exp, "Edit 1");
        state.undo();
        assert!(state.can_redo());

        // New edit should clear redo stack
        let mut exp2 = ExposureParams::neutral();
        exp2.exposure = 2.0;
        state.apply_exposure_change(exp2, "Edit 2");
        assert!(!state.can_redo());
    }

    #[test]
    fn test_merge_state() {
        let mut state = MergeState::new();

        state.add_job(MergeJob {
            id: "job-1".to_string(),
            kind: StackKind::Hdr,
            status: MergeJobStatus::Running,
            progress: 0.5,
            phase: "Merging".to_string(),
            frame_ids: vec!["f1".to_string(), "f2".to_string()],
            result_photo_id: None,
            error_message: None,
            created_at_ms: 1000,
        });

        state.add_job(MergeJob {
            id: "job-2".to_string(),
            kind: StackKind::Focus,
            status: MergeJobStatus::Complete,
            progress: 1.0,
            phase: "Complete".to_string(),
            frame_ids: vec!["f3".to_string()],
            result_photo_id: Some("result-1".to_string()),
            error_message: None,
            created_at_ms: 2000,
        });

        assert_eq!(state.active_count(), 1);
        assert_eq!(state.completed_jobs().len(), 1);

        state.update_job("job-1", MergeJobStatus::Complete, 1.0, "Complete");
        assert_eq!(state.active_count(), 0);
        assert_eq!(state.completed_jobs().len(), 2);
    }

    #[test]
    fn test_capture_state() {
        let mut state = CaptureState::new();
        assert!(!state.session_active);

        state.start_session(CaptureMode::Hdr, 3);
        assert!(state.session_active);
        assert_eq!(state.target_frames, 3);
        assert_eq!(state.progress(), 0.0);

        state.record_frame("f1".to_string());
        assert_eq!(state.progress(), 1.0 / 3.0);
        assert!(!state.is_complete());

        state.record_frame("f2".to_string());
        state.record_frame("f3".to_string());
        assert!(state.is_complete());

        state.end_session();
        assert!(!state.session_active);
    }

    #[test]
    fn test_capture_mode_stack_kind() {
        assert_eq!(CaptureMode::Photo.to_stack_kind(), None);
        assert_eq!(CaptureMode::Hdr.to_stack_kind(), Some(StackKind::Hdr));
        assert_eq!(CaptureMode::Focus.to_stack_kind(), Some(StackKind::Focus));
        assert_eq!(
            CaptureMode::Panorama.to_stack_kind(),
            Some(StackKind::Panorama)
        );
    }

    #[test]
    fn test_export_state() {
        let mut state = ExportState::new();
        assert!(!state.exporting);

        state.start_export("photo-1".to_string());
        assert!(state.exporting);
        assert_eq!(state.progress, 0.0);

        state.update_progress(0.5);
        assert_eq!(state.progress, 0.5);

        state.complete_export();
        assert!(!state.exporting);
        assert_eq!(state.progress, 1.0);
    }

    #[test]
    fn test_export_format() {
        assert_eq!(ExportFormat::Jpeg.extension(), "jpg");
        assert_eq!(ExportFormat::Tiff.extension(), "tiff");
        assert_eq!(ExportFormat::Heif.label(), "HEIF");
    }

    #[test]
    fn test_settings_default() {
        let settings = SettingsState::new();
        assert_eq!(settings.theme_id, "plain-grey-dark");
        assert!(settings.gpu_enabled);
        assert_eq!(settings.hdr_bracket_count, 3);
    }

    #[test]
    fn test_app_state() {
        let app = AppState::new();
        assert!(app.library.photos.is_empty());
        assert!(app.develop.photo_id.is_none());
        assert!(!app.capture.session_active);
    }
}
