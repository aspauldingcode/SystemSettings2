//! Lock Screen — loginwindow + screensaver stores.

use crate::user_store::{bool_key, output};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockScreenStatus {
    pub guest_enabled: bool,
    pub require_password: bool,
}

pub fn get() -> Result<LockScreenStatus> {
    let login = plist::Value::from_file("/Library/Preferences/com.apple.loginwindow.plist")
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    let ask = output("/usr/bin/sysadminctl", &["-screenLock", "status"]).unwrap_or_default();
    Ok(LockScreenStatus {
        guest_enabled: bool_key(&login, "GuestEnabled", false),
        require_password: !ask.to_ascii_lowercase().contains("off"),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "lock-screen writes need authorization / sysadminctl",
    ))
}
