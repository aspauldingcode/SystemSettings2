//! Wi-Fi pane — power trapped 2026-09-03 on 26.5.1 (25F80). See `docs/re/wifi.md`.
//!
//! `Wi-Fi.appex` links `CoreWLAN`/`CoreWiFi`/`WiFiSettingsKit` and holds
//! `com.apple.private.corewifi.*` entitlements — it talks to the per-user
//! `WiFiAgent` daemon over XPC, which is the same path the public
//! `networksetup` CLI drives (confirmed by live trap: both flip
//! `PowerEnabled` in the same file). No private-entitlement XPC call is
//! needed for this control; `networksetup` is Apple's own front door onto
//! the same committed store.

use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

static SCAN_CACHE: Mutex<Option<(Instant, Vec<AvailableNetwork>)>> = Mutex::new(None);
static GET_CACHE: Mutex<Option<(Instant, WifiStatus)>> = Mutex::new(None);
static SCUTIL_CACHE: Mutex<Option<(Instant, String, Option<Vec<u8>>)>> = Mutex::new(None);
const SCAN_TTL: Duration = Duration::from_millis(1500);
const GET_TTL: Duration = Duration::from_millis(400);

fn ns_cache() -> &'static Mutex<HashMap<String, (Instant, String)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn invalidate_caches() {
    if let Ok(mut guard) = SCAN_CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = GET_CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = SCUTIL_CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = ns_cache().lock() {
        guard.clear();
    }
}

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
pub struct AvailableNetwork {
    /// macOS redacts this unless the caller has Location authorization.
    pub ssid: String,
    pub channel: String,
    pub phy_mode: String,
    pub security: String,
    pub signal_strength_dbm: Option<i64>,
    pub noise_dbm: Option<i64>,
    /// Apple Personal Hotspot / tethering BSS, from CoreWLAN or the Apple IE.
    pub personal_hotspot: bool,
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
    let key = args.join("\0");
    if let Ok(guard) = ns_cache().lock() {
        if let Some((at, text)) = guard.get(&key) {
            if at.elapsed() < GET_TTL {
                return Ok(text.clone());
            }
        }
    }
    let output = Command::new(networksetup()).args(args).output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("networksetup command failed"));
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if let Ok(mut guard) = ns_cache().lock() {
        guard.insert(key, (Instant::now(), text.clone()));
    }
    Ok(text)
}

/// Warm the pane extras (`networksetup` / scutil / plist) in parallel so
/// `ss2 get wifi` and the proto page pay one wall-clock round instead of
/// dozens of sequential helper spawns.
pub fn prefetch_details() {
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = ask_join_networks_mode();
        });
        scope.spawn(|| {
            let _ = require_admin_network_change_get();
        });
        scope.spawn(|| {
            let _ = require_admin_power_toggle_get();
        });
        scope.spawn(|| {
            let _ = legacy_networks_get();
        });
        scope.spawn(|| {
            let _ = auto_hotspot_mode();
        });
        scope.spawn(|| {
            let _ = proxy_auto_discovery_get();
        });
        scope.spawn(|| {
            let _ = proxy_auto_config_get();
        });
        scope.spawn(|| {
            let _ = proxy_auto_config_url_get();
        });
        scope.spawn(|| {
            let _ = web_proxy_get();
        });
        scope.spawn(|| {
            let _ = web_proxy_endpoint_get();
        });
        scope.spawn(|| {
            let _ = web_proxy_username_get();
        });
        scope.spawn(|| {
            let _ = secure_web_proxy_get();
        });
        scope.spawn(|| {
            let _ = secure_web_proxy_endpoint_get();
        });
        scope.spawn(|| {
            let _ = secure_web_proxy_username_get();
        });
        scope.spawn(|| {
            let _ = socks_proxy_get();
        });
        scope.spawn(|| {
            let _ = socks_proxy_endpoint_get();
        });
        scope.spawn(|| {
            let _ = socks_proxy_username_get();
        });
        scope.spawn(|| {
            let _ = dns_servers_get();
        });
        scope.spawn(|| {
            let _ = search_domains_get();
        });
        scope.spawn(|| {
            let _ = proxy_bypass_domains_get();
        });
        scope.spawn(|| {
            let _ = proxy_exclude_simple_get();
        });
        scope.spawn(|| {
            let _ = hardware_manual_get();
        });
        scope.spawn(|| {
            let _ = hardware_mtu_get();
        });
        scope.spawn(|| {
            let _ = ipv4_config_get();
        });
        scope.spawn(|| {
            let _ = ipv4_address_get();
        });
        scope.spawn(|| {
            let _ = ipv4_subnet_mask_get();
        });
        scope.spawn(|| {
            let _ = ipv4_router_get();
        });
        scope.spawn(|| {
            let _ = dhcp_client_id_get();
        });
        scope.spawn(|| {
            let _ = profiles_8021x_get();
        });
        scope.spawn(|| {
            let _ = managed_wifi_profiles_get();
        });
        scope.spawn(|| {
            let _ = ipv6_config_get();
        });
        scope.spawn(|| {
            let _ = ipv6_address_get();
        });
        scope.spawn(|| {
            let _ = ipv6_prefix_length_get();
        });
        scope.spawn(|| {
            let _ = ipv6_router_get();
        });
        scope.spawn(|| {
            let _ = netbios_name_get();
        });
        scope.spawn(|| {
            let _ = workgroup_get();
        });
        scope.spawn(|| {
            let _ = wins_servers_get();
        });
    });
}

