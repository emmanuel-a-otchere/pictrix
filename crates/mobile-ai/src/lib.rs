//! On-device AI inference engine for Pictrix.
//!
//! This crate provides AI-powered features running entirely on-device:
//! - **Denoise**: Greycard AI denoising (fast and quality tiers)
//! - **Object removal**: LaMa inpainting for unwanted objects
//! - **Subject masking**: BiRefNet / SAM 2.1 for subject selection
//! - **AI-assisted stacking**: Ghost detection, alignment refinement
//! - **AI-assisted capture**: Scene detection, bracket suggestion
//!
//! All inference runs on-device via ONNX Runtime. No image data leaves
//! the device. Models are downloaded once, SHA-256 verified, and cached.
//!
//! ## Module overview
//!
//! - [`config`] — AI configuration and device capabilities
//! - [`jobs`] — AI job worker spawning and scheduling
//! - [`slot`] — Process-wide model session slot (one model load at a time)
//! - [`registry`] — Model table, downloads, installation
//! - [`placement`] — CPU/GPU placement and memory admission
//! - [`models`] — AI model implementations (denoise, object, remove, stack, capture)
//! - [`suitability`] — Quality tier suitability ratings

pub mod config;
pub mod jobs;
pub mod models;
pub mod placement;
pub mod registry;
pub mod slot;
pub mod suitability;

pub use config::{AiConfig, DeviceCapabilities, QualityTier};
pub use jobs::{AiJob, AiJobHandle, AiJobScheduler, AiJobStatus};
pub use registry::{ModelEntry, ModelRegistry};
pub use slot::ModelSlot;
pub use suitability::SuitabilityRating;
