//! Core engine for Pictrix.
//!
//! Ported from CalibRaw's `calibraw-core` crate. Provides:
//! - Color mathematics (color spaces, white balance, tone mapping)
//! - Matrix operations for color transforms
//! - Sidecar format for non-destructive edit persistence
//! - Processing pipeline module system
//! - Unified stacking framework (HDR, focus, panorama, burst, night)
//! - Homography-based alignment (shared by all stacking operations)
//!
//! This crate has NO dependencies on GPU, AI, UI, or FFI crates.

pub mod color_math;
mod icc;
pub mod matrix;
pub mod pipeline;
pub mod raster;
pub mod sidecar;

/// Source revision of the CalibRaw codebase this was ported from.
pub const SOURCE_REVISION: &str = "ported-from-calibraw";
