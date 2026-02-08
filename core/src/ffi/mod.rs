//! FFI (Foreign Function Interface) module
//!
//! Provides C-compatible functions for calling from C# via P/Invoke.

use crate::adb::AdbManager;
use crate::clipboard::ClipboardManager;
use crate::error::Error;
use std::ffi::{c_char, c_int, CStr, CString};
use std::ptr;
use std::sync::Mutex;
use tracing::{error, info};

// Global state (protected by mutex for thread safety)
static ADB_MANAGER: Mutex<Option<AdbManager>> = Mutex::new(None);
static CLIPBOARD_MANAGER: Mutex<Option<ClipboardManager>> = Mutex::new(None);
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Set the last error message
fn set_error(msg: String) {
    error!("FFI Error: {}", msg);
    *LAST_ERROR.lock().unwrap() = Some(msg);
}

// ============================================================================
// Initialization and Shutdown
// ============================================================================

/// Initialize the Shotgun core library
/// Returns 0 on success, -1 on error
#[no_mangle]
pub extern "C" fn shotgun_init() -> c_int {
    // Initialize logging
    let _ = tracing_subscriber::fmt::try_init();

    info!("Initializing Shotgun core");

    // Initialize ADB manager
    let adb = AdbManager::new();
    if !adb.is_available() {
        set_error("ADB not found. Please ensure Android SDK is installed.".to_string());
        return -1;
    }

    *ADB_MANAGER.lock().unwrap() = Some(adb);
    *CLIPBOARD_MANAGER.lock().unwrap() = Some(ClipboardManager::new());

    info!("Shotgun core initialized successfully");
    0
}

/// Shutdown the Shotgun core library
#[no_mangle]
pub extern "C" fn shotgun_shutdown() {
    info!("Shutting down Shotgun core");

    // Clean up clipboard manager
    if let Some(mgr) = CLIPBOARD_MANAGER.lock().unwrap().take() {
        mgr.stop_monitoring();
    }

    // Clean up ADB manager
    *ADB_MANAGER.lock().unwrap() = None;

    info!("Shotgun core shutdown complete");
}

// ============================================================================
// Error Handling
// ============================================================================

/// Get the last error message
/// Returns null if no error, caller must free the string with shotgun_free_string
#[no_mangle]
pub extern "C" fn shotgun_get_last_error() -> *mut c_char {
    let error = LAST_ERROR.lock().unwrap();
    match &*error {
        Some(msg) => CString::new(msg.as_str())
            .map(|s| s.into_raw())
            .unwrap_or(ptr::null_mut()),
        None => ptr::null_mut(),
    }
}

/// Free a string returned by the library
#[no_mangle]
pub extern "C" fn shotgun_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

// ============================================================================
// ADB Functions
// ============================================================================

/// Check if ADB is available
/// Returns 1 if available, 0 if not
#[no_mangle]
pub extern "C" fn shotgun_adb_is_available() -> c_int {
    let mgr = ADB_MANAGER.lock().unwrap();
    match &*mgr {
        Some(adb) => {
            if adb.is_available() {
                1
            } else {
                0
            }
        }
        None => 0,
    }
}

/// Get ADB version string
/// Returns null on error, caller must free with shotgun_free_string
#[no_mangle]
pub extern "C" fn shotgun_adb_version() -> *mut c_char {
    let mgr = ADB_MANAGER.lock().unwrap();
    match &*mgr {
        Some(adb) => match adb.version() {
            Ok(version) => CString::new(version)
                .map(|s| s.into_raw())
                .unwrap_or(ptr::null_mut()),
            Err(e) => {
                set_error(e.to_string());
                ptr::null_mut()
            }
        },
        None => {
            set_error("Not initialized".to_string());
            ptr::null_mut()
        }
    }
}

/// Device info structure for FFI
#[repr(C)]
pub struct FfiDeviceInfo {
    pub serial: *mut c_char,
    pub model: *mut c_char,
    pub state: c_int, // 0=Unknown, 1=Online, 2=Offline, 3=Unauthorized
}

/// Device list structure for FFI
#[repr(C)]
pub struct FfiDeviceList {
    pub devices: *mut FfiDeviceInfo,
    pub count: c_int,
}

