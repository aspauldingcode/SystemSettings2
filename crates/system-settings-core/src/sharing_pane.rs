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
const AESERVER: &str = "com.apple.AEServer";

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
    /// Media Sharing master (Home Sharing / guest / photos any on).
    pub media_sharing: bool,
    /// Remote Application Scripting (AEServer / eppc).
    pub remote_application_scripting: bool,
    /// Bluetooth Sharing (`IOBluetoothPreferenceGetServicesEnabled`).
    pub bluetooth_sharing: bool,
    /// Printer Sharing (`cupsctl _share_printers`).
    pub printer_sharing: bool,
    /// Remote Management / ARD (`RemoteManagement.launchd`).
    pub remote_management: bool,
    /// Internet Sharing (`com.apple.nat` NAT.Enabled).
    pub internet_sharing: bool,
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
        media_sharing: media_sharing_on(),
        remote_application_scripting: launchd_enabled(AESERVER),
        bluetooth_sharing: bluetooth_sharing_on(),
        printer_sharing: printer_sharing_on(),
        remote_management: remote_management_on(),
        internet_sharing: internet_sharing_on(),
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

/// Live trap 2026-12-06: Media Sharing: On when any of Home Sharing /
/// Share media with guests / Share photos is enabled in
/// `~/Library/Preferences/com.apple.amp.mediasharingd.plist`.
fn media_sharing_on() -> bool {
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let path = std::path::PathBuf::from(home)
        .join("Library/Preferences/com.apple.amp.mediasharingd.plist");
    let Ok(dict) = plist::Value::from_file(&path) else {
        return false;
    };
    let Some(dict) = dict.as_dictionary() else {
        return false;
    };
    plist_truthy(dict.get("home-sharing-enabled"))
        || plist_truthy(dict.get("public-sharing-enabled"))
        || plist_truthy(dict.get("photo-sharing-enabled"))
}

fn plist_truthy(v: Option<&plist::Value>) -> bool {
    match v {
        Some(plist::Value::Boolean(b)) => *b,
        Some(plist::Value::Integer(i)) => i.as_signed().unwrap_or(0) != 0
            || i.as_unsigned().unwrap_or(0) != 0,
        _ => false,
    }
}

/// Live trap 2026-12-06: Printer Sharing: On/Off ↔ `cupsctl` `_share_printers=1|0`.
fn printer_sharing_on() -> bool {
    let text = output("/usr/sbin/cupsctl", &[]).unwrap_or_default();
    text.lines()
        .any(|line| line.trim() == "_share_printers=1")
}

/// Live trap 2026-12-06: Remote Management On ↔ world-readable file
/// `/Library/Application Support/Apple/Remote Desktop/RemoteManagement.launchd`
/// containing `enabled`. Absent (or not enabled) ⇒ off. When On, Settings
/// disables the Screen Sharing row (“controlled by Remote Management”).
fn remote_management_on() -> bool {
    const PATH: &str =
        "/Library/Application Support/Apple/Remote Desktop/RemoteManagement.launchd";
    let Ok(text) = std::fs::read_to_string(PATH) else {
        return false;
    };
    text.trim() == "enabled" || text.contains("enabled")
}

/// Live trap 2026-12-06: Internet Sharing On ↔
/// `/Library/Preferences/SystemConfiguration/com.apple.nat.plist` →
/// `NAT.Enabled` 1. Master toggle stays disabled until ≥1 “To devices using”
/// iface is checked; Turn On confirmation sheet; SharingDevices lists
/// bridge/en iface names. Absent plist ⇒ off.
fn internet_sharing_on() -> bool {
    const PATH: &str = "/Library/Preferences/SystemConfiguration/com.apple.nat.plist";
    let Ok(root) = plist::Value::from_file(PATH) else {
        return false;
    };
    let Some(dict) = root.as_dictionary() else {
        return false;
    };
    let Some(nat) = dict.get("NAT").and_then(|v| v.as_dictionary()) else {
        return false;
    };
    plist_truthy(nat.get("Enabled"))
}

/// Live trap 2026-12-06: Bluetooth Sharing: On/Off ↔
/// `IOBluetoothPreferenceGetServicesEnabled` (call BuildPrefsServerConnection first).
fn bluetooth_sharing_on() -> bool {
    unsafe {
        let handle = libc::dlopen(
            c"/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth".as_ptr(),
            libc::RTLD_LAZY,
        );
        if handle.is_null() {
            return false;
        }
        type VoidFn = unsafe extern "C" fn();
        type GetBool = unsafe extern "C" fn() -> u8;
        let build = libc::dlsym(
            handle,
            c"IOBluetoothPreferenceBuildPrefsServerConnection".as_ptr(),
        );
        if !build.is_null() {
            let build: VoidFn = std::mem::transmute_copy(&build);
            build();
        }
        let get = libc::dlsym(handle, c"IOBluetoothPreferenceGetServicesEnabled".as_ptr());
        if get.is_null() {
            return false;
        }
        let get: GetBool = std::mem::transmute_copy(&get);
        get() != 0
    }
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
