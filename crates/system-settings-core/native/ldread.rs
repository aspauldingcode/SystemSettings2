//! Read Lockdown Mode state without changing it.
//!
//! `com.apple.LockdownMode Enabled` is the store, but Settings asks
//! `LockdownModeManager.shared` in the private `LockdownMode` framework for the
//! live state, the account state, the threat-notification date and the exempt
//! contact list. The manager reports `lockdownModeDisabled` for exemptions when
//! the mode is off. This helper only reads.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::{class, load, msg0, msg0_bool, nsstring_utf8};

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn main() {
    unsafe {
        load("/System/Library/PrivateFrameworks/LockdownMode.framework/LockdownMode");
        let manager_class = class("LockdownModeManager");
        if manager_class.is_null() {
            eprintln!("LockdownModeManager unavailable");
            std::process::exit(2);
        }
        let manager = msg0(manager_class, "shared");
        if manager.is_null() {
            eprintln!("LockdownModeManager.shared unavailable");
            std::process::exit(2);
        }
        println!("enabled={}", on_off(msg0_bool(manager, "enabled")));
        println!(
            "enabled-in-account={}",
            on_off(msg0_bool(manager, "enabledInAccount"))
        );

        let date = msg0(manager, "threatNotificationDate");
        if date.is_null() {
            println!("threat-notification-date=none");
        } else {
            let interval: f64 = {
                let f: unsafe extern "C" fn(*mut std::ffi::c_void, *const std::ffi::c_void) -> f64 =
                    std::mem::transmute(objc_rt::objc_msgSend as *const ());
                f(
                    date,
                    objc_rt::sel_registerName(b"timeIntervalSince1970\0".as_ptr() as *const _),
                )
            };
            println!("threat-notification-date={}", interval as i64);
        }

        let mut error: *mut std::ffi::c_void = std::ptr::null_mut();
        let exemptions: *mut std::ffi::c_void = {
            let f: unsafe extern "C" fn(
                *mut std::ffi::c_void,
                *const std::ffi::c_void,
                *mut *mut std::ffi::c_void,
            ) -> *mut std::ffi::c_void =
                std::mem::transmute(objc_rt::objc_msgSend as *const ());
            f(
                manager,
                objc_rt::sel_registerName(
                    b"getExemptContactIdentifiersAndHandlesWithError:\0".as_ptr() as *const _,
                ),
                &mut error,
            )
        };
        if !exemptions.is_null() {
            let count: usize = {
                let f: unsafe extern "C" fn(*mut std::ffi::c_void, *const std::ffi::c_void) -> usize =
                    std::mem::transmute(objc_rt::objc_msgSend as *const ());
                f(
                    exemptions,
                    objc_rt::sel_registerName(b"count\0".as_ptr() as *const _),
                )
            };
            println!("exemptions={count}");
        } else {
            println!("exemptions=unavailable");
            if !error.is_null() {
                let text = nsstring_utf8(error);
                println!("exemptions-error={text}");
            }
        }
    }
}
