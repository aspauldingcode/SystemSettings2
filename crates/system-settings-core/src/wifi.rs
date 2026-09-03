//! Wi-Fi pane — power trapped 2026-09-03 on 26.5.1 (25F80). See `docs/re/wifi.md`.
//!
//! `Wi-Fi.appex` links `CoreWLAN`/`CoreWiFi`/`WiFiSettingsKit` and holds
//! `com.apple.private.corewifi.*` entitlements — it talks to the per-user
//! `WiFiAgent` daemon over XPC, which is the same path the public
//! `networksetup` CLI drives (confirmed by live trap: both flip
//! `PowerEnabled` in the same file). No private-entitlement XPC call is
//! needed for this control; `networksetup` is Apple's own front door onto
//! the same committed store.

use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use crate::{Error, Result};

const AIRPORT_PLIST: &str =
    "/Library/Preferences/SystemConfiguration/com.apple.airport.preferences.plist";
const NETWORK_PREFERENCES_PLIST: &str =
    "/Library/Preferences/SystemConfiguration/preferences.plist";
/// Root-owned (0600) — not directly readable by an unprivileged process.
/// Kept here for documentation; `known_network_count` degrades to `Ok(0)`.
const KNOWN_NETWORKS_PLIST: &str = "/Library/Preferences/com.apple.wifi.known-networks.plist";

#[derive(Clone, Debug, PartialEq)]
pub struct WifiStatus {
    pub power: bool,
    pub interface: String,
    pub current_network: Option<String>,
    pub current_security: Option<String>,
    pub signal_strength_dbm: Option<i64>,
    pub ipv4_address: Option<String>,
    pub router: Option<String>,
    pub wifi_address: Option<String>,
    pub hardware_address: Option<String>,
    pub known_network_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KnownNetwork {
    pub ssid: String,
    pub auto_join: bool,
    pub low_data_mode: bool,
    pub limit_ip_tracking: bool,
    pub private_address_mode: Option<String>,
    pub security_types: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyEndpoint {
    pub enabled: bool,
    pub server: String,
    pub port: u16,
    pub authenticated: bool,
}

fn networksetup() -> &'static str {
    "/usr/sbin/networksetup"
}

fn networksetup_output(args: &[&str]) -> Result<String> {
    let output = Command::new(networksetup()).args(args).output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("networksetup command failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn networksetup_status(args: &[&str]) -> Result<()> {
    let status = Command::new(networksetup()).args(args).status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "networksetup write failed; administrator authorization may be required",
        ));
    }
    Ok(())
}

fn networksetup_list_get(command: &str) -> Result<Vec<String>> {
    let service = wifi_service()?;
    let text = networksetup_output(&[command, &service])?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("There aren't any"))
        .map(str::to_owned)
        .collect())
}

fn networksetup_list_set(command: &str, values: &[String]) -> Result<()> {
    let service = wifi_service()?;
    let mut args = vec![command.to_owned(), service];
    if values.is_empty() {
        args.push("Empty".into());
    } else {
        args.extend(values.iter().cloned());
    }
    let status = Command::new(networksetup()).args(&args).status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "networksetup list write failed; administrator authorization may be required",
        ));
    }
    Ok(())
}

fn comma_values(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Parses `networksetup -listallhardwareports` for the Wi-Fi `Device:` line.
fn wifi_interface() -> Result<String> {
    let text = networksetup_output(&["-listallhardwareports"])?;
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

fn wifi_service() -> Result<String> {
    let text = networksetup_output(&["-listnetworkserviceorder"])?;
    let mut previous = "";
    for line in text.lines() {
        if line.contains("Hardware Port: Wi-Fi") {
            if let Some((_, service)) = previous.split_once(") ") {
                return Ok(service.trim().to_owned());
            }
        }
        previous = line;
    }
    Ok("Wi-Fi".to_owned())
}

fn current_network(interface: &str) -> Result<Option<String>> {
    let text = networksetup_output(&["-getairportnetwork", interface])?;
    let public = text
        .trim()
        .strip_prefix("Current Wi-Fi Network: ")
        .map(str::to_owned);
    Ok(public.or(current_network_from_dynamic_store(interface)?))
}

fn decode_hex(input: &str) -> Option<Vec<u8>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    (0..input.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&input[index..index + 2], 16).ok())
        .collect()
}

fn uid_index(value: &plist::Value) -> Option<usize> {
    match value {
        plist::Value::Uid(uid) => usize::try_from(uid.get()).ok(),
        _ => None,
    }
}

fn scan_archive_value(bytes: &[u8], name: &str) -> Option<plist::Value> {
    let archive = plist::Value::from_reader(Cursor::new(bytes)).ok()?;
    let objects = archive.as_dictionary()?.get("$objects")?.as_array()?;
    let root = objects.get(1)?.as_dictionary()?;
    let keys = root.get("NS.keys")?.as_array()?;
    let values = root.get("NS.objects")?.as_array()?;
    keys.iter().zip(values).find_map(|(key, value)| {
        let key = objects.get(uid_index(key)?)?.as_string()?;
        if key != name {
            return None;
        }
        objects.get(uid_index(value)?).cloned()
    })
}

fn current_scan_record(interface: &str) -> Result<Option<Vec<u8>>> {
    let mut child = Command::new("/usr/sbin/scutil")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    if let Some(stdin) = child.stdin.as_mut() {
        writeln!(stdin, "show State:/Network/Interface/{interface}/AirPort")?;
    }
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("scutil AirPort state failed"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let hex = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("CachedScanRecord : <data> 0x"));
    Ok(hex.and_then(decode_hex))
}

fn current_network_from_dynamic_store(interface: &str) -> Result<Option<String>> {
    Ok(current_scan_record(interface)?
        .as_deref()
        .and_then(|bytes| scan_archive_value(bytes, "SSID_STR"))
        .as_ref()
        .and_then(plist::Value::as_string)
        .map(str::to_owned))
}

