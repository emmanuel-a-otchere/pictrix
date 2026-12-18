//! iOS platform implementation via Objective-C runtime.
//!
//! This module is only compiled when targeting iOS. It provides:
//! - `IosPlatform`: implements the `Platform` trait using Objective-C calls
//! - C ABI entry points that Swift code calls into
//!
//! The Swift side provides a `PictrixBridge` class that Rust calls back
//! into for camera (AVFoundation), storage (FileManager), sensors
//! (CoreMotion), and other OS services.

mod objc_bridge;
mod platform;

pub use platform::IosPlatform;
