//! Application coordination layer for Pictrix.
//!
//! This crate is presentation-independent: it manages application state,
//! services, platform abstraction, and job scheduling without any UI
//! framework dependency. The `mobile-ui` crate consumes this layer.
//!
//! ## Module overview
//!
//! - [`platform`] — `Platform` trait abstracting OS-specific services
//! - [`state`] — Application state structs (Develop, Library, Merge, Capture, Export)
//! - [`services`] — Business logic services (merge, capture, export, library)
//! - [`jobs`] — Background job scheduling with cancellation and progress

pub mod jobs;
pub mod platform;
pub mod services;
pub mod state;

pub use jobs::{JobHandle, JobProgress, JobScheduler, JobStatus};
pub use platform::{
    BracketConfig, CapturedFrame, DeviceOrientation, ImportResult, PanoConfig, PickedDocument,
    Platform, PlatformError,
};
pub use services::{CaptureService, ExportService, LibraryService, MergeService};
pub use state::{
    AppState, CaptureState, DevelopState, ExportState, LibraryState, MergeState, PhotoId,
};
