//! Device Management — configuration profile inventory.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfilesStatus {
    pub installed: bool,
}

pub fn get() -> Result<ProfilesStatus> {
    let text = output("/usr/bin/profiles", &["list"]).unwrap_or_default();
    Ok(ProfilesStatus {
        installed: !text.to_ascii_lowercase().contains("there are no configuration profiles"),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("profile install/remove is MDM-mediated"))
}
