//! Time Machine — destination inventory.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeMachineStatus {
    pub destinations: usize,
}

pub fn get() -> Result<TimeMachineStatus> {
    let text = output("/usr/bin/tmutil", &["destinationinfo"]).unwrap_or_default();
    let destinations = if text.contains("No destinations configured") {
        0
    } else {
        text.matches("Name").count()
    };
    Ok(TimeMachineStatus { destinations })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "wiping the only Time Machine catalog is withheld",
    ))
}
