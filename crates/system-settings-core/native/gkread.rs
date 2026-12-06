//! Read the Gatekeeper "Allow applications from" state.
//!
//! `+[SecurityHelper currentlyAllowedAppSource]` in the Settings extension
//! asks `SecAssessmentControl` (Security.framework, private SPI) for three
//! booleans and derives the picker value:
//!
//! ```text
//! !ui-status            -> Anywhere
//! ui-status + devid     -> App Store & Known Developers
//! devid off + notarized -> App Store and notarized applications
//! otherwise             -> App Store
//! ```
//!
//! `spctl --status --verbose` only exposes the first two, so the helper reads
//! the same SPI the pane reads. It never writes: on Golden Gate every write
//! form (`ui-disable-devid`, `spctl --global-disable`,
//! `-[SPExecutionPolicy setGatekeeperPolicy:error:]`) is authorization-gated.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_void, CString};
use std::ptr;

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type Boolean = u8;
type SecAssessmentControlFn =
    unsafe extern "C" fn(CFStringRef, *mut CFTypeRef, *mut CFTypeRef) -> Boolean;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: CFTypeRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFBooleanGetValue(value: CFTypeRef) -> u8;
    fn CFRelease(value: CFTypeRef);
}

#[link(name = "System", kind = "dylib")]
extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NOW: c_int = 2;
const CF_ENCODING_UTF8: u32 = 0x0800_0100;

unsafe fn control(f: SecAssessmentControlFn, key: &str) -> Result<bool, String> {
    let c_key = CString::new(key).map_err(|_| "key contains NUL".to_string())?;
    let cf_key = CFStringCreateWithCString(ptr::null(), c_key.as_ptr(), CF_ENCODING_UTF8);
    if cf_key.is_null() {
        return Err(format!("CFString for {key}"));
    }
    let mut out: CFTypeRef = ptr::null();
    let mut err: CFTypeRef = ptr::null();
    let ok = f(cf_key, &mut out, &mut err);
    let value = if ok != 0 && !out.is_null() {
        let on = CFBooleanGetValue(out) != 0;
        CFRelease(out);
        Some(on)
    } else {
        None
    };
    if !err.is_null() {
        CFRelease(err);
    }
    CFRelease(cf_key);
    value.ok_or_else(|| format!("SecAssessmentControl({key}) failed"))
}

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn source(assessments: bool, developer_id: bool, notarized: bool) -> &'static str {
    if !assessments {
        "anywhere"
    } else if developer_id {
        "app-store-and-known-developers"
    } else if notarized {
        "app-store-and-notarized"
    } else {
        "app-store"
    }
}

fn main() {
    unsafe {
        let path = CString::new("/System/Library/Frameworks/Security.framework/Security").unwrap();
        let handle = dlopen(path.as_ptr(), RTLD_NOW);
        if handle.is_null() {
            eprintln!("Security.framework unavailable");
            std::process::exit(2);
        }
        let name = CString::new("SecAssessmentControl").unwrap();
        let symbol = dlsym(handle, name.as_ptr());
        if symbol.is_null() {
            eprintln!("SecAssessmentControl unavailable");
            std::process::exit(3);
        }
        let f: SecAssessmentControlFn = std::mem::transmute(symbol);

        let assessments = control(f, "ui-status");
        let developer_id = control(f, "ui-get-devid");
        let notarized = control(f, "ui-get-notarized");
        match (assessments, developer_id, notarized) {
            (Ok(assessments), Ok(developer_id), Ok(notarized)) => {
                println!("assessments={}", on_off(assessments));
                println!("developer-id={}", on_off(developer_id));
                println!("notarized={}", on_off(notarized));
                println!(
                    "source={}",
                    source(assessments, developer_id, notarized)
                );
            }
            (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                eprintln!("{error}");
                std::process::exit(4);
            }
        }
    }
}
