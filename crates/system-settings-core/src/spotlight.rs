//! Spotlight — indexing state for the boot volume.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpotlightStatus {
    pub boot_volume_indexing: bool,
}

pub fn get() -> Result<SpotlightStatus> {
    let text = output("/usr/bin/mdutil", &["-s", "/"])
        .ok_or(Error::Unsupported("mdutil -s / failed"))?;
    Ok(SpotlightStatus {
        boot_volume_indexing: text.to_ascii_lowercase().contains("enabled"),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    if key != "boot-volume-indexing" {
        return Err(Error::Unsupported("spotlight field"));
    }
    let flag = if next == "on" { "on" } else { "off" };
    let status = std::process::Command::new("/usr/bin/mdutil")
        .args(["-i", flag, "/"])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("mdutil indexing change failed"));
    }
    Ok(())
}
