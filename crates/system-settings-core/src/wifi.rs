//! Wi-Fi pane — power trapped 2026-09-03 on 26.5.1 (25F80). See `docs/re/wifi.md`.
//!
//! `Wi-Fi.appex` links `CoreWLAN`/`CoreWiFi`/`WiFiSettingsKit` and holds
//! `com.apple.private.corewifi.*` entitlements — it talks to the per-user
//! `WiFiAgent` daemon over XPC, which is the same path the public
//! `networksetup` CLI drives (confirmed by live trap: both flip
//! `PowerEnabled` in the same file). No private-entitlement XPC call is
//! needed for this control; `networksetup` is Apple's own front door onto
//! the same committed store.

use std::process::Command;

use crate::{Error, Result};

const AIRPORT_PLIST: &str = "/Library/Preferences/SystemConfiguration/com.apple.airport.preferences.plist";
/// Root-owned (0600) — not directly readable by an unprivileged process.
/// Kept here for documentation; `known_network_count` degrades to `Ok(0)`.
const KNOWN_NETWORKS_PLIST: &str = "/Library/Preferences/com.apple.wifi.known-networks.plist";

#[derive(Clone, Debug, PartialEq)]
pub struct WifiStatus {
    pub power: bool,
    pub interface: String,
    pub known_network_count: usize,
}

fn networksetup() -> &'static str {
    "/usr/sbin/networksetup"
}

/// Parses `networksetup -listallhardwareports` for the Wi-Fi `Device:` line.
fn wifi_interface() -> Result<String> {
    let out = Command::new(networksetup())
        .arg("-listallhardwareports")
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "Hardware Port: Wi-Fi" {
            for l2 in lines.by_ref() {
                if let Some(dev) = l2.strip_prefix("Device: ") {
                    return Ok(dev.trim().to_string());
                }
                if l2.trim().is_empty() {
                    break;
                }
            }
        }
    }
    Ok("en0".to_string())
}

fn airport_dict() -> Result<plist::Dictionary> {
    plist::Value::from_file(AIRPORT_PLIST)
        .map_err(|e| Error::Plist(e.to_string()))?
        .into_dictionary()
        .ok_or_else(|| Error::Plist("airport preferences root not a dict".into()))
}

/// `PowerEnabled` in `com.apple.airport.preferences.plist` — trapped via
/// `networksetup -setairportpower en0 off/on`: `true` <-> `false` 1:1.
pub fn power_get() -> Result<bool> {
    let dict = airport_dict()?;
    Ok(dict
        .get("PowerEnabled")
        .and_then(|v| v.as_boolean())
        .unwrap_or(true))
}

pub fn power_set(on: bool) -> Result<()> {
    let iface = wifi_interface()?;
    let status = Command::new(networksetup())
        .args(["-setairportpower", &iface, if on { "on" } else { "off" }])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("networksetup -setairportpower failed"));
    }
    Ok(())
}

/// `AutoHotspotMode`: Personal Hotspot Automatic / Never / Ask To Join.
pub fn auto_hotspot_mode() -> Result<String> {
    let dict = airport_dict()?;
    Ok(dict
        .get("AutoHotspotMode")
        .and_then(|v| v.as_string())
        .unwrap_or("Automatic")
        .to_string())
}

/// `RememberJoinedNetworks` — backs "Auto-Join" defaults for newly joined networks.
pub fn remember_joined_networks() -> Result<bool> {
    let dict = airport_dict()?;
    Ok(dict
        .get("RememberJoinedNetworks")
        .and_then(|v| v.as_boolean())
        .unwrap_or(true))
}

/// 0600 root-owned store; unreadable without privilege escalation this
/// process does not request. Returns 0 rather than failing `get()`.
pub fn known_network_count() -> Result<usize> {
    let v = plist::Value::from_file(KNOWN_NETWORKS_PLIST).map_err(|e| Error::Plist(e.to_string()))?;
    Ok(v.into_dictionary().map(|d| d.len()).unwrap_or(0))
}

pub fn get() -> Result<WifiStatus> {
    Ok(WifiStatus {
        power: power_get()?,
        interface: wifi_interface()?,
        known_network_count: known_network_count().unwrap_or(0),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "power" => power_set(next == "on"),
        _ => Err(Error::Unsupported("wifi field")),
    }
}
