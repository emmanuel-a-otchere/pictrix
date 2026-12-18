//! Objective-C bridge — low-level ObjC runtime helpers for iOS.
//!
//! Provides utilities for:
//! - Converting between Rust and Objective-C types (NSString, NSData, etc.)
//! - Sending messages to the Swift `PictrixBridge` class
//! - C ABI exported functions that Swift calls into

#[cfg(target_os = "ios")]
use objc::runtime::{Class, Object, Sel};
#[cfg(target_os = "ios")]
use objc::{msg_send, sel, sel_impl};

/// Convert a Rust string to an NSString.
#[cfg(target_os = "ios")]
pub fn to_nsstring(s: &str) -> *mut Object {
    unsafe {
        let cls = Class::get("NSString").unwrap();
        let ns_str: *mut Object = msg_send![cls, alloc];
        let ns_str: *mut Object = msg_send![ns_str, initWithBytes:s.as_ptr()
                                                     length:s.len()
                                                   encoding:4u64]; // NSUTF8StringEncoding
        ns_str
    }
}

/// Convert an NSString to a Rust string.
#[cfg(target_os = "ios")]
pub unsafe fn from_nsstring(ns_str: *mut Object) -> String {
    if ns_str.is_null() {
        return String::new();
    }
    let bytes: *const u8 = msg_send![ns_str, UTF8String];
    if bytes.is_null() {
        return String::new();
    }
    let len: usize = msg_send![ns_str, lengthOfBytesUsingEncoding:4u64];
    let slice = std::slice::from_raw_parts(bytes, len);
    String::from_utf8_lossy(slice).into_owned()
}

/// Convert a Rust byte slice to NSData.
#[cfg(target_os = "ios")]
pub fn to_nsdata(data: &[u8]) -> *mut Object {
    unsafe {
        let cls = Class::get("NSData").unwrap();
        let ns_data: *mut Object = msg_send![cls, dataWithBytes:data.as_ptr() length:data.len()];
        ns_data
    }
}

/// Convert NSData to a Rust vector.
#[cfg(target_os = "ios")]
pub unsafe fn from_nsdata(ns_data: *mut Object) -> Vec<u8> {
    if ns_data.is_null() {
        return Vec::new();
    }
    let bytes: *const u8 = msg_send![ns_data, bytes];
    let len: usize = msg_send![ns_data, length];
    if bytes.is_null() || len == 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(bytes, len).to_vec()
}

/// C ABI entry point: get the library version.
///
/// Swift signature: `func getVersion() -> String`
#[no_mangle]
pub extern "C" fn pictrix_ios_get_version() -> *const std::ffi::c_char {
    b"0.1.0\0".as_ptr() as *const std::ffi::c_char
}

/// C ABI entry point: initialize the app with the bridge object.
///
/// Swift signature: `func initialize(bridge: PictrixBridge, libraryPath: String) -> Int64`
#[no_mangle]
pub unsafe extern "C" fn pictrix_ios_initialize(
    bridge: *mut std::ffi::c_void,
    library_path: *const std::ffi::c_char,
) -> i64 {
    log::info!("[iOS] initialize called");
    if bridge.is_null() || library_path.is_null() {
        return 0;
    }
    // In a real implementation: store the bridge pointer and create the app
    0
}

/// C ABI entry point: deliver a captured frame from AVFoundation.
///
/// Swift signature: `func deliverFrame(data: Data, width: Int, height: Int, metadata: String)`
#[no_mangle]
pub unsafe extern "C" fn pictrix_ios_deliver_frame(
    data: *const u8,
    data_len: usize,
    width: u32,
    height: u32,
    metadata_json: *const std::ffi::c_char,
) -> i32 {
    log::debug!(
        "[iOS] deliver_frame {}x{} ({} bytes)",
        width,
        height,
        data_len
    );
    if data.is_null() {
        return -1;
    }
    0
}
