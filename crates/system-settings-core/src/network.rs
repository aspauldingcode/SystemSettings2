//! Network pane — live service/interface/firewall state.
//!
//! The Tahoe Network appex is a SystemConfiguration client. The product
//! crate uses Apple's stable command front doors to the same stores so it
//! remains pure Rust and does not compile C/Objective-C/Swift.

use std::process::Command;

use crate::{Error, Result};

const NETWORKSETUP: &str = "/usr/sbin/networksetup";
const SCUTIL: &str = "/usr/sbin/scutil";
const ROUTE: &str = "/sbin/route";
const FIREWALL: &str = "/usr/libexec/ApplicationFirewall/socketfilterfw";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkService {
    pub name: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirewallApp {
    pub path: String,
    pub incoming_allowed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkStatus {
    pub services: Vec<NetworkService>,
    pub active_interface: Option<String>,
    pub ipv4_address: Option<String>,
    pub default_gateway: Option<String>,
    pub firewall_enabled: bool,
    pub firewall_stealth: bool,
    pub firewall_block_all: bool,
    pub firewall_allow_signed: bool,
    pub firewall_allow_signed_app: bool,
    pub firewall_apps: Vec<FirewallApp>,
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(Error::Unsupported("network command failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn services() -> Result<Vec<NetworkService>> {
    let text = output(NETWORKSETUP, &["-listallnetworkservices"])?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with("An asterisk"))
        .map(|line| NetworkService {
            enabled: !line.starts_with('*'),
            name: line.trim_start_matches('*').trim().to_string(),
        })
        .collect())
}

fn active_ipv4() -> Result<(Option<String>, Option<String>)> {
    let text = output(SCUTIL, &["--nwi"])?;
    let mut interface = None;
    let mut address = None;
    let mut in_ipv4 = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "IPv4 network interface information" {
            in_ipv4 = true;
            continue;
        }
        if trimmed == "IPv6 network interface information" {
            break;
        }
        if !in_ipv4 {
            continue;
        }
        if interface.is_none() {
            if let Some((name, _)) = trimmed.split_once(" : flags") {
                interface = Some(name.trim().to_string());
            }
        }
        if address.is_none() {
            if let Some(value) = trimmed.strip_prefix("address") {
                if let Some((_, value)) = value.split_once(':') {
                    address = Some(value.trim().to_string());
                }
            }
        }
    }
    Ok((interface, address))
}

fn default_gateway() -> Result<Option<String>> {
    let text = output(ROUTE, &["-n", "get", "default"])?;
    Ok(text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("gateway:")
            .map(|value| value.trim().to_string())
    }))
}

fn firewall_flag(arg: &str, enabled_word: &str) -> Result<bool> {
    let text = output(FIREWALL, &[arg])?;
    Ok(text.to_ascii_lowercase().contains(enabled_word))
}

pub fn firewall_enabled() -> Result<bool> {
    firewall_flag("--getglobalstate", "enabled")
}

/// `--getstealthmode` prints "Firewall stealth mode is on" / "… is off", not
/// the "enabled"/"disabled" wording the global and block-all flags use.
fn parse_stealth(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    lower.ends_with(" is on") || lower.ends_with(": on")
}

pub fn firewall_stealth() -> Result<bool> {
    Ok(parse_stealth(&output(FIREWALL, &["--getstealthmode"])?))
}

/// `--getblockall` prints "Firewall has block all state set to disabled." when
/// off and "Firewall is blocking all non-essential incoming connections." when
/// on, so the global-state "enabled" test does not work here.
fn parse_block_all(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("blocking all") || lower.contains("state set to enabled")
}

pub fn firewall_block_all() -> Result<bool> {
    Ok(parse_block_all(&output(FIREWALL, &["--getblockall"])?))
}

/// `socketfilterfw --getallowsigned` prints two lines: built-in signed software
/// and downloaded signed software. There is no `--getallowsignedapp` query; the
/// old call printed usage and always read this second flag as off.
fn parse_allowsigned(text: &str) -> (bool, bool) {
    let mut builtin = false;
    let mut downloaded = false;
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("built-in signed software") {
            builtin = lower.contains("enabled");
        } else if lower.contains("downloaded signed software") {
            downloaded = lower.contains("enabled");
        }
    }
    (builtin, downloaded)
}

