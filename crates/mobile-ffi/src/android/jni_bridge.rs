//! JNI bridge — low-level JNI helpers for Android.
//!
//! Provides utilities for:
//! - Attaching the current thread to the JVM
//! - Converting between Rust and JNI types (strings, byte arrays, etc.)
//! - Calling methods on the Kotlin `PictrixBridge` class

#[cfg(target_os = "android")]
use jni::objects::{JObject, JString, JValue};
#[cfg(target_os = "android")]
use jni::sys::{jint, jlong};
#[cfg(target_os = "android")]
use jni::JNIEnv;

/// Convert a Rust string to a JNI string.
#[cfg(target_os = "android")]
pub fn to_jstring<'a>(env: &mut JNIEnv<'a>, s: &str) -> Result<JString<'a>, jni::errors::Error> {
    env.new_string(s)
}

/// Convert a JNI string to a Rust string.
#[cfg(target_os = "android")]
pub fn from_jstring(env: &mut JNIEnv, s: JString) -> Result<String, jni::errors::Error> {
    env.get_string(&s).map(|s| s.into())
}

/// Convert a Rust byte slice to a JNI byte array.
#[cfg(target_os = "android")]
pub fn to_jbytearray<'a>(
    env: &mut JNIEnv<'a>,
    data: &[u8],
) -> Result<JObject<'a>, jni::errors::Error> {
    let array = env.new_byte_array(data.len() as jint)?;
    // Convert to i8 for JNI
    let i8_data: Vec<i8> = data.iter().map(|&b| b as i8).collect();
    env.set_byte_array_region(&array, 0, &i8_data)?;
    Ok(array.into())
}

/// Convert a JNI byte array to a Rust vector.
#[cfg(target_os = "android")]
pub fn from_jbytearray(
    env: &mut JNIEnv,
    array: JObject,
) -> Result<Vec<u8>, jni::errors::Error> {
    let array = array.cast_local()?; // Ensure it's a local reference
    let length = env.get_array_length(&array)?;
    let mut data = vec![0i8; length as usize];
    env.get_byte_array_region(&array, 0, &mut data)?;
    Ok(data.into_iter().map(|b| b as u8).collect())
}

/// JNI entry point called when the native library is loaded.
///
/// Kotlin code triggers this via `System.loadLibrary("pictrix_mobile")`.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn JNI_OnLoad(
    _vm: *mut jni::sys::JavaVM,
    _reserved: *mut std::ffi::c_void,
) -> jint {
    log::info!("[Android] JNI_OnLoad: Pictrix library loaded");
    jni::sys::JNI_VERSION_1_6 as jint
}

/// Example JNI exported function: get the library version.
///
/// Kotlin signature: `external fun getVersion(): String`
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_pictrix_mobile_PictrixBridge_getVersion(
    mut env: JNIEnv,
    _class: JObject,
) -> JString {
    let version = env.new_string("0.1.0").unwrap();
    version
}

/// Example JNI exported function: initialize the app.
///
/// Kotlin signature: `external fun initialize(libraryPath: String): Long`
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_pictrix_mobile_PictrixBridge_initialize(
    mut env: JNIEnv,
    _class: JObject,
    library_path: JString,
) -> jlong {
    let path: String = env
        .get_string(&library_path)
        .map(|s| s.into())
        .unwrap_or_default();
    log::info!("[Android] initialize with library path: {}", path);
    // Return a handle to the app instance (0 = failure)
    0 as jlong
}
