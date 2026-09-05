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

pub fn firewall_stealth() -> Result<bool> {
    firewall_flag("--getstealthmode", "enabled")
}

pub fn firewall_block_all() -> Result<bool> {
    firewall_flag("--getblockall", "enabled")
}

pub fn firewall_allow_signed() -> Result<bool> {
    firewall_flag("--getallowsigned", "enabled")
}

pub fn firewall_allow_signed_app() -> Result<bool> {
    let text = output(FIREWALL, &["--getallowsignedapp"])?;
    Ok(text.to_ascii_lowercase().contains("enabled"))
}

pub fn firewall_apps() -> Result<Vec<FirewallApp>> {
    let text = Command::new(FIREWALL)
        .arg("--listapps")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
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
    Ok(apps)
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
        key if key.starts_with("service-enable:") => {
            set_service_enabled(&key["service-enable:".len()..], next == "on")
        }
        _ => Err(Error::Unsupported("network field")),
    }
}
