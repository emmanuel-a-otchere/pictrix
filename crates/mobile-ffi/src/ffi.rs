//! C ABI surface — functions exported for native platform code to call.
//!
//! These `extern "C"` functions form the boundary between the native app
//! (Kotlin/Swift) and the Rust core. The native side calls these functions
//! to initialize the app, deliver events, and request operations.
//!
//! All functions follow these conventions:
//! - Strings are passed as `(ptr, len)` pairs (UTF-8, not null-terminated)
//! - Returns are either primitive types or heap-allocated strings that the
//!   caller must free with `pictrix_free_string`
//! - Errors are reported via return codes or the `pictrix_last_error` function

use std::ffi::{c_char, c_int, c_void};

/// Opaque handle to the mobile application instance.
pub type PictrixApp = c_void;

/// Initialize the mobile application.
///
/// Called once at app startup by the native side. Returns an opaque handle
/// that must be passed to all subsequent calls.
///
/// # Safety
/// The returned handle must be freed with `pictrix_app_destroy`.
#[no_mangle]
pub extern "C" fn pictrix_app_create() -> *mut PictrixApp {
    log::info!("pictrix_app_create called");
    // In a real implementation, this would create a MobileApp instance
    // and return a boxed raw pointer to it.
    std::ptr::null_mut()
}

/// Destroy the mobile application instance.
///
/// # Safety
/// `app` must be a valid handle returned by `pictrix_app_create`.
#[no_mangle]
pub unsafe extern "C" fn pictrix_app_destroy(app: *mut PictrixApp) {
    log::info!("pictrix_app_destroy called");
    if !app.is_null() {
        // In a real implementation: drop(Box::from_raw(app as *mut MobileApp));
    }
}

/// Deliver a touch/event to the app for processing.
///
/// # Safety
/// `app` must be valid. `event_json` must be a valid UTF-8 string of `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn pictrix_app_handle_event(
    app: *mut PictrixApp,
    event_json: *const c_char,
    _len: usize,
) -> c_int {
    log::debug!("pictrix_app_handle_event called");
    if app.is_null() || event_json.is_null() {
        return -1;
    }
    // Parse event_json and dispatch to the app
    0
}

/// Request a render frame from the app.
///
/// Returns a pointer to a serialized render command buffer, or null on error.
/// The caller must free the buffer with `pictrix_free_buffer`.
///
/// # Safety
/// `app` must be valid.
#[no_mangle]
pub unsafe extern "C" fn pictrix_app_render(
    app: *mut PictrixApp,
    width: u32,
    height: u32,
    out_len: *mut usize,
) -> *mut u8 {
    log::debug!("pictrix_app_render {}x{}", width, height);
    if app.is_null() || out_len.is_null() {
        return std::ptr::null_mut();
    }
    // In a real implementation: render the egui UI and return the command buffer
    std::ptr::null_mut()
}

/// Import a document into the library.
///
/// # Safety
/// `app`, `path`, and `name` must be valid. Strings are UTF-8, not null-terminated.
#[no_mangle]
pub unsafe extern "C" fn pictrix_import_document(
    app: *mut PictrixApp,
    path: *const c_char,
    _path_len: usize,
    name: *const c_char,
    _name_len: usize,
) -> *mut c_char {
    log::info!("pictrix_import_document called");
    if app.is_null() || path.is_null() || name.is_null() {
        return std::ptr::null_mut();
    }
    // In a real implementation: call platform.import_document() and return JSON result
    std::ptr::null_mut()
}

/// Start a bracket capture session.
///
/// # Safety
/// `app` and `config_json` must be valid.
#[no_mangle]
pub unsafe extern "C" fn pictrix_start_bracket(
    app: *mut PictrixApp,
    config_json: *const c_char,
    _len: usize,
) -> c_int {
    log::info!("pictrix_start_bracket called");
    if app.is_null() || config_json.is_null() {
        return -1;
    }
    0
}

/// Deliver a captured frame from the camera to the app.
///
/// # Safety
/// `app` and `data` must be valid. `data` is owned by the caller.
#[no_mangle]
pub unsafe extern "C" fn pictrix_deliver_frame(
    app: *mut PictrixApp,
    data: *const u8,
    _data_len: usize,
    width: u32,
    height: u32,
    _format: *const c_char,
    _format_len: usize,
    _metadata_json: *const c_char,
    _metadata_len: usize,
) -> c_int {
    log::debug!("pictrix_deliver_frame {}x{}", width, height);
    if app.is_null() || data.is_null() {
        return -1;
    }
    0
}

/// Get the last error message.
///
/// Returns a heap-allocated string that the caller must free with
/// `pictrix_free_string`, or null if no error.
#[no_mangle]
pub extern "C" fn pictrix_last_error() -> *mut c_char {
    std::ptr::null_mut()
}

/// Free a string allocated by the Rust side.
///
/// # Safety
/// `ptr` must be a pointer returned by a Pictrix function.
#[no_mangle]
pub unsafe extern "C" fn pictrix_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        // In a real implementation: drop(CString::from_raw(ptr));
    }
}

/// Free a buffer allocated by the Rust side.
///
/// # Safety
/// `ptr` must be a pointer returned by a Pictrix function.
#[no_mangle]
pub unsafe extern "C" fn pictrix_free_buffer(ptr: *mut u8, _len: usize) {
    if !ptr.is_null() {
        // In a real implementation: reconstruct and drop the Vec
    }
}
