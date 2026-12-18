//! Android platform implementation via JNI.
//!
//! This module is only compiled when targeting Android. It provides:
//! - `AndroidPlatform`: implements the `Platform` trait using JNI calls
//! - JNI entry points that Kotlin code calls into
//!
//! The Kotlin side provides a `PictrixBridge` class that Rust calls back
//! into for camera, storage, sensors, and other OS services.

mod jni_bridge;
mod platform;

pub use platform::AndroidPlatform;
