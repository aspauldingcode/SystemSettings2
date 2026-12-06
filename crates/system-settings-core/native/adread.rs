//! Read / ack the Apple Advertising model Settings reads.
//!
//! `com.apple.AdLib allowApplePersonalizedAdvertising` is the store, but the
//! pane asks `ADTrackingTransparency` in the private `LimitAdTracking`
//! framework whether the personalized-ads toggle should be shown at all.
//!
//! When `acknowledgedVersionForPersonalizedAds` <
//! `latestVersionForPersonalizedAdsConsent`, Settings presents onboarding and
//! hides the switch (`shouldShowPersonalizedAdsToggle=off`). Acknowledging the
//! latest consent version (Settings sheet dismiss) reveals the toggle.
//!
//! Usage:
//!   ss2-adread              # read model
//!   ss2-adread acknowledge  # setAcknowledgedVersionForPersonalizedAds:latest

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::{class, load, msg0, msg0_bool, msg0_i, msg_void1};

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn main() {
    let ack_latest = std::env::args().nth(1).as_deref() == Some("acknowledge");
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
        if ack_latest {
            let latest = msg0_i(object, "latestVersionForPersonalizedAdsConsent");
            msg_void1(
                object,
                "setAcknowledgedVersionForPersonalizedAds:",
                latest as i64,
            );
            // Re-init so subsequent reads match a fresh Settings open.
            let allocated = msg0(cls, "alloc");
            let object = msg0(allocated, "init");
            if object.is_null() {
                eprintln!("ADTrackingTransparency re-init failed");
                std::process::exit(2);
            }
            print_status(object);
            return;
        }
        print_status(object);
    }
}

unsafe fn print_status(object: objc_rt::Id) {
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
    println!(
        "consent-ack={}",
        msg0_i(object, "acknowledgedVersionForPersonalizedAds")
    );
    println!(
        "consent-latest={}",
        msg0_i(object, "latestVersionForPersonalizedAdsConsent")
    );
    println!(
        "onboarding={}",
        on_off(msg0_bool(object, "shouldPresentPersonalizedAdsOnboarding"))
    );
}
