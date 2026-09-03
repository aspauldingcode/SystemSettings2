//! Date & Time — timezone symlink and locale clock.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateTimeStatus {
    pub timezone: String,
    pub clock: String,
}

pub fn get() -> Result<DateTimeStatus> {
    let timezone = std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|path| {
            path.to_string_lossy()
                .rsplit("zoneinfo/")
                .next()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "unknown".into());
    let clock = output("/bin/date", &["+%Y-%m-%d %H:%M %Z"]).unwrap_or_default();
    Ok(DateTimeStatus {
        timezone,
        clock: clock.trim().to_owned(),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "systemsetup timezone writes need administrator authorization",
    ))
}
