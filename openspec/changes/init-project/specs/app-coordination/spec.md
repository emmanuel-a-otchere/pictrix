# Delta for App Coordination Specification

## ADDED Requirements


## Purpose

Defines the app coordination layer (`mobile-app`) — application state management,
service layer, platform trait abstraction, job scheduling, and merge/capture
orchestration. This crate has NO dependency on egui/eframe — it is
presentation-independent.



### Requirement: Presentation Independence
`mobile-app` SHALL NOT depend on egui, eframe, or any UI framework.
It SHALL expose state and services that the UI layer (`mobile-ui`) consumes.

#### Scenario: Dependency verification
- GIVEN the `mobile-app` crate
- WHEN `cargo tree -p mobile-app` is run
- THEN no `egui`, `eframe`, or `design-*` crates appear
- AND `cargo xtask arch-check` passes

### Requirement: Platform Trait Abstraction
The app coordination layer SHALL define a `Platform` trait that abstracts
all OS-specific services. Each platform (Android, iOS) SHALL provide
an implementation of this trait.

#### Scenario: Platform-agnostic code
- GIVEN a service that needs to pick a document
- WHEN the service calls `platform.pick_documents()`
- THEN the call is dispatched to the correct platform implementation
- AND the service code is identical on both platforms

#### Scenario: Platform capability query
- GIVEN code that needs to know if gyroscope is available
- WHEN `platform.gyroscope_available()` is called
- THEN the correct platform-specific answer is returned
- AND the calling code does not need platform-specific branches

### Requirement: State Management
The app coordination layer SHALL manage all application state through
dedicated state structs (DevelopState, LibraryState, MergeState, CaptureState,
ExportState, etc.). State SHALL be owned by the app and mutated through
explicit actions.

#### Scenario: Edit state change
- GIVEN a photo is open in Develop
- WHEN the user adjusts exposure
- THEN `DevelopState` is updated via an action
- AND the change is recorded in undo history
- AND the sidecar persistence is scheduled

### Requirement: Service Layer
The app coordination layer SHALL provide presentation-independent services
for complex workflows (merge, capture, export, AI). Services SHALL report
progress through callbacks and failures through typed errors.

#### Scenario: Merge service
- GIVEN a merge request with selected frames
- WHEN `MergeService::start_merge()` is called
- THEN the service validates inputs
- AND stages files if needed
- AND calls the appropriate GPU merge function
- AND reports progress through the callback
- AND returns the result or a typed error

### Requirement: Job Scheduling
The app coordination layer SHALL manage background jobs with proper
cancellation, progress reporting, and result delivery. Jobs SHALL use
channel-based communication with the UI.

#### Scenario: Cancellable export
- GIVEN an export job is running
- WHEN the user cancels
- THEN the cancellation flag is set
- AND the worker checks the flag between steps
- AND partial output is cleaned up
- AND a cancellation result is sent

### Requirement: Merge Orchestration
The app coordination layer SHALL orchestrate merge operations through
`MergeService`, handling input validation, file staging, GPU dispatch,
progress reporting, and result saving.

#### Scenario: HDR merge orchestration
- GIVEN 3 selected bracket frames
- WHEN `MergeService::start_hdr_merge()` is called
- THEN frames are validated as a proper bracket
- AND files are staged to local paths (if from media library)
- AND `mobile_gpu::merge_hdr_bracket()` is called
- AND progress is reported at each step
- AND the merged TIFF is saved to the library

### Requirement: Capture Orchestration
The app coordination layer SHALL orchestrate capture sessions through
`CaptureService`, managing camera configuration, frame capture sequences,
sensor data collection, and merge triggering.

#### Scenario: Bracket capture orchestration
- GIVEN a bracket capture request
- WHEN `CaptureService::start_bracket_capture()` is called
- THEN the camera is configured via `Platform` trait
- AND frames are captured sequentially
- AND each frame is saved to a staging directory
- AND sensor data is collected alongside frames
- AND `MergeService` is invoked when capture completes

### Requirement: Sidecar Persistence
The app coordination layer SHALL manage sidecar persistence — scheduling
saves, handling conflicts, and ensuring edits are never lost.

#### Scenario: Debounced sidecar save
- GIVEN the user is dragging an exposure slider
- WHEN the value changes rapidly
- THEN sidecar saves are debounced
- AND only the final value is persisted
- AND no data is lost if the app crashes mid-drag

## Stack

| Component | Technology |
|---|---|
| Language | Rust |
| Async | `std::sync::mpsc` channels, `std::thread` |
| State | Plain Rust structs with explicit mutation |
| Errors | `anyhow`, typed error enums |
| Platform abstraction | `dyn Platform` trait |
| Serialization | `serde`, `serde_json` (for sidecars) |

## Module Map

| Module | Responsibility |
|---|---|
| `platform.rs` | `Platform` trait definition |
| `app/mod.rs` | App state container |
| `app/develop_state.rs` | Edit state, undo history |
| `app/library_state.rs` | Library browsing state |
| `app/merge_state.rs` | Merge job coordination (NEW) |
| `app/capture_state.rs` | Capture session state (NEW) |
| `app/export_state.rs` | Export coordination |
| `app/preview_state.rs` | Preview rendering state |
| `app/ai_state.rs` | AI feature state |
| `app/mask_state.rs` | Mask editing state |
| `app/persistence_state.rs` | Sidecar save scheduling |
| `app/job_state.rs` | Background job management |
| `services/mod.rs` | Service layer root |
| `services/merge_service.rs` | Merge orchestration (NEW) |
| `services/capture_service.rs` | Capture orchestration (NEW) |
| `services/export_service.rs` | Export orchestration |
| `services/ai_service.rs` | AI feature orchestration |
| `services/library_service.rs` | Library operations |

## Platform Trait

```rust
pub trait Platform: Send + Sync {
    // Storage
    fn import_document(&self, path: &Path, name: &str) -> Result<ImportedDocument>;
    fn export_document(&self, data: &[u8], name: &str) -> Result<PublishedExport>;
    fn list_library(&self) -> Result<Vec<LibraryDocument>>;

    // Pickers
    fn pick_documents(&self, filter: PickFilter) -> Result<Vec<PickedDocument>>;
    fn pick_folder(&self) -> Result<PickedFolder>;

    // Camera (NEW — critical for computational photography)
    fn capture_bracket(&self, config: BracketConfig) -> Result<Vec<CapturedFrame>>;
    fn capture_panorama(&self, config: PanoConfig) -> Result<Vec<CapturedFrame>>;
    fn capture_focus_stack(&self, config: FocusConfig) -> Result<Vec<CapturedFrame>>;

    // Sensors (NEW)
    fn device_orientation(&self) -> DeviceOrientation;
    fn gyroscope_available(&self) -> bool;
    fn start_motion_updates(&self, callback: MotionCallback) -> Result<()>;
    fn stop_motion_updates(&self);

    // Notifications
    fn show_task_notification(&self, title: &str, progress: f32) -> Result<()>;
    fn hide_task_notification(&self);

    // Sharing
    fn share_file(&self, path: &Path) -> Result<()>;
}
```

## Crate Boundaries

| Crate | May Depend On | Must Not Depend On |
|---|---|---|
| `mobile-app` | `mobile-core`, `mobile-gpu`, `mobile-ai`, `mobile-ffi` | egui, eframe, `design-*` |