fn current_signal_strength(interface: &str) -> Result<Option<i64>> {
    Ok(current_scan_record(interface)?
        .as_deref()
        .and_then(|bytes| scan_archive_value(bytes, "RSSI"))
        .as_ref()
        .and_then(plist::Value::as_signed_integer))
}

fn current_security(interface: &str) -> Result<Option<String>> {
    let Some(record) = current_scan_record(interface)? else {
        return Ok(None);
    };
    let flag = |key: &str| {
        scan_archive_value(&record, key)
            .as_ref()
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false)
    };
    Ok(if flag("ALLOW_WPA3_SAE") {
        Some("WPA3 Personal".into())
    } else if flag("ALLOW_WPA2_PSK") {
        Some("WPA2 Personal".into())
    } else if flag("ALLOW_WPA2_EAP") || flag("ALLOW_WPA_EAP") {
        Some("Enterprise".into())
    } else if flag("WEP40") || flag("WEPOPENSYSTEM") {
        Some("WEP".into())
    } else {
        Some("None".into())
    })
}

fn parse_service_details(text: &str) -> (Option<String>, Option<String>, Option<String>) {
    let value = |prefix: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(prefix))
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "none")
            .map(str::to_owned)
    };
    (
        value("IP address: "),
        value("Router: "),
        value("Wi-Fi ID: "),
    )
}

fn service_details() -> Result<(Option<String>, Option<String>, Option<String>)> {
    let service = wifi_service()?;
    Ok(parse_service_details(&networksetup_output(&[
        "-getinfo", &service,
    ])?))
}

fn current_wifi_address(interface: &str) -> Result<Option<String>> {
    let output = Command::new("/sbin/ifconfig").arg(interface).output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("ifconfig Wi-Fi interface failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| line.trim().strip_prefix("ether ").map(str::to_owned)))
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

pub fn auto_hotspot_mode_set(mode: &str) -> Result<()> {
    let stored = match mode {
        "automatic" | "Automatic" => "Automatic",
        "ask" | "AskToJoin" => "AskToJoin",
        "never" | "Never" => "Never",
        _ => return Err(Error::Unsupported("ask-to-join-hotspots mode")),
    };
    let mut dict = airport_dict()?;
    dict.insert(
        "AutoHotspotMode".into(),
        plist::Value::String(stored.into()),
    );
    write_plist_dictionary(AIRPORT_PLIST, dict)?;
    reload_airportd()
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
    let v =
        plist::Value::from_file(KNOWN_NETWORKS_PLIST).map_err(|e| Error::Plist(e.to_string()))?;
    Ok(v.into_dictionary().map(|d| d.len()).unwrap_or(0))
}

fn known_network_dictionary() -> Result<plist::Dictionary> {
    plist::Value::from_file(KNOWN_NETWORKS_PLIST)
        .map_err(|e| Error::Plist(e.to_string()))?
        .into_dictionary()
        .ok_or_else(|| Error::Plist("known-network preferences root not a dict".into()))
}

fn profile<'a>(networks: &'a plist::Dictionary, ssid: &str) -> Result<&'a plist::Dictionary> {
    networks
        .get(&format!("wifi.network.ssid.{ssid}"))
        .and_then(plist::Value::as_dictionary)
        .ok_or_else(|| Error::Plist(format!("known Wi-Fi network not found: {ssid}")))
}

/// Per-network `LowDataMode` from the root-owned CoreWiFi profile store.
/// This requires root or equivalent read access.
pub fn low_data_mode_get(ssid: &str) -> Result<bool> {
    Ok(profile(&known_network_dictionary()?, ssid)?
        .get("LowDataMode")
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false))
}

/// `AutoJoinDisabled` is inverse and absent when automatic joining is enabled.
pub fn auto_join_get(ssid: &str) -> Result<bool> {
    Ok(!profile(&known_network_dictionary()?, ssid)?
        .get("AutoJoinDisabled")
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false))
}

/// Missing means enabled; Settings writes `PrivacyProxyEnabled = false` when
/// "Limit IP address tracking" is disabled for one network.
pub fn limit_ip_tracking_get(ssid: &str) -> Result<bool> {
    Ok(profile(&known_network_dictionary()?, ssid)?
        .get("PrivacyProxyEnabled")
        .and_then(plist::Value::as_boolean)
        .unwrap_or(true))
}

/// Explicit per-network private-address override. `None` means the system
/// default (Fixed on this host) applies.
pub fn private_address_mode_get(ssid: &str) -> Result<Option<String>> {
    Ok(profile(&known_network_dictionary()?, ssid)?
        .get("PrivateMACAddressModeUserSetting")
        .and_then(plist::Value::as_string)
        .map(|value| match value {
            "static" => "fixed".to_owned(),
            other => other.to_owned(),
        }))
}

/// Root-readable inventory backing the Advanced known-network table.
pub fn known_networks() -> Result<Vec<KnownNetwork>> {
    let mut networks = known_network_dictionary()?
        .into_iter()
        .filter_map(|(key, value)| {
            let ssid = key.strip_prefix("wifi.network.ssid.")?.to_owned();
            let profile = value.into_dictionary()?;
            let private_address_mode = profile
                .get("PrivateMACAddressModeUserSetting")
                .and_then(plist::Value::as_string)
                .map(|value| match value {
                    "static" => "fixed".to_owned(),
                    other => other.to_owned(),
                });
            let security_types = profile
                .get("SupportedSecurityTypes")
                .map(|value| match value {
                    plist::Value::String(value) => vec![value.clone()],
                    plist::Value::Array(values) => values
                        .iter()
                        .filter_map(plist::Value::as_string)
                        .map(str::to_owned)
                        .collect(),
                    _ => Vec::new(),
                })
                .unwrap_or_default();
            Some(KnownNetwork {
                ssid,
                auto_join: !profile
                    .get("AutoJoinDisabled")
                    .and_then(plist::Value::as_boolean)
                    .unwrap_or(false),
                low_data_mode: profile
                    .get("LowDataMode")
                    .and_then(plist::Value::as_boolean)
                    .unwrap_or(false),
                limit_ip_tracking: profile
                    .get("PrivacyProxyEnabled")
                    .and_then(plist::Value::as_boolean)
                    .unwrap_or(true),
                private_address_mode,
                security_types,
            })
        })
        .collect::<Vec<_>>();
    networks.sort_by(|left, right| left.ssid.cmp(&right.ssid));
    Ok(networks)
}