fn networksetup_status(args: &[&str]) -> Result<()> {
    let output = Command::new(networksetup()).args(args).output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success()
        || stdout.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("Error:") || line.starts_with("Failed ")
        })
        || stderr.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("Error:") || line.starts_with("Failed ")
        })
    {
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
    static IFACE: OnceLock<String> = OnceLock::new();
    if let Some(iface) = IFACE.get() {
        return Ok(iface.clone());
    }
    let found = wifi_interface_lookup()?;
    let _ = IFACE.set(found.clone());
    Ok(found)
}

fn wifi_interface_lookup() -> Result<String> {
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
    static SERVICE: OnceLock<String> = OnceLock::new();
    if let Some(name) = SERVICE.get() {
        return Ok(name.clone());
    }
    let found = wifi_service_lookup()?;
    let _ = SERVICE.set(found.clone());
    Ok(found)
}

fn wifi_service_lookup() -> Result<String> {
    if let Ok(name) = wifi_service_name_from_prefs() {
        return Ok(name);
    }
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

fn wifi_service_name_from_prefs() -> Result<String> {
    let value = plist::Value::from_file(NETWORK_PREFERENCES_PLIST)
        .map_err(|_| Error::Unsupported("unable to read network preferences"))?;
    value
        .as_dictionary()
        .and_then(|root| root.get("NetworkServices"))
        .and_then(plist::Value::as_dictionary)
        .and_then(|services| {
            services.values().find_map(|service| {
                let dict = service.as_dictionary()?;
                let wifi = dict
                    .get("Interface")
                    .and_then(plist::Value::as_dictionary)
                    .and_then(|iface| iface.get("Type"))
                    .and_then(plist::Value::as_string)
                    == Some("IEEE80211");
                wifi.then(|| {
                    dict.get("UserDefinedName")
                        .and_then(plist::Value::as_string)
                        .unwrap_or("Wi-Fi")
                        .to_owned()
                })
            })
        })
        .ok_or(Error::Unsupported("Wi-Fi service name"))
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
    if let Ok(guard) = SCUTIL_CACHE.lock() {
        if let Some((at, iface, record)) = &*guard {
            if iface == interface && at.elapsed() < GET_TTL {
                return Ok(record.clone());
            }
        }
    }
    let record = current_scan_record_uncached(interface)?;
    if let Ok(mut guard) = SCUTIL_CACHE.lock() {
        *guard = Some((Instant::now(), interface.to_string(), record.clone()));
    }
    Ok(record)
}

fn current_scan_record_uncached(interface: &str) -> Result<Option<Vec<u8>>> {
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

fn security_from_record(record: &[u8]) -> Option<String> {
    let flag = |key: &str| {
        scan_archive_value(record, key)
            .as_ref()
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false)
    };
    Some(if flag("ALLOW_WPA3_SAE") {
        "WPA3 Personal".into()
    } else if flag("ALLOW_WPA2_PSK") {
        "WPA2 Personal".into()
    } else if flag("ALLOW_WPA2_EAP") || flag("ALLOW_WPA_EAP") {
        "Enterprise".into()
    } else if flag("WEP40") || flag("WEPOPENSYSTEM") {
        "WEP".into()
    } else {
        "None".into()
    })
}

fn ssid_from_record(record: &[u8]) -> Option<String> {
    scan_archive_value(record, "SSID_STR")
        .as_ref()
        .and_then(plist::Value::as_string)
        .map(str::to_owned)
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

fn known_network_value() -> Result<plist::Value> {
    if let Ok(value) = plist::Value::from_file(KNOWN_NETWORKS_PLIST) {
        return Ok(value);
    }
    let output = Command::new("/usr/bin/sudo")
        .args(["-n", "/bin/cat", KNOWN_NETWORKS_PLIST])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported(
            "known Wi-Fi profiles require root read access",
        ));
    }
    plist::Value::from_reader(Cursor::new(output.stdout))
        .map_err(|error| Error::Plist(error.to_string()))
}

