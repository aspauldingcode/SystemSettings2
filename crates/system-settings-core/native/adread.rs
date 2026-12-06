//! Read the Apple Advertising model Settings reads.
//!
//! `com.apple.AdLib allowApplePersonalizedAdvertising` is the store, but the
//! pane asks `ADTrackingTransparency` in the private `LimitAdTracking`
//! framework whether the personalized-ads toggle should be shown at all.
//! That class is not public, so this read-only helper asks the same object.
//! It never writes.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::{class, load, msg0, msg0_bool, msg0_i};

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn main() {
    unsafe {
        load("/System/Library/PrivateFrameworks/LimitAdTracking.framework/LimitAdTracking");
        let cls = class("ADTrackingTransparency");
        if cls.is_null() {
            eprintln!("ADTrackingTransparency unavailable");
            std::process::exit(2);
        }
        let allocated = msg0(cls, "alloc");
        let object = msg0(allocated, "init");
        if object.is_null() {
            eprintln!("ADTrackingTransparency init failed");
            std::process::exit(2);
        }
        println!(
            "personalized={}",
            on_off(msg0_bool(object, "personalizedAds"))
        );
        println!(
            "visible={}",
            on_off(msg0_bool(object, "shouldShowPersonalizedAdsToggle"))
        );
        println!(
            "available={}",
            on_off(msg0_bool(object, "personalizedAdsAvailable"))
        );
        println!(
            "switch-enabled={}",
            on_off(msg0_bool(object, "personalizedAdsSwitchEnabled"))
        );
        println!(
            "disabled-reason={}",
            msg0_i(object, "personalizedAdsSwitchDisabledReason")
        );
    }
}