fn firewall_signed() -> Result<(bool, bool)> {
    Ok(parse_allowsigned(&output(FIREWALL, &["--getallowsigned"])?))
}

pub fn firewall_allow_signed() -> Result<bool> {
    Ok(firewall_signed()?.0)
}

pub fn firewall_allow_signed_app() -> Result<bool> {
    Ok(firewall_signed()?.1)
}

/// `--getappblocked <path>` prints `Blocked` or `Allowed`.
fn parse_appblocked(text: &str) -> bool {
    text.to_ascii_lowercase().contains("blocked")
}

pub fn firewall_app_blocked(path: &str) -> Result<bool> {
    Ok(parse_appblocked(&output(FIREWALL, &["--getappblocked", path])?))
}

fn parse_listapps(text: &str) -> Vec<FirewallApp> {
    let mut apps = Vec::new();
    let mut current_path = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((_, path)) = trimmed.split_once(" : ") {
            current_path = Some(path.trim().to_string());
            continue;
        }
        if let Some(path) = current_path.take() {
            apps.push(FirewallApp {
                path,
                incoming_allowed: trimmed.to_ascii_lowercase().contains("allow"),
            });
        }
    }
    apps
}

pub fn firewall_apps() -> Result<Vec<FirewallApp>> {
    Ok(parse_listapps(&output(FIREWALL, &["--listapps"])?))
}

fn privileged_firewall(flag: &str, on: bool) -> Result<()> {
    crate::privileged::run(FIREWALL, &[flag, if on { "on" } else { "off" }])
}

pub fn set_firewall_enabled(on: bool) -> Result<()> {
    privileged_firewall("--setglobalstate", on)
}

pub fn set_firewall_stealth(on: bool) -> Result<()> {
    privileged_firewall("--setstealthmode", on)
}

pub fn set_firewall_block_all(on: bool) -> Result<()> {
    privileged_firewall("--setblockall", on)
}

pub fn set_firewall_allow_signed(on: bool) -> Result<()> {
    privileged_firewall("--setallowsigned", on)
}

pub fn set_firewall_allow_signed_app(on: bool) -> Result<()> {
    privileged_firewall("--setallowsignedapp", on)
}

/// Settings' per-app "Block incoming connections" write. `--blockapp` and
/// `--unblockapp` edit the same rule `--listapps` prints.
pub fn set_firewall_app_blocked(path: &str, blocked: bool) -> Result<()> {
    if path.trim().is_empty() {
        return Err(Error::Unsupported("firewall app path is empty"));
    }
    crate::privileged::run(
        FIREWALL,
        &[if blocked { "--blockapp" } else { "--unblockapp" }, path],
    )
}

pub fn add_firewall_app(path: &str) -> Result<()> {
    if path.trim().is_empty() {
        return Err(Error::Unsupported("firewall app path is empty"));
    }
    crate::privileged::run(FIREWALL, &["--add", path])
}

pub fn remove_firewall_app(path: &str) -> Result<()> {
    if path.trim().is_empty() {
        return Err(Error::Unsupported("firewall app path is empty"));
    }
    crate::privileged::run(FIREWALL, &["--remove", path])
}

pub fn set_service_enabled(name: &str, on: bool) -> Result<()> {
    let status = Command::new(NETWORKSETUP)
        .args([
            "-setnetworkserviceenabled",
            name,
            if on { "on" } else { "off" },
        ])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "administrator authorization required for network service",
        ));
    }
    Ok(())
}

