//! Read the Sensitive Content Warning row model without writing.
//!
//! The Privacy & Security row is Screen Time's Communication Safety, and
//! Settings asks `NudityDetectionPreferencesHelper` in the private
//! `CommunicationSafetySettingsUI` framework for the row label, the on/off
//! label and per-bundle availability. Those class methods decide whether the
//! row is rendered at all, so the Screen Time read alone is not the whole row.
//! This helper only asks; writes stay in Screen Time.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::{
    class, class_responds, load, msg0, msg0_bool, msg1_bool, nsstring, nsstring_utf8,
    object_getClass,
};

/// Bundle identifiers Golden Gate's Sensitive Content Warning sheet lists.
const BUNDLES: &[&str] = &[
    "com.apple.MobileSMS",
    "com.apple.mail",
    "com.apple.Photos",
    "com.apple.FaceTime",
];

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn main() {
    unsafe {
        load(
            "/System/Library/PrivateFrameworks/CommunicationSafetySettingsUI.framework/CommunicationSafetySettingsUI",
        );
        let helper = class("NudityDetectionPreferencesHelper");
        if helper.is_null() {
            eprintln!("NudityDetectionPreferencesHelper unavailable");
            std::process::exit(2);
        }
        let meta = object_getClass(helper);
        let responds = |name: &str| class_responds(meta, name);

        if responds("nudityDetectionFeatureEnabled") {
            println!(
                "feature-enabled={}",
                on_off(msg0_bool(helper, "nudityDetectionFeatureEnabled"))
            );
        }
        if responds("nudityDetectionRowEnabled") {
            println!(
                "row-enabled={}",
                on_off(msg0_bool(helper, "nudityDetectionRowEnabled"))
            );
        }
        if responds("nudityDetectionRowLabel") {
            let label = msg0(helper, "nudityDetectionRowLabel");
            println!("row-label={}", nsstring_utf8(label));
        }
        if responds("nudityDetectionOnOffLabel") {
            let label = msg0(helper, "nudityDetectionOnOffLabel");
            let text = nsstring_utf8(label);
            println!("state={}", text.to_ascii_lowercase());
            println!("state-label={text}");
        }
        for bundle in BUNDLES {
            if !responds("nudityDetectionAvailableForBundleID:") {
                break;
            }
            let available = msg1_bool(
                helper,
                "nudityDetectionAvailableForBundleID:",
                nsstring(bundle),
            );
            println!("available:{bundle}={}", on_off(available));
        }
    }
}
