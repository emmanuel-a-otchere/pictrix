//! Platform FFI bindings for Pictrix.
//!
//! This crate bridges the shared Rust codebase with native platform APIs:
//!
//! - **Android**: JNI bindings via the `jni` crate. Kotlin/Swift code calls
//!   Rust through `extern "C"` functions; Rust calls back into Android APIs
//!   through JNI.
//!
//! - **iOS**: Objective-C runtime bindings via the `objc` crate. Swift code
//!   calls Rust through a C ABI; Rust calls into iOS APIs through Objective-C
//!   message sends.
//!
//! - **Desktop/Stub**: A stub implementation for development and testing on
//!   desktop targets. Returns mock data for all platform operations.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────┐
//! │           Native App (Kotlin/Swift)      │
//! └──────────────┬──────────────────────────┘
//!                │ C ABI / JNI
//! ┌──────────────▼──────────────────────────┐
//! │           mobile-ffi                     │
//! │  ┌──────────┐  ┌──────────┐  ┌────────┐ │
//! │  │ android/ │  │   ios/   │  │ stub/  │ │
//! │  └──────────┘  └──────────┘  └────────┘ │
//! └──────────────┬──────────────────────────┘
//!                │ Platform trait
//! ┌──────────────▼──────────────────────────┐
//! │           mobile-app                     │
//! │         (services, state)                │
//! └──────────────────────────────────────────┘
//! ```

pub mod ffi;

#[cfg(target_os = "android")]
pub mod android;

#[cfg(target_os = "ios")]
pub mod ios;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod stub;

// Re-export the active platform implementation
#[cfg(target_os = "android")]
pub use android::AndroidPlatform as ActivePlatform;

#[cfg(target_os = "ios")]
pub use ios::IosPlatform as ActivePlatform;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use stub::StubPlatform as ActivePlatform;
