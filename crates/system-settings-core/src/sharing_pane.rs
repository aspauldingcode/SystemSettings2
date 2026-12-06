//! Sharing pane — launchd-backed service toggles + hostname.
//!
//! Screen Sharing / Remote Login / File Sharing commit through
//! `/var/db/com.apple.xpc.launchd/disabled.plist` (`launchctl print-disabled`).
//! `true` / `disabled` ⇒ off; `false` / `enabled` ⇒ on. Services that are
//! absent from the disabled map (e.g. `com.apple.smbd` when File Sharing is
//! off) read as off.
//!
//! Live trap 2026-12-06 (GG 27.2): Settings Screen Sharing flip ↔
//! `com.apple.screensharing`; File Sharing flip ↔ `com.apple.smbd`. SET still
//! needs administrator authorization.

use crate::user_store::output;
use crate::{Error, Result};

const SSHD: &str = "com.openssh.sshd";
const SCREENSHARING: &str = "com.apple.screensharing";
const SMBD: &str = "com.apple.smbd";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharingPaneStatus {
    /// Remote Login (SSH) — public token `on`/`off`.
    pub remote_login: bool,
    /// Screen Sharing (VNC / screensharingd).
    pub screen_sharing: bool,
    /// File Sharing (SMB / smbd).
    pub file_sharing: bool,
    /// Content Caching (`AssetCacheManagerUtil`).
    pub content_caching: bool,
    /// `scutil --get ComputerName`.
    pub computer_name: String,
    /// `scutil --get LocalHostName` (UI shows `name.local`).
    pub local_hostname: String,
}

pub fn get() -> Result<SharingPaneStatus> {
    Ok(SharingPaneStatus {
        remote_login: launchd_enabled(SSHD),
        screen_sharing: launchd_enabled(SCREENSHARING),
        file_sharing: launchd_enabled(SMBD),
        content_caching: content_caching_activated(),
        computer_name: scutil_get("ComputerName"),
        local_hostname: scutil_get("LocalHostName"),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "sharing service flips need administrator authorization",
    ))
}

/// `launchctl print-disabled system` → enabled means on.
fn launchd_enabled(label: &str) -> bool {
    let text = output("/bin/launchctl", &["print-disabled", "system"]).unwrap_or_default();
    // Lines look like: `\t\t"com.apple.screensharing" => enabled`
    let needle_enabled = format!("\"{label}\" => enabled");
    let needle_disabled = format!("\"{label}\" => disabled");
    if text.contains(&needle_enabled) {
        return true;
    }
    if text.contains(&needle_disabled) {
        return false;
    }
    false
}

fn scutil_get(key: &str) -> String {
    output("/usr/sbin/scutil", &["--get", key])
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Live trap 2026-12-06: Settings Content Caching ↔ `AssetCacheManagerUtil` Activated.
fn content_caching_activated() -> bool {
    let text = output("/usr/bin/AssetCacheManagerUtil", &["status"]).unwrap_or_default();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Activated:") {
            return rest.trim().eq_ignore_ascii_case("true");
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchd_parse_needles() {
        let sample = r#"
		"com.apple.screensharing" => enabled
		"com.openssh.sshd" => disabled
"#;
        assert!(sample.contains(&format!("\"{SCREENSHARING}\" => enabled")));
        assert!(sample.contains(&format!("\"{SSHD}\" => disabled")));
        assert!(!sample.contains(&format!("\"{SMBD}\" => enabled")));
    }
}
