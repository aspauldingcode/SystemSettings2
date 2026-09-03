//! Accessibility — universalaccess preference slice.

use crate::user_store::{bool_key, home_plist};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessibilityStatus {
    pub voiceover: bool,
    pub grayscale: bool,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
    pub increase_contrast: bool,
}

pub fn get() -> Result<AccessibilityStatus> {
    let ua = home_plist("com.apple.universalaccess").unwrap_or_default();
    Ok(AccessibilityStatus {
        voiceover: bool_key(&ua, "voiceOverOnOffKey", false),
        grayscale: bool_key(&ua, "grayscale", false),
        reduce_transparency: bool_key(&ua, "reduceTransparency", false),
        reduce_motion: bool_key(&ua, "reduceMotion", false),
        increase_contrast: bool_key(&ua, "increaseContrast", false),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let pref = match key {
        "voiceover" => "voiceOverOnOffKey",
        "grayscale" => "grayscale",
        "reduce-transparency" => "reduceTransparency",
        "reduce-motion" => "reduceMotion",
        "increase-contrast" => "increaseContrast",
        _ => return Err(Error::Unsupported("accessibility field")),
    };
    let status = std::process::Command::new("/usr/bin/defaults")
        .args([
            "write",
            "com.apple.universalaccess",
            pref,
            "-bool",
            if next == "on" { "true" } else { "false" },
        ])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("universalaccess write failed"));
    }
    Ok(())
}