/// Refresh and get list of connected devices
/// Caller must free with shotgun_free_device_list
#[no_mangle]
pub extern "C" fn shotgun_adb_list_devices() -> FfiDeviceList {
    let mgr = ADB_MANAGER.lock().unwrap();

    let empty = FfiDeviceList {
        devices: ptr::null_mut(),
        count: 0,
    };

    match &*mgr {
        Some(adb) => {
            // Create a new runtime for this blocking call
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(_) => return empty,
            };

            match rt.block_on(adb.refresh_devices()) {
                Ok(devices) => {
                    if devices.is_empty() {
                        return empty;
                    }

                    let mut ffi_devices: Vec<FfiDeviceInfo> =
                        Vec::with_capacity(devices.len());

                    for device in &devices {
                        let serial = CString::new(device.serial.as_str())
                            .map(|s| s.into_raw())
                            .unwrap_or(ptr::null_mut());

                        let model = device
                            .model
                            .as_ref()
                            .and_then(|m| CString::new(m.as_str()).ok())
                            .map(|s| s.into_raw())
                            .unwrap_or(ptr::null_mut());

                        let state = match device.state {
                            crate::adb::DeviceState::Online => 1,
                            crate::adb::DeviceState::Offline => 2,
                            crate::adb::DeviceState::Unauthorized => 3,
                            crate::adb::DeviceState::Unknown => 0,
                        };

                        ffi_devices.push(FfiDeviceInfo {
                            serial,
                            model,
                            state,
                        });
                    }

                    let count = ffi_devices.len() as c_int;
                    let ptr = ffi_devices.as_mut_ptr();
                    std::mem::forget(ffi_devices);

                    FfiDeviceList {
                        devices: ptr,
                        count,
                    }
                }
                Err(e) => {
                    set_error(e.to_string());
                    empty
                }
            }
        }
        None => {
            set_error("Not initialized".to_string());
            empty
        }
    }
}

/// Free device list
#[no_mangle]
pub extern "C" fn shotgun_free_device_list(list: FfiDeviceList) {
    if !list.devices.is_null() && list.count > 0 {
        unsafe {
            let devices = Vec::from_raw_parts(
                list.devices,
                list.count as usize,
                list.count as usize,
            );

            for device in devices {
                if !device.serial.is_null() {
                    drop(CString::from_raw(device.serial));
                }
                if !device.model.is_null() {
                    drop(CString::from_raw(device.model));
                }
            }
        }
    }
}

// ============================================================================
// Clipboard Functions
// ============================================================================

/// Get text from Windows clipboard
/// Returns null on error, caller must free with shotgun_free_string
#[no_mangle]
pub extern "C" fn shotgun_clipboard_get_text() -> *mut c_char {
    match ClipboardManager::get_text() {
        Ok(text) => CString::new(text)
            .map(|s| s.into_raw())
            .unwrap_or(ptr::null_mut()),
        Err(e) => {
            set_error(e.to_string());
            ptr::null_mut()
        }
    }
}

/// Set text to Windows clipboard
/// Returns 0 on success, -1 on error
#[no_mangle]
pub extern "C" fn shotgun_clipboard_set_text(text: *const c_char) -> c_int {
    if text.is_null() {
        set_error("Null text pointer".to_string());
        return -1;
    }

    let c_str = unsafe { CStr::from_ptr(text) };
    let text_str = match c_str.to_str() {
        Ok(s) => s,
        Err(e) => {
            set_error(format!("Invalid UTF-8: {}", e));
            return -1;
        }
    };

    match ClipboardManager::set_text(text_str) {
        Ok(()) => 0,
        Err(e) => {
            set_error(e.to_string());
            -1
        }
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Get library version
#[no_mangle]
pub extern "C" fn shotgun_version() -> *const c_char {
    static VERSION: &[u8] = b"0.1.0\0";
    VERSION.as_ptr() as *const c_char
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        let version = shotgun_version();
        assert!(!version.is_null());

        let version_str = unsafe { CStr::from_ptr(version) };
        assert_eq!(version_str.to_str().unwrap(), "0.1.0");
    }
}
