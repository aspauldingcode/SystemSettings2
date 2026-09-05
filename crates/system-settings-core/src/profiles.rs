//! Device Management — configuration profile inventory.

use std::process::Command;

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfilesStatus {
    pub installed: bool,
}

pub fn get() -> Result<ProfilesStatus> {
    let text = output("/usr/bin/profiles", &["list"]).unwrap_or_default();
    Ok(ProfilesStatus {
        installed: !text
            .to_ascii_lowercase()
            .contains("there are no configuration profiles"),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "install" => install(next),
        _ => Err(Error::Unsupported("profile remove is MDM-mediated")),
    }
}

/// `profiles install -path=` — same CLI Settings' Device Management surfaces.
fn install(path: &str) -> Result<()> {
    if !std::path::Path::new(path).is_file() {
        return Err(Error::Unsupported("configuration profile not found"));
    }
    let status = Command::new("/usr/bin/profiles")
        .args(["install", "-path", path])
        .status()?;
    if status.success() {
        return Ok(());
    }
    let status = Command::new("/usr/bin/profiles")
        .args(["-I", "-F", path])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Unsupported("profiles install failed"))
    }
}