fn set_profile_bool(
    networks: &mut plist::Dictionary,
    ssid: &str,
    key: &str,
    enabled: bool,
) -> Result<()> {
    let profile = networks
        .get_mut(&format!("wifi.network.ssid.{ssid}"))
        .and_then(plist::Value::as_dictionary_mut)
        .ok_or_else(|| Error::Plist(format!("known Wi-Fi network not found: {ssid}")))?;
    if enabled {
        profile.insert(key.into(), plist::Value::Boolean(true));
    } else {
        profile.remove(key);
    }
    Ok(())
}

fn write_known_networks(networks: plist::Dictionary) -> Result<()> {
    write_plist_dictionary(KNOWN_NETWORKS_PLIST, networks)
}

fn write_plist_dictionary(path: &str, dictionary: plist::Dictionary) -> Result<()> {
    let path = Path::new(path);
    let metadata = fs::metadata(path)?;
    let temp = path.with_extension(format!("ss2-{}.tmp", std::process::id()));
    let value = plist::Value::Dictionary(dictionary);
    let result = (|| {
        value
            .to_file_binary(&temp)
            .map_err(|error| Error::Plist(error.to_string()))?;
        fs::set_permissions(
            &temp,
            fs::Permissions::from_mode(metadata.permissions().mode()),
        )?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn reload_airportd() -> Result<()> {
    let status = Command::new("/usr/bin/killall")
        .args(["-HUP", "airportd"])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("reload airportd requires root"));
    }
    Ok(())
}

/// Writes the exact profile field observed from Settings. Run as root: the
/// system store is mode 0600 and airportd must reload it after the atomic save.
pub fn low_data_mode_set(ssid: &str, enabled: bool) -> Result<()> {
    let mut networks = known_network_dictionary()?;
    set_profile_bool(&mut networks, ssid, "LowDataMode", enabled)?;
    write_known_networks(networks)?;
    reload_airportd()
}

pub fn auto_join_set(ssid: &str, enabled: bool) -> Result<()> {
    let mut networks = known_network_dictionary()?;
    set_profile_bool(&mut networks, ssid, "AutoJoinDisabled", !enabled)?;
    write_known_networks(networks)?;
    reload_airportd()
}

pub fn limit_ip_tracking_set(ssid: &str, enabled: bool) -> Result<()> {
    let mut networks = known_network_dictionary()?;
    let profile = networks
        .get_mut(&format!("wifi.network.ssid.{ssid}"))
        .and_then(plist::Value::as_dictionary_mut)
        .ok_or_else(|| Error::Plist(format!("known Wi-Fi network not found: {ssid}")))?;
    if enabled {
        profile.remove("PrivacyProxyEnabled");
    } else {
        profile.insert("PrivacyProxyEnabled".into(), plist::Value::Boolean(false));
    }
    write_known_networks(networks)?;
    reload_airportd()
}

pub fn private_address_mode_set(ssid: &str, mode: &str) -> Result<()> {
    let stored = match mode {
        "default" => None,
        "fixed" => Some("static"),
        "rotating" => Some("rotating"),
        "off" => Some("off"),
        _ => return Err(Error::Unsupported("private Wi-Fi address mode")),
    };
    let mut networks = known_network_dictionary()?;
    let profile = networks
        .get_mut(&format!("wifi.network.ssid.{ssid}"))
        .and_then(plist::Value::as_dictionary_mut)
        .ok_or_else(|| Error::Plist(format!("known Wi-Fi network not found: {ssid}")))?;
    if let Some(stored) = stored {
        profile.insert(
            "PrivateMACAddressModeUserSetting".into(),
            plist::Value::String(stored.into()),
        );
        profile.insert(
            "PrivateMACAddressModeUserSettingUpdatedAt".into(),
            plist::Value::Date(plist::Date::from(SystemTime::now())),
        );
    } else {
        profile.remove("PrivateMACAddressModeUserSetting");
        profile.remove("PrivateMACAddressModeUserSettingUpdatedAt");
    }
    profile.insert(
        "UpdatedAt".into(),
        plist::Value::Date(plist::Date::from(SystemTime::now())),
    );
    write_known_networks(networks)?;
    reload_airportd()
}

pub fn ask_join_networks_mode() -> Result<String> {
    let dict = airport_dict()?;
    let mode = dict
        .get("JoinModeFallback")
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_string);
    Ok(match mode {
        Some("Prompt") => "ask",
        Some("DoNothing") => "off",
        _ => "notify",
    }
    .into())
}

pub fn ask_join_networks_set(mode: &str) -> Result<()> {
    let mut dict = airport_dict()?;
    match mode {
        "notify" => {
            dict.remove("JoinModeFallback");
        }
        "ask" | "off" => {
            let stored = if mode == "ask" { "Prompt" } else { "DoNothing" };
            dict.insert(
                "JoinModeFallback".into(),
                plist::Value::Array(vec![plist::Value::String(stored.into())]),
            );
        }
        _ => return Err(Error::Unsupported("ask-to-join-networks mode")),
    }
    write_plist_dictionary(AIRPORT_PLIST, dict)?;
    reload_airportd()
}

