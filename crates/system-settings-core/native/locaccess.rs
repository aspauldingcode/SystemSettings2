//! Location Access Report — `CLLocationAccessRecorder` sidecar.
//!
//! Settings writes through
//! `setLocationAccessRecordAsActiveForDays:completionHandler:`
//! (entitlement `com.apple.private.locationaccessstore.administer`).
//! Age=`0` is off; Settings change-duration copy talks about a 7-day window.
//!
//! CLI:
//!   ss2-locaccess status
//!   ss2-locaccess set <days>
//!   ss2-locaccess off

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::CStr;

fn recorder() -> Id {
    load("/System/Library/Frameworks/CoreLocation.framework/CoreLocation");
    load("/System/Library/PrivateFrameworks/LocationAccessStore.framework/LocationAccessStore");
    let cls = class("CLLocationAccessRecorder");
    if cls.is_null() {
        errln("CLLocationAccessRecorder unavailable");
        return NIL;
    }
    let obj = alloc_init(cls);
    if obj.is_null() {
        errln("CLLocationAccessRecorder init failed");
        return NIL;
    }
    if responds(obj, "connect") {
        unsafe { msg_void0(obj, "connect") };
    }
    obj
}

fn cmd_status(rec: Id) -> i32 {
    let interval = if responds(rec, "getLocationAccessRecordingIntervalState") {
        unsafe { msg0_i(rec, "getLocationAccessRecordingIntervalState") }
    } else {
        -1
    };
    println!("recording-interval-state={interval}");
    0
}

fn cmd_set(rec: Id, days: i64) -> i32 {
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
    let block = stack_block(
        invoke_id as *const _,
        sig,
        IdSlot {
            value: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void2(
            rec,
            "setLocationAccessRecordAsActiveForDays:completionHandler:",
            days as isize,
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 15) {
        errln("setLocationAccessRecordAsActiveForDays timed out");
        return 4;
    }
    if !err.is_null() {
        errln(&format!(
            "setLocationAccessRecordAsActiveForDays failed: {}",
            err_desc(err)
        ));
        return 3;
    }
    println!("location-access-report={days}");
    0
}

fn usage() {
    errln("usage: ss2-locaccess status | set <days> | off");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(2);
    }
    let rec = recorder();
    if rec.is_null() {
        std::process::exit(2);
    }
    let code = match args[1].as_str() {
        "status" => cmd_status(rec),
        "off" => cmd_set(rec, 0),
        "set" => {
            if args.len() < 3 {
                usage();
                2
            } else {
                match args[2].parse::<i64>() {
                    Ok(days) if days >= 0 => cmd_set(rec, days),
                    _ => {
                        usage();
                        2
                    }
                }
            }
        }
        _ => {
            usage();
            2
        }
    };
    std::process::exit(code);
}
