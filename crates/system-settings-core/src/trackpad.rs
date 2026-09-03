//! Trackpad — AppleMultitouchTrackpad preference slice.

use crate::user_store::{bool_key, home_plist, i64_key};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackpadStatus {
    pub tap_to_click: bool,
    pub pinch: bool,
    pub rotate: bool,
    pub momentum_scroll: bool,
}

pub fn get() -> Result<TrackpadStatus> {
    let pad = home_plist("com.apple.AppleMultitouchTrackpad").unwrap_or_default();
    Ok(TrackpadStatus {
        tap_to_click: i64_key(&pad, "Clicking", 0) != 0,
        pinch: i64_key(&pad, "TrackpadPinch", 0) != 0,
        rotate: i64_key(&pad, "TrackpadRotate", 0) != 0,
        momentum_scroll: bool_key(&pad, "TrackpadMomentumScroll", true),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let pref = match key {
        "tap-to-click" => "Clicking",
        "pinch" => "TrackpadPinch",
        "rotate" => "TrackpadRotate",
        _ => return Err(Error::Unsupported("trackpad field")),
    };
    let status = std::process::Command::new("/usr/bin/defaults")
        .args([
            "write",
            "com.apple.AppleMultitouchTrackpad",
            pref,
            "-int",
            if next == "on" { "1" } else { "0" },
        ])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("trackpad write failed"));
    }
    Ok(())
}