fn airport_bool(key: &str, default: bool) -> Result<bool> {
    Ok(airport_dict()?
        .get(key)
        .and_then(plist::Value::as_boolean)
        .unwrap_or(default))
}

fn airport_bool_set(key: &str, enabled: bool, remove_when_false: bool) -> Result<()> {
    let mut dict = airport_dict()?;
    if !enabled && remove_when_false {
        dict.remove(key);
    } else {
        dict.insert(key.into(), plist::Value::Boolean(enabled));
    }
    write_plist_dictionary(AIRPORT_PLIST, dict)?;
    reload_airportd()
}

pub fn require_admin_network_change_get() -> Result<bool> {
    airport_bool("RequireAdminNetworkChange", false)
}

pub fn require_admin_network_change_set(enabled: bool) -> Result<()> {
    airport_bool_set("RequireAdminNetworkChange", enabled, false)
}

pub fn require_admin_power_toggle_get() -> Result<bool> {
    airport_bool("RequireAdminPowerToggle", false)
}

pub fn require_admin_power_toggle_set(enabled: bool) -> Result<()> {
    airport_bool_set("RequireAdminPowerToggle", enabled, false)
}

pub fn legacy_networks_get() -> Result<bool> {
    airport_bool("AllowLegacyNetworks", false)
}

pub fn legacy_networks_set(enabled: bool) -> Result<()> {
    airport_bool_set("AllowLegacyNetworks", enabled, true)
}

pub fn proxy_auto_discovery_get() -> Result<bool> {
    let service = wifi_service()?;
    let text = networksetup_output(&["-getproxyautodiscovery", &service])?;
    Ok(text
        .lines()
        .any(|line| line.trim() == "Auto Proxy Discovery: On"))
}

pub fn proxy_auto_discovery_set(enabled: bool) -> Result<()> {
    let service = wifi_service()?;
    networksetup_status(&[
        "-setproxyautodiscovery",
        &service,
        if enabled { "on" } else { "off" },
    ])
}

pub fn proxy_auto_config_get() -> Result<bool> {
    let service = wifi_service()?;
    let text = networksetup_output(&["-getautoproxyurl", &service])?;
    Ok(text.lines().any(|line| line.trim() == "Enabled: Yes"))
}

pub fn proxy_auto_config_url_get() -> Result<Option<String>> {
    let service = wifi_service()?;
    let text = networksetup_output(&["-getautoproxyurl", &service])?;
    Ok(text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("URL: ")
            .filter(|value| !value.is_empty() && *value != "(null)")
            .map(str::to_owned)
    }))
}

pub fn proxy_auto_config_set(enabled: bool) -> Result<()> {
    if enabled && proxy_auto_config_url_get()?.is_none() {
        return Err(Error::Unsupported(
            "automatic proxy configuration requires a URL",
        ));
    }
    let service = wifi_service()?;
    networksetup_status(&[
        "-setautoproxystate",
        &service,
        if enabled { "on" } else { "off" },
    ])
}

pub fn proxy_auto_config_url_set(url: &str) -> Result<()> {
    if url.trim().is_empty() {
        return Err(Error::Unsupported("proxy configuration URL is empty"));
    }
    let service = wifi_service()?;
    networksetup_status(&["-setautoproxyurl", &service, url])
}

fn proxy_enabled(command: &str) -> Result<bool> {
    Ok(proxy_endpoint(command)?.enabled)
}

fn proxy_state_set(command: &str, enabled: bool) -> Result<()> {
    let service = wifi_service()?;
    networksetup_status(&[command, &service, if enabled { "on" } else { "off" }])
}

fn proxy_endpoint(command: &str) -> Result<ProxyEndpoint> {
    let service = wifi_service()?;
    let text = networksetup_output(&[command, &service])?;
    let value = |prefix: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(prefix))
            .map(str::trim)
    };
    Ok(ProxyEndpoint {
        enabled: value("Enabled: ") == Some("Yes"),
        server: value("Server: ").unwrap_or_default().to_owned(),
        port: value("Port: ")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
        authenticated: value("Authenticated Proxy Enabled: ") == Some("1"),
    })
}

fn proxy_endpoint_set(command: &str, server: &str, port: u16) -> Result<()> {
    let service = wifi_service()?;
    networksetup_status(&[command, &service, server, &port.to_string(), "off", "", ""])
}

pub fn web_proxy_get() -> Result<bool> {
    proxy_enabled("-getwebproxy")
}

pub fn web_proxy_set(enabled: bool) -> Result<()> {
    proxy_state_set("-setwebproxystate", enabled)
}

pub fn web_proxy_endpoint_get() -> Result<ProxyEndpoint> {
    proxy_endpoint("-getwebproxy")
}

pub fn web_proxy_server_set(server: &str) -> Result<()> {
    let current = web_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated web proxy without credentials",
        ));
    }
    proxy_endpoint_set(
        "-setwebproxy",
        server,
        if current.port == 0 {
            8080
        } else {
            current.port
        },
    )
}

pub fn web_proxy_port_set(port: u16) -> Result<()> {
    let current = web_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated web proxy without credentials",
        ));
    }
    if current.server.is_empty() {
        return Err(Error::Unsupported("web proxy server is empty"));
    }
    proxy_endpoint_set("-setwebproxy", &current.server, port)
}

pub fn secure_web_proxy_get() -> Result<bool> {
    proxy_enabled("-getsecurewebproxy")
}

pub fn secure_web_proxy_set(enabled: bool) -> Result<()> {
    proxy_state_set("-setsecurewebproxystate", enabled)
}