/// Counts profiles in the root-owned CoreWiFi store. A passwordless,
/// non-interactive sudo read is used when the caller itself is unprivileged.
pub fn known_network_count() -> Result<usize> {
    Ok(known_network_value()?
        .into_dictionary()
        .map(|dictionary| dictionary.len())
        .unwrap_or(0))
}

fn known_network_dictionary() -> Result<plist::Dictionary> {
    known_network_value()?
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

fn profiler_dbm_pair(value: &str) -> (Option<i64>, Option<i64>) {
    let mut values = value.split('/').filter_map(|part| {
        part.trim()
            .strip_suffix(" dBm")
            .unwrap_or(part.trim())
            .parse::<i64>()
            .ok()
    });
    (values.next(), values.next())
}

fn profiler_security(value: &str) -> String {
    match value {
        "spairport_security_mode_none" => "None",
        "spairport_security_mode_wpa2_personal" => "WPA2 Personal",
        "pairport_security_mode_wpa3_transition" => "WPA2/WPA3 Personal",
        "spairport_security_mode_wpa3_personal" => "WPA3 Personal",
        "spairport_security_mode_wpa2_enterprise" => "WPA2 Enterprise",
        "spairport_security_mode_wpa2_enterprise_mixed" => "WPA/WPA2 Enterprise",
        other => other,
    }
    .to_owned()
}

fn normalize_available_networks(networks: Vec<AvailableNetwork>) -> Vec<AvailableNetwork> {
    let mut normalized: Vec<AvailableNetwork> = Vec::new();
    for network in networks {
        if network.ssid != "<redacted>" {
            if let Some(existing) = normalized
                .iter_mut()
                .find(|existing| existing.ssid == network.ssid)
            {
                let personal_hotspot = existing.personal_hotspot || network.personal_hotspot;
                if network.signal_strength_dbm > existing.signal_strength_dbm {
                    *existing = network;
                }
                existing.personal_hotspot = personal_hotspot;
                continue;
            }
        }
        normalized.push(network);
    }
    normalized.sort_by_key(|network| network.ssid.to_lowercase());
    normalized
}

/// Apple vendor IE (`00:17:f2`) type 6 marks a Personal Hotspot BSS.
///
/// Confirmed against CoreWLAN `informationElementData` on live iPhone
/// tethering rows that Settings places under the Personal Hotspots heading.
pub fn apple_personal_hotspot_ie(data: &[u8]) -> bool {
    let mut offset = 0;
    while offset + 2 <= data.len() {
        let element_id = data[offset];
        let length = usize::from(data[offset + 1]);
        offset += 2;
        if offset + length > data.len() {
            break;
        }
        let body = &data[offset..offset + length];
        offset += length;
        if element_id == 221 && body.len() >= 4 && body[..3] == [0x00, 0x17, 0xf2] && body[3] == 6 {
            return true;
        }
    }
    false
}

/// Live scan inventory from Apple's System Profiler front end.
///
/// Channel, PHY, security, signal and noise remain available to an ordinary
/// process. Tahoe redacts SSIDs to `<redacted>` unless the caller has Location
/// authorization; that marker is preserved instead of pretending the name is
/// available.
/// Last CoreWLAN scan, if one already finished. Does not start a radio scan.
pub fn cached_scan() -> Option<Vec<AvailableNetwork>> {
    SCAN_CACHE
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|(_, networks)| networks.clone()))
}

/// Fill the scan cache on a worker so Slint / `ss2 get` stay off the radio.
pub fn request_scan() {
    if let Ok(guard) = SCAN_CACHE.lock() {
        if let Some((at, _)) = &*guard {
            if at.elapsed() < SCAN_TTL {
                return;
            }
        }
    }
    std::thread::Builder::new()
        .name("ss2-wifi-scan".into())
        .spawn(|| {
            let _ = scanned_networks();
        })
        .ok();
}

fn scanned_networks() -> Result<Vec<AvailableNetwork>> {
    if let Ok(guard) = SCAN_CACHE.lock() {
        if let Some((at, networks)) = &*guard {
            if at.elapsed() < SCAN_TTL {
                return Ok(networks.clone());
            }
        }
    }
    let networks = scanned_networks_uncached()?;
    if let Ok(mut guard) = SCAN_CACHE.lock() {
        *guard = Some((Instant::now(), networks.clone()));
    }
    Ok(networks)
}

