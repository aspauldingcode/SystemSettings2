//! Read the authoritative Location Services master switch.
//!
//! `/var/db/locationd/.../com.apple.locationd*.plist` is a cache: `locationd`
//! serves `CLLocationManager.locationServicesEnabled` over XPC, and an
//! unauthenticated file write can leave the daemon and the file disagreeing.
//! This helper asks the same public API Settings asks, so `ss2` never reports
//! a cached value as the live state.

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::{class, load, msg0_bool};

fn main() {
    unsafe {
        load("/System/Library/Frameworks/CoreLocation.framework/CoreLocation");
        let manager = class("CLLocationManager");
        if manager.is_null() {
            eprintln!("CLLocationManager unavailable");
            std::process::exit(2);
        }
        let enabled = msg0_bool(manager, "locationServicesEnabled");
        println!("{}", if enabled { "on" } else { "off" });
    }
}