pub fn secure_web_proxy_endpoint_get() -> Result<ProxyEndpoint> {
    proxy_endpoint("-getsecurewebproxy")
}

pub fn secure_web_proxy_server_set(server: &str) -> Result<()> {
    let current = secure_web_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated secure web proxy without credentials",
        ));
    }
    proxy_endpoint_set(
        "-setsecurewebproxy",
        server,
        if current.port == 0 {
            8080
        } else {
            current.port
        },
    )
}

pub fn secure_web_proxy_port_set(port: u16) -> Result<()> {
    let current = secure_web_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated secure web proxy without credentials",
        ));
    }
    if current.server.is_empty() {
        return Err(Error::Unsupported("secure web proxy server is empty"));
    }
    proxy_endpoint_set("-setsecurewebproxy", &current.server, port)
}

pub fn socks_proxy_get() -> Result<bool> {
    proxy_enabled("-getsocksfirewallproxy")
}

pub fn socks_proxy_set(enabled: bool) -> Result<()> {
    proxy_state_set("-setsocksfirewallproxystate", enabled)
}

pub fn socks_proxy_endpoint_get() -> Result<ProxyEndpoint> {
    proxy_endpoint("-getsocksfirewallproxy")
}

pub fn socks_proxy_server_set(server: &str) -> Result<()> {
    let current = socks_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated SOCKS proxy without credentials",
        ));
    }
    proxy_endpoint_set(
        "-setsocksfirewallproxy",
        server,
        if current.port == 0 {
            1080
        } else {
            current.port
        },
    )
}

pub fn socks_proxy_port_set(port: u16) -> Result<()> {
    let current = socks_proxy_endpoint_get()?;
    if current.authenticated {
        return Err(Error::Unsupported(
            "refusing to replace authenticated SOCKS proxy without credentials",
        ));
    }
    if current.server.is_empty() {
        return Err(Error::Unsupported("SOCKS proxy server is empty"));
    }
    proxy_endpoint_set("-setsocksfirewallproxy", &current.server, port)
}

pub fn dns_servers_get() -> Result<Vec<String>> {
    networksetup_list_get("-getdnsservers")
}

pub fn dns_servers_set(servers: &[String]) -> Result<()> {
    networksetup_list_set("-setdnsservers", servers)
}

pub fn search_domains_get() -> Result<Vec<String>> {
    networksetup_list_get("-getsearchdomains")
}

pub fn search_domains_set(domains: &[String]) -> Result<()> {
    networksetup_list_set("-setsearchdomains", domains)
}

pub fn proxy_bypass_domains_get() -> Result<Vec<String>> {
    networksetup_list_get("-getproxybypassdomains")
}

pub fn proxy_bypass_domains_set(domains: &[String]) -> Result<()> {
    networksetup_list_set("-setproxybypassdomains", domains)
}

pub fn hardware_manual_get() -> Result<bool> {
    let interface = wifi_interface()?;
    let value = plist::Value::from_file(NETWORK_PREFERENCES_PLIST)
        .map_err(|_| Error::Unsupported("unable to read network preferences"))?;
    let root = value
        .as_dictionary()
        .ok_or(Error::Unsupported("network preferences root"))?;
    let current_set = root
        .get("CurrentSet")
        .and_then(plist::Value::as_string)
        .and_then(|path| path.strip_prefix("/Sets/"))
        .ok_or(Error::Unsupported("current network set"))?;
    let airport = root
        .get("Sets")
        .and_then(plist::Value::as_dictionary)
        .and_then(|sets| sets.get(current_set))
        .and_then(plist::Value::as_dictionary)
        .and_then(|set| set.get("Network"))
        .and_then(plist::Value::as_dictionary)
        .and_then(|network| network.get("Interface"))
        .and_then(plist::Value::as_dictionary)
        .and_then(|interfaces| interfaces.get(&interface))
        .and_then(plist::Value::as_dictionary)
        .and_then(|interface| interface.get("AirPort"))
        .and_then(plist::Value::as_dictionary);
    Ok(airport.is_some_and(|dictionary| dictionary.contains_key("MTU")))
}

pub fn hardware_mtu_get() -> Result<u16> {
    let interface = wifi_interface()?;
    let text = networksetup_output(&["-getMTU", &interface])?;
    text.split("Current Setting: ")
        .nth(1)
        .and_then(|value| value.trim().trim_end_matches(')').parse().ok())
        .ok_or(Error::Unsupported("unable to parse Wi-Fi MTU"))
}

pub fn hardware_automatic_set() -> Result<()> {
    let interface = wifi_interface()?;
    networksetup_status(&["-setMTUAndMediaAutomatically", &interface])
}

pub fn hardware_mtu_set(mtu: u16) -> Result<()> {
    if !(1280..=1500).contains(&mtu) {
        return Err(Error::Unsupported(
            "Wi-Fi MTU must be between 1280 and 1500",
        ));
    }
    let interface = wifi_interface()?;
    networksetup_status(&["-setMTU", &interface, &mtu.to_string()])
}

fn wifi_protocol(protocol: &str) -> Result<plist::Dictionary> {
    let value = plist::Value::from_file(NETWORK_PREFERENCES_PLIST)
        .map_err(|_| Error::Unsupported("unable to read network preferences"))?;
    value
        .as_dictionary()
        .and_then(|root| root.get("NetworkServices"))
        .and_then(plist::Value::as_dictionary)
        .and_then(|services| {
            services.values().find(|service| {
                service
                    .as_dictionary()
                    .and_then(|dictionary| dictionary.get("UserDefinedName"))
                    .and_then(plist::Value::as_string)
                    == Some("Wi-Fi")
            })
        })
        .and_then(plist::Value::as_dictionary)
        .and_then(|service| service.get(protocol))
        .and_then(plist::Value::as_dictionary)
        .cloned()
        .ok_or(Error::Unsupported("Wi-Fi protocol configuration"))
}

