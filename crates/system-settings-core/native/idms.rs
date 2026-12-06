//! AuthKit IDMS config helper — Share iCloud Analytics SET without Accounts.
//!
//! Settings `PrivacyAnalyticsService.updateICloudAnalytics` calls
//! `AKAppleIDAuthenticationController.setConfigurationInfo:forIdentifier:forAltDSID:`.
//! Pass altDSID from the crate (Accounts4.sqlite); do not touch ACAccountStore
//! (that entitlement mix SIGKILL'd `ss2-aamgmt icloud-analytics` on 27.2.1).

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::env;
use std::ffi::CStr;

const ICLOUD_ANALYTICS_KEY: &str = "com.apple.idms.config.privacy.icloud.data";

fn ak_controller() -> Id {
    load("/System/Library/PrivateFrameworks/AuthKit.framework/AuthKit");
    let cls = class("AKAppleIDAuthenticationController");
    if cls.is_null() {
        errln("AKAppleIDAuthenticationController missing");
        return NIL;
    }
    alloc_init(cls)
}

fn set_icloud(alt: &str, on: bool) -> i32 {
    if alt.is_empty() {
        errln("altDSID required");
        return 2;
    }
    let ctl = ak_controller();
    if ctl.is_null() {
        return 3;
    }
    let val = if on { "1" } else { "0" };
    let sem = unsafe { dispatch_semaphore_create(0) };
    let mut ok = 1i8;
    let mut err = NIL;
    let sig = CStr::from_bytes_with_nul(b"v@?B@\0").unwrap();
    let block = stack_block(
        invoke_bool_err as *const _,
        sig,
        BoolErr {
            ok: &mut ok,
            err: &mut err,
            sem,
        },
    );
    unsafe {
        msg_void4(
            ctl,
            "setConfigurationInfo:forIdentifier:forAltDSID:completion:",
            nsstring(val),
            nsstring(ICLOUD_ANALYTICS_KEY),
            nsstring(alt),
            block_id(&block),
        );
    }
    if !wait_timeout_ns(sem, 25) {
        errln("setConfigurationInfo timed out");
        return 4;
    }
    if ok == 0 {
        errln(&format!("setConfigurationInfo failed: {}", err_desc(err)));
        return 3;
    }
    println!(
        "analytics-share-icloud={}",
        if on { "on" } else { "off" }
    );
    0
}

fn usage() {
    errln("usage: ss2-idms icloud-analytics <altDSID> on|off");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 || args[1] != "icloud-analytics" {
        usage();
        std::process::exit(1);
    }
    let on = args[3] == "on" || args[3] == "1";
    if !on && args[3] != "off" && args[3] != "0" {
        errln("value must be on or off");
        std::process::exit(1);
    }
    std::process::exit(set_icloud(&args[2], on));
}