pub fn get() -> Result<NetworkStatus> {
    let (
        ipv4,
        services,
        gateway,
        firewall_enabled,
        firewall_stealth,
        firewall_block_all,
        firewall_allow_signed,
        firewall_allow_signed_app,
        firewall_apps,
    ) = std::thread::scope(|scope| {
        let ipv4 = scope.spawn(active_ipv4);
        let services = scope.spawn(services);
        let gateway = scope.spawn(default_gateway);
        let firewall_enabled = scope.spawn(firewall_enabled);
        let firewall_stealth = scope.spawn(firewall_stealth);
        let firewall_block_all = scope.spawn(firewall_block_all);
        let firewall_allow_signed = scope.spawn(firewall_allow_signed);
        let firewall_allow_signed_app = scope.spawn(firewall_allow_signed_app);
        let firewall_apps = scope.spawn(firewall_apps);
        (
            ipv4.join()
                .unwrap_or_else(|_| Err(Error::Unsupported("network ipv4"))),
            services
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("network services"))),
            gateway
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("network gateway"))),
            firewall_enabled
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("firewall"))),
            firewall_stealth
                .join()
                .unwrap_or_else(|_| Err(Error::Unsupported("firewall stealth"))),
            firewall_block_all.join().unwrap_or(Ok(false)),
            firewall_allow_signed.join().unwrap_or(Ok(false)),
            firewall_allow_signed_app.join().unwrap_or(Ok(false)),
            firewall_apps.join().unwrap_or(Ok(Vec::new())),
        )
    });
    let (active_interface, ipv4_address) = ipv4?;
    Ok(NetworkStatus {
        services: services?,
        active_interface,
        ipv4_address,
        default_gateway: gateway?,
        firewall_enabled: firewall_enabled?,
        firewall_stealth: firewall_stealth?,
        firewall_block_all: firewall_block_all.unwrap_or(false),
        firewall_allow_signed: firewall_allow_signed.unwrap_or(false),
        firewall_allow_signed_app: firewall_allow_signed_app.unwrap_or(false),
        firewall_apps: firewall_apps.unwrap_or_default(),
    })
}

pub fn service_details(name: &str) -> Result<String> {
    if name.trim().is_empty() {
        return Err(Error::Unsupported("network service name is empty"));
    }
    output(NETWORKSETUP, &["-getinfo", name])
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "firewall" => set_firewall_enabled(next == "on"),
        "firewall-stealth" => set_firewall_stealth(next == "on"),
        "firewall-block-all" => set_firewall_block_all(next == "on"),
        "firewall-allow-signed" => set_firewall_allow_signed(next == "on"),
        "firewall-allow-signed-app" => set_firewall_allow_signed_app(next == "on"),
        key if key.starts_with("firewall-app-incoming:") => set_firewall_app_blocked(
            &key["firewall-app-incoming:".len()..],
            next == "off",
        ),
        key if key.starts_with("firewall-app-add:") => {
            add_firewall_app(&key["firewall-app-add:".len()..])
        }
        key if key.starts_with("firewall-app-remove:") => {
            remove_firewall_app(&key["firewall-app-remove:".len()..])
        }
        key if key.starts_with("service-enable:") => {
            set_service_enabled(&key["service-enable:".len()..], next == "on")
        }
        _ => Err(Error::Unsupported("network field")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowsigned_reads_both_lines() {
        let text = "Automatically allow built-in signed software ENABLED.\n\
                    Automatically allow downloaded signed software ENABLED.\n";
        assert_eq!(parse_allowsigned(text), (true, true));
        let off = "Automatically allow built-in signed software DISABLED.\n\
                   Automatically allow downloaded signed software DISABLED.\n";
        assert_eq!(parse_allowsigned(off), (false, false));
        assert_eq!(parse_allowsigned(""), (false, false));
    }

    #[test]
    fn listapps_parses_paths_and_incoming() {
        let text = "Total number of apps = 2 \n\
                    1 : /usr/bin/python3 \n\
                    \t(Allow incoming connections)\n\
                    2 : /usr/sbin/smbd \n\
                    \t(Block incoming connections)\n";
        let apps = parse_listapps(text);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].path, "/usr/bin/python3");
        assert!(apps[0].incoming_allowed);
        assert_eq!(apps[1].path, "/usr/sbin/smbd");
        assert!(!apps[1].incoming_allowed);
    }

    #[test]
    fn block_all_reads_both_wordings() {
        assert!(parse_block_all(
            "Firewall is blocking all non-essential incoming connections.\n"
        ));
        assert!(parse_block_all("Firewall has block all state set to enabled.\n"));
        assert!(!parse_block_all(
            "Firewall has block all state set to disabled.\n"
        ));
        assert!(!parse_block_all(""));
    }

    #[test]
    fn stealth_reads_on_and_off_wording() {
        assert!(parse_stealth("Firewall stealth mode is on\n"));
        assert!(!parse_stealth("Firewall stealth mode is off\n"));
        assert!(!parse_stealth(""));
    }

    #[test]
    fn appblocked_reads_blocked_and_allowed() {
        assert!(parse_appblocked("Blocked"));
        assert!(!parse_appblocked("Allowed"));
    }
}
