//! Read the authoritative diagnostics-submission state.
//!
//! `DiagnosticMessagesHistory.plist` is the store, but Settings and the daemon
//! go through `CRIsAutoSubmitEnabled`, `CRIsThirdPartyApplicationDataSubmissionEnabled`
//! and `CRAutoSubmitPreferenceIsLocked` in `CrashReporterSupport.framework`.
//! `CRSetIsAutoSubmitEnabled` is not exported on this OS, so writes stay on the
//! plist; this helper proves the plist write is what the read API sees.

use std::ffi::{c_char, c_void, CString};

const RTLD_NOW: i32 = 2;

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

fn flag(handle: *mut c_void, symbol: &str) -> Option<bool> {
    let name = CString::new(symbol).ok()?;
    let pointer = unsafe { dlsym(handle, name.as_ptr()) };
    if pointer.is_null() {
        return None;
    }
    let function: unsafe extern "C" fn() -> u8 = unsafe { std::mem::transmute(pointer) };
    Some(unsafe { function() != 0 })
}

fn on_off(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "on",
        Some(false) => "off",
        None => "unavailable",
    }
}

fn main() {
    let path =
        CString::new("/System/Library/PrivateFrameworks/CrashReporterSupport.framework/CrashReporterSupport")
            .expect("path");
    let handle = unsafe { objc_rt::dlopen(path.as_ptr(), RTLD_NOW) };
    if handle.is_null() {
        eprintln!("CrashReporterSupport unavailable");
        std::process::exit(2);
    }
    println!(
        "auto-submit={}",
        on_off(flag(handle, "CRIsAutoSubmitEnabled"))
    );
    println!(
        "third-party={}",
        on_off(flag(
            handle,
            "CRIsThirdPartyApplicationDataSubmissionEnabled"
        ))
    );
    println!(
        "locked={}",
        on_off(flag(handle, "CRAutoSubmitPreferenceIsLocked"))
    );
}

#[path = "objc_rt.rs"]
mod objc_rt;
