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

use crate::prefs;
use crate::user_store::output;
use crate::{Error, Result};

const SSHD: &str = "com.openssh.sshd";
const SCREENSHARING: &str = "com.apple.screensharing";
const SMBD: &str = "com.apple.smbd";
const AESERVER: &str = "com.apple.AEServer";
const MEDIA_APP: &str = "com.apple.amp.mediasharingd";
const MEDIA_HOME: &str = "home-sharing-enabled";
const MEDIA_GUESTS: &str = "public-sharing-enabled";
const MEDIA_PHOTOS: &str = "photo-sharing-enabled";
const MEDIA_LIBRARY_NAME: &str = "shared-library-name";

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
    /// Media Sharing · Home Sharing.
    pub media_sharing_home: bool,
    /// Media Sharing · Share media with guests.
    pub media_sharing_guests: bool,
    /// Media Sharing · Share photos with Apple TV.
    pub media_sharing_photos: bool,
    /// Media Sharing · Library Name (`shared-library-name`).
    pub library_name: String,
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
    /// Internet Sharing · Share your connection from (PrimaryUserReadable).
    pub internet_sharing_from: String,
    /// Internet Sharing · To devices using (SharingDevices, comma-joined).
    pub internet_sharing_to: String,
    /// `scutil --get ComputerName`.
    pub computer_name: String,
    /// `scutil --get LocalHostName` (UI shows `name.local`).
    pub local_hostname: String,
}

pub fn get() -> Result<SharingPaneStatus> {
    let media_home = media_flag(MEDIA_HOME);
    let media_guests = media_flag(MEDIA_GUESTS);
    let media_photos = media_flag(MEDIA_PHOTOS);
    let nat = nat_status();
    Ok(SharingPaneStatus {
        remote_login: launchd_enabled(SSHD),
        screen_sharing: launchd_enabled(SCREENSHARING),
        file_sharing: launchd_enabled(SMBD),
        content_caching: content_caching_activated(),
        media_sharing: media_home || media_guests || media_photos,
        media_sharing_home: media_home,
        media_sharing_guests: media_guests,
        media_sharing_photos: media_photos,
        library_name: media_string(MEDIA_LIBRARY_NAME),
        remote_application_scripting: launchd_enabled(AESERVER),
        bluetooth_sharing: bluetooth_sharing_on(),
        printer_sharing: printer_sharing_on(),
        remote_management: remote_management_on(),
        internet_sharing: nat.enabled,
        internet_sharing_from: nat.from,
        internet_sharing_to: nat.to,
        computer_name: scutil_get("ComputerName"),
        local_hostname: scutil_get("LocalHostName"),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        // The plist alone does not update the live service on 26B131.
        // Until an authorized service write is verified, use native Settings.
        "media-sharing-guests" => Err(Error::Unsupported(
            "change Share media with guests in System Settings > General > Sharing > Media Sharing",
        )),
        "media-sharing-photos" => set_media_flag(MEDIA_PHOTOS, parse_on_off(next)?),
        "library-name" => {
            let name = next.trim();
            if name.is_empty() || name == "—" {
                return Err(Error::Unsupported(
                    "library-name must be a non-empty string",
                ));
            }
            prefs::set_string_app(MEDIA_APP, MEDIA_LIBRARY_NAME, name)
        }
        "media-sharing-home" => Err(Error::Unsupported(
            "Home Sharing needs Apple Account authorization",
        )),
        "remote-login"
        | "screen-sharing"
        | "file-sharing"
        | "content-caching"
        | "media-sharing"
        | "remote-application-scripting"
        | "bluetooth-sharing"
        | "printer-sharing"
        | "remote-management"
        | "internet-sharing" => Err(Error::Unsupported(
            "sharing service flips need administrator authorization",
        )),
        _ => Err(Error::Unsupported("unknown sharing field")),
    }
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("expected on or off")),
    }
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

/// Live trap 2026-12-06: Media Sharing flags live in
/// `com.apple.amp.mediasharingd` (`home-sharing-enabled` /
/// `public-sharing-enabled` / `photo-sharing-enabled`). Store uses 0/1 ints.
fn media_flag(key: &str) -> bool {
    if let Ok(Some(n)) = prefs::get_i32_app(MEDIA_APP, key) {
        return n != 0;
    }
    prefs::get_bool_app(MEDIA_APP, key)
        .ok()
        .flatten()
        .unwrap_or(false)
}

fn media_string(key: &str) -> String {
    prefs::get_string_app(MEDIA_APP, key)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn set_media_flag(key: &str, on: bool) -> Result<()> {
    // Settings writes 0/1 integers, not CFBoolean.
    prefs::set_i32_app(MEDIA_APP, key, if on { 1 } else { 0 })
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

struct NatStatus {
    enabled: bool,
    from: String,
    to: String,
}

/// Live trap 2026-12-06: Internet Sharing On ↔
/// `/Library/Preferences/SystemConfiguration/com.apple.nat.plist` →
/// `NAT.Enabled` 1. Master toggle stays disabled until ≥1 “To devices using”
/// iface is checked; Turn On confirmation sheet; SharingDevices lists
/// bridge/en iface names. Absent plist ⇒ off.
fn nat_status() -> NatStatus {
    const PATH: &str = "/Library/Preferences/SystemConfiguration/com.apple.nat.plist";
    let empty = NatStatus {
        enabled: false,
        from: String::new(),
        to: String::new(),
    };
    let Ok(root) = plist::Value::from_file(PATH) else {
        return empty;
    };
    let Some(dict) = root.as_dictionary() else {
        return empty;
    };
    let Some(nat) = dict.get("NAT").and_then(|v| v.as_dictionary()) else {
        return empty;
    };
    let from = nat
        .get("PrimaryInterface")
        .and_then(|v| v.as_dictionary())
        .and_then(|pi| pi.get("PrimaryUserReadable"))
        .and_then(|v| v.as_string())
        .unwrap_or("")
        .to_string();
    let to = match nat.get("SharingDevices") {
        Some(plist::Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_string())
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    };
    NatStatus {
        enabled: plist_truthy(nat.get("Enabled")),
        from,
        to,
    }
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
    fn guest_sharing_rejects_writes_without_touching_the_mirror() {
        for value in ["on", "off"] {
            assert!(matches!(
                apply_field("media-sharing-guests", value),
                Err(Error::Unsupported(_))
            ));
        }
    }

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
