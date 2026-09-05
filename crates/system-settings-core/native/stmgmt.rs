//! Entitled Screen Time helper. Same STManagementState path as Settings.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::CStr;

fn management_state() -> Id {
    load("/System/Library/PrivateFrameworks/ScreenTimeCore.framework/ScreenTimeCore");
    let cls = class("STManagementState");
    if cls.is_null() {
        errln("STManagementState missing");
        return NIL;
    }
    alloc_init(cls)
}

fn set_enabled(on: bool) -> i32 {
    let state = management_state();
    if state.is_null() {
        return 2;
    }
    let mut err = NIL;
    let ok = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, i8, *mut Id) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(state, sel("setScreenTimeEnabled:error:"), on as i8, &mut err)
    };
    if ok == 0 {
        errln(&format!("setScreenTimeEnabled failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn set_sync(on: bool) -> i32 {
    let state = management_state();
    if state.is_null() {
        return 2;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut err = NIL;
    let mut slot = IdSlot {
        value: &mut err,
        sem,
    };
    let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
    let block = stack_block(invoke_id as *const _, sig, IdSlot {
        value: slot.value,
        sem: slot.sem,
    });
    let _ = &mut slot;
    unsafe {
        msg_void2(
            state,
            "setScreenTimeSyncingEnabled:completionHandler:",
            on as i8,
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 12) {
        errln("setScreenTimeSyncingEnabled timed out");
        return 4;
    }
    if !err.is_null() {
        errln(&format!(
            "setScreenTimeSyncingEnabled failed: {}",
            err_desc(err)
        ));
        return 3;
    }
    0
}

fn set_passcode(code: &str) -> i32 {
    let state = management_state();
    if state.is_null() {
        return 2;
    }
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?@\0").unwrap();
    let block = stack_block(invoke_id as *const _, sig, IdSlot {
        value: &mut err,
        sem,
    });
    unsafe {
        msg_void2(
            state,
            "setRestrictionsPasscode:completionHandler:",
            nsstring(code),
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 12) {
        errln("setRestrictionsPasscode timed out");
        return 4;
    }
    if !err.is_null() {
        errln(&format!("setRestrictionsPasscode failed: {}", err_desc(err)));
        return 3;
    }
    0
}

fn clear_passcode() -> i32 {
    let state = management_state();
    if state.is_null() {
        return 2;
    }
    let mut err = NIL;
    let ok = unsafe {
        let f: unsafe extern "C" fn(Id, Sel, *mut Id) -> i8 =
            std::mem::transmute(objc_msgSend as *const ());
        f(state, sel("clearRestrictionsPasscodeWithError:"), &mut err)
    };
    if ok == 0 {
        errln(&format!(
            "clearRestrictionsPasscode failed: {}",
            err_desc(err)
        ));
        return 3;
    }
    0
}

fn usage() {
    errln("ss2-stmgmt enable|sync on|off");
    errln("ss2-stmgmt passcode-set <code>");
    errln("ss2-stmgmt passcode-clear");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(1);
    }
    let rc = match args[1].as_str() {
        "enable" if args.len() >= 3 => set_enabled(args[2] == "on"),
        "sync" if args.len() >= 3 => set_sync(args[2] == "on"),
        "passcode-set" if args.len() >= 3 => set_passcode(&args[2]),
        "passcode-clear" => clear_passcode(),
        _ => {
            usage();
            1
        }
    };
    std::process::exit(rc);
}