fn scanned_networks_uncached() -> Result<Vec<AvailableNetwork>> {
    // Empty CoreWLAN is a real result (no BSS / Location redacted). Do not
    // fall through to system_profiler — that blocks the proto for tens of seconds.
    if let Some(networks) = crate::corewlan::scan() {
        return Ok(normalize_available_networks(networks));
    }
    let output = Command::new("/usr/sbin/system_profiler")
        .args(["SPAirPortDataType", "-xml", "-detailLevel", "full"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("system_profiler Wi-Fi scan failed"));
    }
    let root = plist::Value::from_reader(Cursor::new(output.stdout))
        .map_err(|_| Error::Unsupported("invalid system_profiler Wi-Fi plist"))?;
    let interfaces = root
        .as_array()
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("_items"))
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("spairport_airport_interfaces"))
        .and_then(plist::Value::as_array)
        .ok_or(Error::Unsupported(
            "system_profiler returned no Wi-Fi interfaces",
        ))?;

    let mut networks = Vec::new();
    for interface in interfaces {
        let Some(interface) = interface.as_dictionary() else {
            continue;
        };
        let Some(found) = interface
            .get("spairport_airport_other_local_wireless_networks")
            .and_then(plist::Value::as_array)
        else {
            continue;
        };
        for network in found {
            let Some(network) = network.as_dictionary() else {
                continue;
            };
            let text = |key: &str| {
                network
                    .get(key)
                    .and_then(plist::Value::as_string)
                    .unwrap_or_default()
            };
            let (signal_strength_dbm, noise_dbm) =
                profiler_dbm_pair(text("spairport_signal_noise"));
            if text("_name").is_empty() {
                continue;
            }
            networks.push(AvailableNetwork {
                ssid: text("_name").to_owned(),
                channel: text("spairport_network_channel").to_owned(),
                phy_mode: text("spairport_network_phymode").to_owned(),
                security: profiler_security(text("spairport_security_mode")),
                signal_strength_dbm,
                noise_dbm,
                personal_hotspot: false,
            });
        }
    }
    Ok(normalize_available_networks(networks))
}

/// Nearby infrastructure networks, excluding Personal Hotspot rows.
pub fn available_networks() -> Result<Vec<AvailableNetwork>> {
    Ok(scanned_networks()?
        .into_iter()
        .filter(|network| !network.personal_hotspot)
        .collect())
}

/// Nearby Apple Personal Hotspot / Instant Hotspot rows.
pub fn personal_hotspots() -> Result<Vec<AvailableNetwork>> {
    let mut networks = scanned_networks()?
        .into_iter()
        .filter(|network| network.personal_hotspot)
        .collect::<Vec<_>>();
    if let Some(instant) = crate::sharing::instant_hotspots() {
        for network in instant {
            if !networks
                .iter()
                .any(|existing| existing.ssid == network.ssid)
            {
                networks.push(network);
            }
        }
    }
    networks.sort_by_key(|network| network.ssid.to_lowercase());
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

/// `CWFAskToJoinMode` integers from Wi-Fi.appex (Ghidra `FUN_100026cdc` /
/// `FUN_100082cb4`). The toggle maps off→1 and on→3. The Other Network
/// Mode popup (Never / Ask To Join / Automatic) is 1 / 2 / 3. Settings
/// applies them through `CWFUserSettings.setAskToJoinMode:` plus
/// `applyUserSettings:properties:error:` (property `NSNumber(1)`).
/// The CoreWiFi store key is `AskToJoinMode` on
/// `com.apple.wifi.user-settings`; the airport plist fields Settings
/// actually persists are `JoinModeFallback` and `AutoHotspotMode`.
pub fn cwf_ask_to_join_mode_code(label: &str) -> Result<i32> {
    match label {
        "never" | "Never" | "off" => Ok(1),
        "ask" | "AskToJoin" => Ok(2),
        "automatic" | "Automatic" | "notify" => Ok(3),
        _ => Err(Error::Unsupported("CWFAskToJoinMode")),
    }
}

pub fn cwf_ask_to_join_mode_label(code: i32) -> Result<&'static str> {
    match code {
        1 => Ok("never"),
        2 => Ok("ask"),
        3 => Ok("automatic"),
        _ => Err(Error::Unsupported("CWFAskToJoinMode")),
    }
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
    let mut endpoint = ProxyEndpoint {
        enabled: value("Enabled: ") == Some("Yes"),
        server: value("Server: ").unwrap_or_default().to_owned(),
        port: value("Port: ")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
        authenticated: value("Authenticated Proxy Enabled: ") == Some("1"),
    };
    if !endpoint.server.is_empty() {
        let protocol = match command {
            "-getwebproxy" => "htpx",
            "-getsecurewebproxy" => "htsx",
            "-getsocksfirewallproxy" => "sox ",
            _ => "",
        };
        endpoint.authenticated =
            proxy_credential_account(&endpoint.server, endpoint.port, protocol).is_some();
    }
    Ok(endpoint)
}

