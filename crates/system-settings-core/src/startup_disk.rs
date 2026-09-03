//! Startup Disk — current bless target.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupDiskStatus {
    pub current: String,
}

pub fn get() -> Result<StartupDiskStatus> {
    let text = output("/usr/sbin/bless", &["--info", "--getBoot"]).unwrap_or_default();
    Ok(StartupDiskStatus {
        current: text.trim().to_owned(),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("bless --setBoot is withheld"))
}