fn wifi_service_id() -> Result<String> {
    let value = plist::Value::from_file(NETWORK_PREFERENCES_PLIST)
        .map_err(|_| Error::Unsupported("unable to read network preferences"))?;
    value
        .as_dictionary()
        .and_then(|root| root.get("NetworkServices"))
        .and_then(plist::Value::as_dictionary)
        .and_then(|services| {
            services.iter().find_map(|(id, service)| {
                (service
                    .as_dictionary()
                    .and_then(|dictionary| dictionary.get("UserDefinedName"))
                    .and_then(plist::Value::as_string)
                    == Some("Wi-Fi"))
                .then(|| id.clone())
            })
        })
        .ok_or(Error::Unsupported("Wi-Fi service ID"))
}

fn clear_dhcp_client_id() -> Result<()> {
    let service_id = wifi_service_id()?;
    let path = format!("/NetworkServices/{service_id}/IPv4");
    let script = format!("get {path}\nd.remove DHCPClientID\nset {path}\ncommit\napply\nquit\n");
    let mut child = Command::new("/usr/sbin/scutil")
        .arg("--prefs")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or(Error::Unsupported("scutil stdin"))?
        .write_all(script.as_bytes())?;
    if !child.wait()?.success() {
        return Err(Error::Unsupported(
            "scutil preference write failed; root is required",
        ));
    }
    Ok(())
}

fn valid_scutil_token(value: &str) -> bool {
    value
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || ".:-_".contains(character))
}

fn smb_values() -> (String, String, Vec<String>) {
    let dictionary = wifi_protocol("SMB").unwrap_or_default();
    let string = |key: &str| {
        dictionary
            .get(key)
            .and_then(plist::Value::as_string)
            .unwrap_or_default()
            .to_owned()
    };
    let servers = dictionary
        .get("WINSAddresses")
        .and_then(plist::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(plist::Value::as_string)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    (string("NetBIOSName"), string("Workgroup"), servers)
}

fn smb_values_set(name: &str, workgroup: &str, servers: &[String]) -> Result<()> {
    if !valid_scutil_token(name)
        || !valid_scutil_token(workgroup)
        || !servers.iter().all(|server| valid_scutil_token(server))
    {
        return Err(Error::Unsupported("invalid WINS/NetBIOS value"));
    }
    let service_id = wifi_service_id()?;
    let path = format!("/NetworkServices/{service_id}/SMB");
    if name.is_empty() && workgroup.is_empty() && servers.is_empty() {
        let script = format!("remove {path}\ncommit\napply\nquit\n");
        let mut child = Command::new("/usr/sbin/scutil")
            .arg("--prefs")
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .as_mut()
            .ok_or(Error::Unsupported("scutil stdin"))?
            .write_all(script.as_bytes())?;
        if !child.wait()?.success() {
            return Err(Error::Unsupported(
                "scutil SMB removal failed; root is required",
            ));
        }
        return Ok(());
    }
    let mut script = String::from("d.init\n");
    if !name.is_empty() {
        script.push_str(&format!("d.add NetBIOSName {name}\n"));
    }
    if !workgroup.is_empty() {
        script.push_str(&format!("d.add Workgroup {workgroup}\n"));
    }
    if !servers.is_empty() {
        script.push_str(&format!("d.add WINSAddresses * {}\n", servers.join(" ")));
    }
    script.push_str(&format!("set {path}\ncommit\napply\nquit\n"));
    let mut child = Command::new("/usr/sbin/scutil")
        .arg("--prefs")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or(Error::Unsupported("scutil stdin"))?
        .write_all(script.as_bytes())?;
    if !child.wait()?.success() {
        return Err(Error::Unsupported(
            "scutil SMB write failed; root is required",
        ));
    }
    Ok(())
}

fn smb_key_set(key: &str, values: &[String]) -> Result<()> {
    if !values.iter().all(|value| valid_scutil_token(value)) {
        return Err(Error::Unsupported("invalid WINS/NetBIOS value"));
    }
    let service_id = wifi_service_id()?;
    let path = format!("/NetworkServices/{service_id}/SMB");
    let mut probe = Command::new("/usr/sbin/scutil")
        .arg("--prefs")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    probe
        .stdin
        .as_mut()
        .ok_or(Error::Unsupported("scutil stdin"))?
        .write_all(format!("get {path}\nquit\n").as_bytes())?;
    let output = probe.wait_with_output()?;
    let exists = !String::from_utf8_lossy(&output.stdout).contains("No such key")
        && !String::from_utf8_lossy(&output.stderr).contains("No such key");
    let mut script = if exists {
        format!("get {path}\nd.remove {key}\n")
    } else {
        String::from("d.init\n")
    };
    if !values.is_empty() {
        let array = key == "WINSAddresses";
        script.push_str(&format!(
            "d.add {key} {}{}\n",
            if array { "* " } else { "" },
            values.join(" ")
        ));
    }
    script.push_str(&format!("set {path}\ncommit\napply\nquit\n"));
    let mut child = Command::new("/usr/sbin/scutil")
        .arg("--prefs")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or(Error::Unsupported("scutil stdin"))?
        .write_all(script.as_bytes())?;
    if !child.wait()?.success() {
        return Err(Error::Unsupported(
            "scutil SMB update failed; root is required",
        ));
    }
    Ok(())
}

fn protocol_string(protocol: &str, key: &str) -> Result<Option<String>> {
    Ok(wifi_protocol(protocol)?
        .get(key)
        .and_then(plist::Value::as_string)
        .map(str::to_owned))
}

fn protocol_first_string(protocol: &str, key: &str) -> Result<Option<String>> {
    Ok(wifi_protocol(protocol)?
        .get(key)
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_string)
        .map(str::to_owned))
}

