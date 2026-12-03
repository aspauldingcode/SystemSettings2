//! Privacy Indicators — the SkyLight flag that hides the camera/microphone
//! indicators on full-screen external displays.
//!
//! This row is not TCC. `SecurityPrivacyExtension` links three SkyLight
//! symbols and renders the switch from their values:
//!
//! - `SLSAllowPrivacyIndicatorSuppression` decides whether the row is shown.
//!   It is false on a Mac with no external display.
//! - `SLSGetSuppressPrivacyIndicatorOnExternalDisplays` returns the stored
//!   **suppression** flag, so the Settings switch is its inverse.
//! - `SLSSetSuppressPrivacyIndicatorOnExternalDisplays` writes and applies it.
//!
//! WindowServer persists the flag as the `NSGlobalDomain` key
//! `SuppressPrivacyIndicatorOnExternalDisplays` (true = suppression on = the
//! Settings switch off). The public token is `privacy-indicators` with
//! `on` meaning "show the indicators", so every call inverts.

use std::ffi::CStr;
use std::os::raw::c_void;
use std::ptr;
use std::sync::OnceLock;

use crate::{prefs, Error, Result};

const PATH: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
/// WindowServer's persisted form of the same flag.
pub const KEY: &str = "SuppressPrivacyIndicatorOnExternalDisplays";

type GetBool = unsafe extern "C" fn() -> u8;
type SetBool = unsafe extern "C" fn(u8);

struct Api {
    allow: Option<GetBool>,
    get: Option<GetBool>,
    set: Option<SetBool>,
}

// The function pointers are process-wide SkyLight entry points.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

fn api() -> &'static Api {
    static API: OnceLock<Api> = OnceLock::new();
    API.get_or_init(|| unsafe { load() })
}

unsafe fn load() -> Api {
    let handle = libc::dlopen(PATH.as_ptr(), libc::RTLD_LAZY);
    let sym = |name: &CStr| -> *mut c_void {
        if handle.is_null() {
            return ptr::null_mut();
        }
        libc::dlsym(handle, name.as_ptr())
    };
    let getter = |name: &CStr| {
        let p = sym(name);
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute::<*mut c_void, GetBool>(p))
        }
    };
    let setter = |name: &CStr| {
        let p = sym(name);
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute::<*mut c_void, SetBool>(p))
        }
    };
    Api {
        allow: getter(c"SLSAllowPrivacyIndicatorSuppression"),
        get: getter(c"SLSGetSuppressPrivacyIndicatorOnExternalDisplays"),
        set: setter(c"SLSSetSuppressPrivacyIndicatorOnExternalDisplays"),
    }
}

/// Whether this Mac exposes the row at all (external-display capability).
pub fn supported() -> bool {
    api().allow.map(|f| unsafe { f() != 0 }).unwrap_or(false)
}

/// Stored suppression flag (true = hide indicators).
fn suppressed() -> Option<bool> {
    if let Some(get) = api().get {
        return Some(unsafe { get() != 0 });
    }
    prefs::get_bool(KEY).ok().flatten()
}

/// Settings value: true = show camera/microphone indicators.
pub fn enabled() -> Option<bool> {
    suppressed().map(enabled_value)
}

/// Set "show privacy indicators" for full-screen external displays.
pub fn set_enabled(on: bool) -> Result<()> {
    let target = suppress_value(on);
    if let Some(set) = api().set {
        unsafe { set(u8::from(target)) };
        if let Some(get) = api().get {
            let now = unsafe { get() != 0 };
            if now != target {
                return Err(Error::Unsupported(
                    "SkyLight rejected the privacy indicator change",
                ));
            }
        }
        return Ok(());
    }
    prefs::set_bool(KEY, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_on_means_suppression_off() {
        assert!(!suppress_value(true));
        assert!(suppress_value(false));
        assert!(!enabled_value(true));
        assert!(enabled_value(false));
    }
}

/// UI "show indicators" → stored suppression flag.
fn suppress_value(on: bool) -> bool {
    !on
}

/// Stored suppression flag → UI "show indicators".
fn enabled_value(suppress: bool) -> bool {
    !suppress
}
