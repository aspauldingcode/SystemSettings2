//! Sharing pane — Remote Login / screen-sharing launchd state.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharingPaneStatus {
    pub ssh_loaded: bool,
}

pub fn get() -> Result<SharingPaneStatus> {
    let text = output("/bin/launchctl", &["print", "system/com.openssh.sshd"]).unwrap_or_default();
    Ok(SharingPaneStatus {
        ssh_loaded: text.contains("state = running") || text.contains("pid ="),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "sharing service flips need administrator authorization",
    ))
}