fn protocol_first_u64(protocol: &str, key: &str) -> Result<Option<u64>> {
    Ok(wifi_protocol(protocol)?
        .get(key)
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_unsigned_integer))
}

pub fn ipv4_config_get() -> Result<String> {
    Ok(match protocol_string("IPv4", "ConfigMethod")?.as_deref() {
        Some("DHCP") => "dhcp",
        Some("INFORM") => "dhcp-manual",
        Some("Manual") => "manual",
        Some("Off") => "off",
        _ => "unknown",
    }
    .into())
}

pub fn ipv4_address_get() -> Result<Option<String>> {
    protocol_first_string("IPv4", "Addresses")
}

pub fn ipv4_subnet_mask_get() -> Result<Option<String>> {
    protocol_first_string("IPv4", "SubnetMasks")
}

pub fn ipv4_router_get() -> Result<Option<String>> {
    protocol_string("IPv4", "Router")
}

pub fn dhcp_client_id_get() -> Result<Option<String>> {
    protocol_string("IPv4", "DHCPClientID")
}

pub fn ipv4_config_set(method: &str) -> Result<()> {
    let service = wifi_service()?;
    match method {
        "dhcp" => {
            let client_id = dhcp_client_id_get()?.unwrap_or_default();
            if client_id.is_empty() {
                networksetup_status(&["-setdhcp", &service])
            } else {
                networksetup_status(&["-setdhcp", &service, &client_id])
            }
        }
        "dhcp-manual" => {
            let address = ipv4_address_get()?.ok_or(Error::Unsupported("IPv4 address is empty"))?;
            networksetup_status(&["-setmanualwithdhcprouter", &service, &address])
        }
        "manual" => {
            let status = get()?;
            let address = ipv4_address_get()?
                .or(status.ipv4_address)
                .ok_or(Error::Unsupported("IPv4 address is empty"))?;
            let subnet = ipv4_subnet_mask_get()?.unwrap_or_else(|| "255.255.255.0".into());
            let router = ipv4_router_get()?
                .or(status.router)
                .ok_or(Error::Unsupported("IPv4 router is empty"))?;
            networksetup_status(&["-setmanual", &service, &address, &subnet, &router])
        }
        "off" => networksetup_status(&["-setv4off", &service]),
        _ => Err(Error::Unsupported("unknown IPv4 configuration method")),
    }
}

pub fn dhcp_client_id_set(client_id: &str) -> Result<()> {
    let service = wifi_service()?;
    if client_id.is_empty() {
        networksetup_status(&["-setdhcp", &service])?;
        clear_dhcp_client_id()
    } else {
        networksetup_status(&["-setdhcp", &service, client_id])
    }
}

pub fn renew_dhcp_lease() -> Result<()> {
    let interface = wifi_interface()?;
    let status = Command::new("/usr/sbin/scutil")
        .args(["--renew", &interface])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("DHCP lease renewal failed"));
    }
    Ok(())
}

pub fn ipv6_config_get() -> Result<String> {
    Ok(match protocol_string("IPv6", "ConfigMethod")?.as_deref() {
        Some("Automatic") => "automatic",
        Some("Manual") => "manual",
        Some("LinkLocal") => "link-local",
        Some("Off") => "off",
        _ => "unknown",
    }
    .into())
}

pub fn ipv6_address_get() -> Result<Option<String>> {
    protocol_first_string("IPv6", "Addresses")
}

pub fn ipv6_prefix_length_get() -> Result<Option<u64>> {
    protocol_first_u64("IPv6", "PrefixLength")
}

pub fn ipv6_router_get() -> Result<Option<String>> {
    protocol_string("IPv6", "Router")
}

pub fn ipv6_manual_set(address: &str, prefix_length: u8, router: &str) -> Result<()> {
    if address.is_empty() || router.is_empty() || prefix_length > 128 {
        return Err(Error::Unsupported("invalid manual IPv6 configuration"));
    }
    let service = wifi_service()?;
    networksetup_status(&[
        "-setv6manual",
        &service,
        address,
        &prefix_length.to_string(),
        router,
    ])
}

pub fn ipv6_config_set(method: &str) -> Result<()> {
    let service = wifi_service()?;
    match method {
        "automatic" => networksetup_status(&["-setv6automatic", &service]),
        "link-local" => networksetup_status(&["-setv6LinkLocal", &service]),
        "off" => networksetup_status(&["-setv6off", &service]),
        "manual" => {
            let address = ipv6_address_get()?.ok_or(Error::Unsupported("IPv6 address is empty"))?;
            let prefix = ipv6_prefix_length_get()?
                .and_then(|value| u8::try_from(value).ok())
                .ok_or(Error::Unsupported("IPv6 prefix length is empty"))?;
            let router = ipv6_router_get()?.ok_or(Error::Unsupported("IPv6 router is empty"))?;
            ipv6_manual_set(&address, prefix, &router)
        }
        _ => Err(Error::Unsupported("unknown IPv6 configuration method")),
    }
}

pub fn netbios_name_get() -> String {
    let configured = smb_values().0;
    if !configured.is_empty() {
        return configured;
    }
    Command::new("/usr/sbin/scutil")
        .args(["--get", "LocalHostName"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .to_ascii_uppercase()
        })
        .unwrap_or_default()
}

pub fn netbios_name_set(name: &str) -> Result<()> {
    smb_key_set("NetBIOSName", &[name.to_owned()])
}

pub fn workgroup_get() -> String {
    let configured = smb_values().1;
    if configured.is_empty() {
        "WORKGROUP".into()
    } else {
        configured
    }
}

pub fn workgroup_set(workgroup: &str) -> Result<()> {
    smb_key_set("Workgroup", &[workgroup.to_owned()])
}