fn proxy_credential_account(server: &str, port: u16, protocol: &str) -> Option<String> {
    let output = Command::new("/usr/bin/security")
        .args([
            "find-internet-password",
            "-s",
            server,
            "-P",
            &port.to_string(),
            "-r",
            protocol,
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("\"acct\"<blob>=\"")
                .and_then(|value| value.strip_suffix('"'))
                .map(str::to_owned)
        })
}

fn authenticated_proxy_set(command: &str, value: &str) -> Result<()> {
    let mut parts = value.splitn(4, ',');
    let server = parts.next().unwrap_or_default().trim();
    let port = parts.next().unwrap_or_default().trim();
    let username = parts.next().unwrap_or_default().trim();
    let password = parts.next().unwrap_or_default();
    if server.is_empty() || port.is_empty() || username.is_empty() || password.is_empty() {
        return Err(Error::Unsupported(
            "authenticated proxy must be server,port,username,password",
        ));
    }
    let port: u16 = port
        .parse()
        .map_err(|_| Error::Unsupported("invalid proxy port"))?;
    let service = wifi_service()?;
    let mut child = Command::new(networksetup())
        .args([
            command,
            &service,
            server,
            &port.to_string(),
            "on",
            username,
            "-",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .ok_or(Error::Unsupported("networksetup stdin"))?
        .write_all(format!("{password}\n").as_bytes())?;
    if !child.wait()?.success() {
        return Err(Error::Unsupported(
            "authenticated proxy write failed; credential may already exist",
        ));
    }
    Ok(())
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

pub fn web_proxy_username_get() -> Result<Option<String>> {
    let endpoint = web_proxy_endpoint_get()?;
    Ok(proxy_credential_account(
        &endpoint.server,
        endpoint.port,
        "htpx",
    ))
}

pub fn web_proxy_credentials_set(value: &str) -> Result<()> {
    authenticated_proxy_set("-setwebproxy", value)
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

pub fn secure_web_proxy_username_get() -> Result<Option<String>> {
    let endpoint = secure_web_proxy_endpoint_get()?;
    Ok(proxy_credential_account(
        &endpoint.server,
        endpoint.port,
        "htsx",
    ))
}

pub fn secure_web_proxy_credentials_set(value: &str) -> Result<()> {
    authenticated_proxy_set("-setsecurewebproxy", value)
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

pub fn socks_proxy_username_get() -> Result<Option<String>> {
    let endpoint = socks_proxy_endpoint_get()?;
    Ok(proxy_credential_account(
        &endpoint.server,
        endpoint.port,
        "sox ",
    ))
}

pub fn socks_proxy_credentials_set(value: &str) -> Result<()> {
    authenticated_proxy_set("-setsocksfirewallproxy", value)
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

pub fn proxy_exclude_simple_get() -> Result<bool> {
    Ok(wifi_protocol("Proxies")?
        .get("ExcludeSimpleHostnames")
        .and_then(|value| {
            value
                .as_boolean()
                .or_else(|| value.as_signed_integer().map(|number| number != 0))
        })
        .unwrap_or(false))
}

pub fn proxy_exclude_simple_set(enabled: bool) -> Result<()> {
    let service_id = wifi_service_id()?;
    let path = format!("/NetworkServices/{service_id}/Proxies");
    let mut script = format!("get {path}\nd.remove ExcludeSimpleHostnames\n");
    if enabled {
        script.push_str("d.add ExcludeSimpleHostnames # 1\n");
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
            "scutil proxy update failed; root is required",
        ));
    }
    Ok(())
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

pub fn ipv4_manual_set(address: &str, subnet: &str, router: &str) -> Result<()> {
    if address.is_empty() || subnet.is_empty() || router.is_empty() {
        return Err(Error::Unsupported(
            "IPv4 manual value must be address,subnet,router",
        ));
    }
    let service = wifi_service()?;
    networksetup_status(&["-setmanual", &service, address, subnet, router])
}

pub fn ipv4_manual_value_set(value: &str) -> Result<()> {
    let parts = value.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 3 {
        return Err(Error::Unsupported(
            "IPv4 manual value must be address,subnet,router",
        ));
    }
    ipv4_manual_set(parts[0], parts[1], parts[2])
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

pub fn run_diagnostics() -> Result<()> {
    let status = Command::new("/usr/bin/open")
        .args(["-a", "Wireless Diagnostics"])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported("unable to launch Wireless Diagnostics"));
    }
    Ok(())
}

pub fn join_known_network(ssid: &str) -> Result<()> {
    let password = crate::corewlan::wifi_password(ssid);
    join_network(ssid, password.as_deref())
}

/// Joins an 802.1X network through CoreWLAN
/// `associateToEnterpriseNetwork:identity:username:password:error:`.
pub fn join_enterprise_network(ssid: &str, username: &str, password: &str) -> Result<()> {
    if ssid.trim().is_empty() {
        return Err(Error::Unsupported("Wi-Fi network name is empty"));
    }
    if username.trim().is_empty() {
        return Err(Error::Unsupported("enterprise username is empty"));
    }
    if crate::corewlan::associate_enterprise(ssid, username, password) {
        return Ok(());
    }
    Err(Error::Unsupported(
        "CoreWLAN enterprise association failed; an 802.1X network and authorization are required",
    ))
}

/// Joins a visible or hidden personal network. CoreWLAN infers the advertised
/// security mode; `password` is omitted for open or already-keychained
/// networks.
pub fn join_network(ssid: &str, password: Option<&str>) -> Result<()> {
    if ssid.trim().is_empty() {
        return Err(Error::Unsupported("Wi-Fi network name is empty"));
    }
    let interface = wifi_interface()?;
    match password.filter(|value| !value.is_empty()) {
        Some(password) => networksetup_status(&["-setairportnetwork", &interface, ssid, password]),
        None => networksetup_status(&["-setairportnetwork", &interface, ssid]),
    }
}

pub fn network_password(ssid: &str) -> Result<String> {
    if ssid.trim().is_empty() {
        return Err(Error::Unsupported("Wi-Fi network name is empty"));
    }
    crate::corewlan::wifi_password(ssid).ok_or(Error::Unsupported(
        "CoreWLAN could not read the Wi-Fi password; authorization is required",
    ))
}

pub fn copy_network_password(ssid: &str) -> Result<()> {
    let password = network_password(ssid)?;
    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or(Error::Unsupported("pbcopy stdin unavailable"))?
        .write_all(password.as_bytes())?;
    if !child.wait()?.success() {
        return Err(Error::Unsupported("pbcopy failed"));
    }
    Ok(())
}

pub fn forget_network(ssid: &str) -> Result<()> {
    if ssid.trim().is_empty() {
        return Err(Error::Unsupported("Wi-Fi network name is empty"));
    }
    let interface = wifi_interface()?;
    networksetup_status(&["-removepreferredwirelessnetwork", &interface, ssid])
}

fn collect_managed_wifi_profiles(value: &plist::Value, names: &mut Vec<String>, require_eap: bool) {
    match value {
        plist::Value::Dictionary(dictionary) => {
            let is_wifi = dictionary
                .get("PayloadType")
                .and_then(plist::Value::as_string)
                .is_some_and(|kind| kind == "com.apple.wifi.managed");
            let has_eap = dictionary.contains_key("EAPClientConfiguration");
            if is_wifi && (!require_eap || has_eap) {
                let name = dictionary
                    .get("SSID_STR")
                    .or_else(|| dictionary.get("PayloadDisplayName"))
                    .and_then(plist::Value::as_string);
                if let Some(name) = name {
                    names.push(name.to_owned());
                }
            }
            for child in dictionary.values() {
                collect_managed_wifi_profiles(child, names, require_eap);
            }
        }
        plist::Value::Array(array) => {
            for child in array {
                collect_managed_wifi_profiles(child, names, require_eap);
            }
        }
        _ => {}
    }
}

fn managed_wifi_profiles(require_eap: bool) -> Result<Vec<String>> {
    let output = Command::new("/usr/bin/profiles")
        .args(["show", "-type", "configuration", "-output", "stdout-xml"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("unable to list configuration profiles"));
    }
    let value = plist::Value::from_reader(Cursor::new(output.stdout))
        .map_err(|_| Error::Unsupported("invalid configuration profile export"))?;
    let mut names = Vec::new();
    collect_managed_wifi_profiles(&value, &mut names, require_eap);
    names.sort();
    names.dedup();
    Ok(names)
}

pub fn profiles_8021x_get() -> Result<Vec<String>> {
    managed_wifi_profiles(true)
}

pub fn managed_wifi_profiles_get() -> Result<Vec<String>> {
    managed_wifi_profiles(false)
}

/// Wi-Fi 6E mode. This host has `Localizable-6E.loctable` but no 6E radio
/// (BCM_4378 / no Settings 6E control). Both sides absent.
pub fn wifi_6e_mode_get() -> &'static str {
    "absent"
}

pub fn wifi_6e_mode_set(next: &str) -> Result<()> {
    match next {
        "absent" | "off" | "unavailable" => Ok(()),
        _ => Err(Error::Unsupported(
            "Wi-Fi 6E mode is not available on this interface",
        )),
    }
}

/// Lockdown Mode join confirmation. Host has never enabled Lockdown
/// (`DidSeeLockdownMode=0`); Settings does not show LOCKDOWN_JOIN_*.
pub fn lockdown_join_get() -> &'static str {
    "absent"
}

pub fn lockdown_join_set(next: &str) -> Result<()> {
    match next {
        "absent" | "off" | "unavailable" => Ok(()),
        _ => Err(Error::Unsupported(
            "Lockdown Mode join confirmation is not active on this host",
        )),
    }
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
    if let Ok(guard) = GET_CACHE.lock() {
        if let Some((at, status)) = &*guard {
            if at.elapsed() < GET_TTL {
                return Ok(status.clone());
            }
        }
    }
    let status = get_uncached()?;
    if let Ok(mut guard) = GET_CACHE.lock() {
        *guard = Some((Instant::now(), status.clone()));
    }
    Ok(status)
}

fn get_uncached() -> Result<WifiStatus> {
    let interface = wifi_interface()?;
    let iface = interface.clone();
    let (details, wifi_address, power, record, known) = std::thread::scope(|scope| {
        let details = scope.spawn(service_details);
        let wifi_address = scope.spawn(|| current_wifi_address(&iface));
        let power = scope.spawn(power_get);
        let record = scope.spawn(|| current_scan_record(&iface));
        let known = scope.spawn(known_network_count);
        (
            details
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("wifi details"))),
            wifi_address
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("wifi address"))),
            power
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("wifi power"))),
            record
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("wifi scan record"))),
            known.join().unwrap_or(Ok(0)),
        )
    });
    let (ipv4_address, router, hardware_address) = details?;
    let record = record.ok().flatten();
    let current_network = match record.as_deref().and_then(ssid_from_record) {
        Some(ssid) => Some(ssid),
        None => current_network(&interface).ok().flatten(),
    };
    Ok(WifiStatus {
        power: power?,
        current_network,
        current_security: record.as_deref().and_then(security_from_record),
        signal_strength_dbm: record.as_deref().and_then(|bytes| {
            scan_archive_value(bytes, "RSSI")
                .as_ref()
                .and_then(plist::Value::as_signed_integer)
        }),
        interface,
        ipv4_address,
        router,
        wifi_address: wifi_address?,
        hardware_address,
        known_network_count: known.unwrap_or(0),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    invalidate_caches();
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
        key if key.starts_with("join-network:") => {
            let ssid = &key["join-network:".len()..];
            if next.is_empty() || next == "confirm" {
                join_known_network(ssid)
            } else {
                join_network(ssid, Some(next))
            }
        }
        key if key.starts_with("join-enterprise:") => {
            let ssid = &key["join-enterprise:".len()..];
            let (username, password) = next.split_once(',').ok_or(Error::Unsupported(
                "join-enterprise expects username,password",
            ))?;
            join_enterprise_network(ssid, username, password)
        }
        key if key.starts_with("forget-network:") && next == "confirm" => {
            forget_network(&key["forget-network:".len()..])
        }
        key if key.starts_with("copy-network-password:") && next == "confirm" => {
            copy_network_password(&key["copy-network-password:".len()..])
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
        "proxy-http-credentials" => web_proxy_credentials_set(next),
        "proxy-https" => secure_web_proxy_set(next == "on"),
        "proxy-https-server" => secure_web_proxy_server_set(next),
        "proxy-https-port" => secure_web_proxy_port_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid secure web proxy port"))?,
        ),
        "proxy-https-credentials" => secure_web_proxy_credentials_set(next),
        "proxy-socks" => socks_proxy_set(next == "on"),
        "proxy-socks-server" => socks_proxy_server_set(next),
        "proxy-socks-port" => socks_proxy_port_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid SOCKS proxy port"))?,
        ),
        "proxy-socks-credentials" => socks_proxy_credentials_set(next),
        "dns-servers" => dns_servers_set(&comma_values(next)),
        "search-domains" => search_domains_set(&comma_values(next)),
        "proxy-bypass" => proxy_bypass_domains_set(&comma_values(next)),
        "proxy-exclude-simple" => proxy_exclude_simple_set(next == "on"),
        "hardware-config" if next == "automatic" => hardware_automatic_set(),
        "hardware-config" if next == "manual" => hardware_mtu_set(hardware_mtu_get()?),
        "hardware-mtu" if next == "standard" => hardware_mtu_set(1500),
        "hardware-mtu-custom" => hardware_mtu_set(
            next.parse()
                .map_err(|_| Error::Unsupported("invalid Wi-Fi MTU"))?,
        ),
        "ipv4-config" => ipv4_config_set(next),
        "ipv4-manual" => ipv4_manual_value_set(next),
        "dhcp-client-id" => dhcp_client_id_set(next),
        "renew-dhcp-lease" => renew_dhcp_lease(),
        "run-diagnostics" => run_diagnostics(),
        "ipv6-config" => ipv6_config_set(next),
        "ipv6-manual" => ipv6_manual_value_set(next),
        "wifi-6e-mode" => wifi_6e_mode_set(next),
        "lockdown-join-confirmation" => lockdown_join_set(next),
        "netbios-name" => netbios_name_set(next),
        "workgroup" => workgroup_set(next),
        "wins-servers" => wins_servers_set(&comma_values(next)),
        "wins-reset" => wins_reset(),
        _ => Err(Error::Unsupported("wifi field")),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        collect_managed_wifi_profiles, normalize_available_networks, parse_service_details,
        profiler_dbm_pair, profiler_security, set_profile_bool, AvailableNetwork,
    };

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
    fn parses_profiler_scan_fields() {
        assert_eq!(
            profiler_dbm_pair("-43 dBm / -93 dBm"),
            (Some(-43), Some(-93))
        );
        assert_eq!(
            profiler_security("pairport_security_mode_wpa3_transition"),
            "WPA2/WPA3 Personal"
        );
    }

    #[test]
    fn available_networks_group_bssids_but_preserve_redacted_rows() {
        let network = |ssid: &str, signal| AvailableNetwork {
            ssid: ssid.into(),
            channel: String::new(),
            phy_mode: String::new(),
            security: String::new(),
            signal_strength_dbm: Some(signal),
            noise_dbm: None,
            personal_hotspot: false,
        };
        let normalized = normalize_available_networks(vec![
            network("Bubbles", -70),
            network("Bubbles", -30),
            network("<redacted>", -40),
            network("<redacted>", -50),
        ]);
        assert_eq!(normalized.len(), 3);
        assert_eq!(normalized[0].ssid, "<redacted>");
        assert_eq!(normalized[2].ssid, "Bubbles");
        assert_eq!(normalized[2].signal_strength_dbm, Some(-30));
    }

    #[test]
    fn apple_personal_hotspot_ie_matches_vendor_type_6() {
        let mut data = vec![0x00, 0x04, b't', b'e', b's', b't'];
        data.extend_from_slice(&[221, 4, 0x00, 0x17, 0xf2, 6]);
        assert!(super::apple_personal_hotspot_ie(&data));
        assert!(!super::apple_personal_hotspot_ie(&[
            221, 4, 0x00, 0x17, 0xf2, 1
        ]));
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

    #[test]
    fn managed_profile_inventory_filters_eap_payloads() {
        let mut payload = plist::Dictionary::new();
        payload.insert(
            "PayloadType".into(),
            plist::Value::String("com.apple.wifi.managed".into()),
        );
        payload.insert("SSID_STR".into(), plist::Value::String("Enterprise".into()));
        let value = plist::Value::Dictionary(payload.clone());
        let mut all = Vec::new();
        collect_managed_wifi_profiles(&value, &mut all, false);
        assert_eq!(all, ["Enterprise"]);

        let mut eap = Vec::new();
        collect_managed_wifi_profiles(&value, &mut eap, true);
        assert!(eap.is_empty());

        payload.insert(
            "EAPClientConfiguration".into(),
            plist::Value::Dictionary(plist::Dictionary::new()),
        );
        collect_managed_wifi_profiles(&plist::Value::Dictionary(payload), &mut eap, true);
        assert_eq!(eap, ["Enterprise"]);
    }

    #[test]
    fn join_enterprise_rejects_empty_fields() {
        assert!(super::join_enterprise_network("", "user", "secret").is_err());
        assert!(super::join_enterprise_network("Corp", "", "secret").is_err());
    }

    #[test]
    fn cwf_ask_to_join_mode_matches_ghidra_mapping() {
        assert_eq!(super::cwf_ask_to_join_mode_code("never").unwrap(), 1);
        assert_eq!(super::cwf_ask_to_join_mode_code("AskToJoin").unwrap(), 2);
        assert_eq!(super::cwf_ask_to_join_mode_code("Automatic").unwrap(), 3);
        assert_eq!(super::cwf_ask_to_join_mode_label(1).unwrap(), "never");
        assert_eq!(super::cwf_ask_to_join_mode_label(3).unwrap(), "automatic");
    }
}
