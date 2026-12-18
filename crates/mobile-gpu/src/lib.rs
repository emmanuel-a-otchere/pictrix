//! GPU rendering pipeline for Pictrix.
//!
//! Ported from CalibRaw's `calibraw-gpu` crate. Provides:
//! - Headless wgpu device management (Vulkan on Android, Metal on iOS)
//! - Memory budget enforcement for constrained devices
//! - WGSL shader compilation and pipeline caching
//! - GPU-accelerated stacking operations (HDR, focus, panorama, burst, night)
//!
//! This crate depends on `mobile-core` for image types and parameters,
//! but has no dependency on UI or platform crates.

pub mod device;
pub mod memory;
pub mod pipeline;
pub mod shaders;

pub use device::{
    base_device_limits, processing_backends, GpuDevice, GpuDeviceError, GpuDeviceRequest,
};
pub use memory::{MemoryBudget, MemoryTracker};
pub use pipeline::{GpuPipeline, PipelineCache};
pub use shaders::{ShaderRegistry, ShaderSource};

/// Re-export wgpu for consumers that need direct access.
pub use wgpu;