pub fn wins_servers_get() -> Vec<String> {
    smb_values().2
}

pub fn wins_servers_set(servers: &[String]) -> Result<()> {
    smb_key_set("WINSAddresses", servers)
}

pub fn wins_reset() -> Result<()> {
    smb_values_set("", "", &[])
}

fn ipv6_manual_value_set(value: &str) -> Result<()> {
    let mut parts = value.splitn(3, ',').map(str::trim);
    let address = parts.next().unwrap_or_default();
    let prefix = parts
        .next()
        .ok_or(Error::Unsupported("manual IPv6 prefix is missing"))?
        .parse()
        .map_err(|_| Error::Unsupported("invalid IPv6 prefix length"))?;
    let router = parts
        .next()
        .ok_or(Error::Unsupported("manual IPv6 router is missing"))?;
    ipv6_manual_set(address, prefix, router)
}

pub fn get() -> Result<WifiStatus> {
    let interface = wifi_interface()?;
    let (ipv4_address, router, hardware_address) = service_details()?;
    let wifi_address = current_wifi_address(&interface)?;
    Ok(WifiStatus {
        power: power_get()?,
        current_network: current_network(&interface)?,
        current_security: current_security(&interface)?,
        signal_strength_dbm: current_signal_strength(&interface)?,
        interface,
        ipv4_address,
        router,
        wifi_address,
        hardware_address,
        known_network_count: known_network_count().unwrap_or(0),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "power" => power_set(next == "on"),
        key if key.starts_with("low-data-mode:") => {
            low_data_mode_set(&key["low-data-mode:".len()..], next == "on")
        }
        key if key.starts_with("auto-join:") => {
            auto_join_set(&key["auto-join:".len()..], next == "on")
        }
        key if key.starts_with("limit-ip-tracking:") => {
            limit_ip_tracking_set(&key["limit-ip-tracking:".len()..], next == "on")
        }
        key if key.starts_with("private-address:") => {
            private_address_mode_set(&key["private-address:".len()..], next)
        }
        "ask-to-join-networks" => ask_join_networks_set(next),
        "auto-hotspot" => auto_hotspot_mode_set(next),
        "require-admin-network-change" => require_admin_network_change_set(next == "on"),
        "require-admin-power-toggle" => require_admin_power_toggle_set(next == "on"),
        "show-legacy-networks" => legacy_networks_set(next == "on"),
        "proxy-auto-discovery" => proxy_auto_discovery_set(next == "on"),
        "proxy-auto-config" => proxy_auto_config_set(next == "on"),
        "proxy-auto-config-url" => proxy_auto_config_url_set(next),
        "proxy-http" => web_proxy_set(next == "on"),
        "proxy-http-server" => web_proxy_server_set(next),
        "proxy-http-port" => web_proxy_port_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid web proxy port"))?,
        ),
        "proxy-https" => secure_web_proxy_set(next == "on"),
        "proxy-https-server" => secure_web_proxy_server_set(next),
        "proxy-https-port" => secure_web_proxy_port_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid secure web proxy port"))?,
        ),
        "proxy-socks" => socks_proxy_set(next == "on"),
        "proxy-socks-server" => socks_proxy_server_set(next),
        "proxy-socks-port" => socks_proxy_port_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid SOCKS proxy port"))?,
        ),
        "dns-servers" => dns_servers_set(&comma_values(next)),
        "search-domains" => search_domains_set(&comma_values(next)),
        "proxy-bypass" => proxy_bypass_domains_set(&comma_values(next)),
        "hardware-config" if next == "automatic" => hardware_automatic_set(),
        "hardware-config" if next == "manual" => hardware_mtu_set(hardware_mtu_get()?),
        "hardware-mtu" if next == "standard" => hardware_mtu_set(1500),
        "hardware-mtu-custom" => hardware_mtu_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid Wi-Fi MTU"))?,
        ),
        "ipv4-config" => ipv4_config_set(next),
        "dhcp-client-id" => dhcp_client_id_set(next),
        "renew-dhcp-lease" => renew_dhcp_lease(),
        "ipv6-config" => ipv6_config_set(next),
        "ipv6-manual" => ipv6_manual_value_set(next),
        "netbios-name" => netbios_name_set(next),
        "workgroup" => workgroup_set(next),
        "wins-servers" => wins_servers_set(&comma_values(next)),
        "wins-reset" => wins_reset(),
        _ => Err(Error::Unsupported("wifi field")),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_service_details, set_profile_bool};

    #[test]
    fn parses_networksetup_service_details() {
        let details = parse_service_details(
            "DHCP Configuration\nIP address: 10.0.0.51\nRouter: 10.0.0.1\nWi-Fi ID: aa:bb:cc:dd:ee:ff\n",
        );
        assert_eq!(details.0.as_deref(), Some("10.0.0.51"));
        assert_eq!(details.1.as_deref(), Some("10.0.0.1"));
        assert_eq!(details.2.as_deref(), Some("aa:bb:cc:dd:ee:ff"));
    }

    #[test]
    fn profile_boolean_uses_absence_for_false() {
        let mut networks = plist::Dictionary::new();
        networks.insert(
            "wifi.network.ssid.Test".into(),
            plist::Value::Dictionary(plist::Dictionary::new()),
        );
        set_profile_bool(&mut networks, "Test", "LowDataMode", true).unwrap();
        assert_eq!(
            networks["wifi.network.ssid.Test"].as_dictionary().unwrap()["LowDataMode"].as_boolean(),
            Some(true)
        );
        set_profile_bool(&mut networks, "Test", "LowDataMode", false).unwrap();
        assert!(networks["wifi.network.ssid.Test"]
            .as_dictionary()
            .unwrap()
            .get("LowDataMode")
            .is_none());
    }
}
