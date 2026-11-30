//! Mouse — global tracking/scroll direction.

use crate::prefs;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseStatus {
    pub natural_scroll: Option<bool>,
}

pub fn get() -> Result<MouseStatus> {
    Ok(MouseStatus {
        natural_scroll: prefs::get_bool("com.apple.swipescrolldirection")?,
    })
}

/// Settings hides the Mouse sidebar row when no pointer besides the trackpad.
pub fn attached() -> bool {
    let Ok(out) = std::process::Command::new("/usr/bin/hidutil")
        .args(["list", "--matching", r#"{"PrimaryUsagePage":1,"PrimaryUsage":2}"#])
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.contains("VendorID") || text.contains("ProductID")
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "natural-scroll" => prefs::set_bool("com.apple.swipescrolldirection", next == "on"),
        _ => Err(Error::Unsupported("mouse field")),
    }
}
