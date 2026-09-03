//! AirDrop & Handoff — sharingd / Continuity preference slice.

use crate::user_store::{home_plist, string_key};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirDropStatus {
    pub discoverable_mode: String,
}

pub fn get() -> Result<AirDropStatus> {
    let sharingd = home_plist("com.apple.sharingd").unwrap_or_default();
    Ok(AirDropStatus {
        discoverable_mode: string_key(&sharingd, "DiscoverableMode", "Off"),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("AirDrop mode writes go through sharingd"))
}
