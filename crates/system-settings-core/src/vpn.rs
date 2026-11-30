//! VPN pane — configured connection and installed provider inventory.
//!
//! Tahoe's pane is a NetworkExtension UI client. `scutil --nc` is the
//! system front door for configured connection services; system extension
//! inventory identifies app-provided VPN/filter providers.

use std::process::Command;

use crate::{Error, Result};

const SCUTIL: &str = "/usr/sbin/scutil";
const SYSTEM_EXTENSIONS: &str = "/usr/bin/systemextensionsctl";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VpnConfiguration {
    pub name: String,
    pub enabled: bool,
    pub connected: bool,
    pub on_demand: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VpnStatus {
    pub configurations: Vec<VpnConfiguration>,
    pub providers: Vec<String>,
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(Error::Unsupported("VPN command failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn configurations() -> Result<Vec<VpnConfiguration>> {
    let text = output(SCUTIL, &["--nc", "list"])?;
    let mut configurations = Vec::new();
    for line in text.lines() {
        let Some(start) = line.find('"') else {
            continue;
        };
        let Some(end_offset) = line[start + 1..].find('"') else {
            continue;
        };
        let name = line[start + 1..start + 1 + end_offset].to_string();
        let lower = line.to_ascii_lowercase();
        configurations.push(VpnConfiguration {
            on_demand: on_demand_enabled(&name).unwrap_or(false),
            name,
            enabled: line.trim_start().starts_with('*'),
            connected: lower.contains("(connected)"),
        });
    }
    Ok(configurations)
}

pub fn providers() -> Result<Vec<String>> {
    let text = output(SYSTEM_EXTENSIONS, &["list"])?;
    let mut in_network_extensions = false;
    let mut providers = Vec::new();
    for line in text.lines() {
        if line.starts_with("--- ") {
            in_network_extensions = line.contains("network_extension");
            continue;
        }
        if !in_network_extensions {
            continue;
        }
        if let Some(bundle_id) = line
            .split_whitespace()
            .find(|field| field.contains('.') && !field.starts_with('['))
        {
            providers.push(bundle_id.to_string());
        }
    }
    Ok(providers)
}

fn connection_action(action: &str, name: &str) -> Result<()> {
    let status = Command::new(SCUTIL).args(["--nc", action, name]).status()?;
    if !status.success() {
        return Err(Error::Unsupported("VPN connection action failed"));
    }
    Ok(())
}

pub fn connect(name: &str) -> Result<()> {
    connection_action("start", name)
}

pub fn disconnect(name: &str) -> Result<()> {
    connection_action("stop", name)
}

pub fn get() -> Result<VpnStatus> {
    Ok(VpnStatus {
        configurations: configurations()?,
        providers: providers().unwrap_or_default(),
    })
}

/// Disposable PPPoE configuration — same `networksetup -createpppoeservice`
/// front door used to trap add/connect/delete on this host (SS2-VPN-PROBE).
pub fn add_pppoe(device: &str, name: &str, account: &str, password: &str) -> Result<()> {
    if [device, name, account, password]
        .iter()
        .any(|value| value.trim().is_empty())
    {
        return Err(Error::Unsupported("PPPoE fields required"));
    }
    let status = Command::new("/usr/sbin/networksetup")
        .args(["-createpppoeservice", device, name, account, password])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "networksetup -createpppoeservice failed",
        ));
    }
    Ok(())
}

pub fn delete_pppoe(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::Unsupported("PPPoE service name is empty"));
    }
    let status = Command::new("/usr/sbin/networksetup")
        .args(["-deletepppoeservice", name])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "networksetup -deletepppoeservice failed",
        ));
    }
    Ok(())
}

/// On Demand is absent on a disposable PPPoE service (`scutil --nc show`
/// reports "Not a connection oriented service"). Real NEVPN configs print
/// `OnDemandEnabled`.
pub fn on_demand_enabled(name: &str) -> Result<bool> {
    let text = output(SCUTIL, &["--nc", "show", name]).unwrap_or_default();
    Ok(text.contains("OnDemandEnabled") && !text.contains("OnDemandEnabled : 0"))
}

pub fn apply_field(key: &str, value: &str) -> Result<()> {
    match key {
        "connect" => connect(value),
        "disconnect" => disconnect(value),
        "remove" => delete_pppoe(value),
        key if key.starts_with("session:") => match value {
            "on" => connect(&key["session:".len()..]),
            "off" => disconnect(&key["session:".len()..]),
            _ => Err(Error::Unsupported("on/off")),
        },
        key if key.starts_with("add-pppoe:") => {
            // add-pppoe:<device>:<name>  value = account,password
            let rest = &key["add-pppoe:".len()..];
            let (device, name) = rest
                .split_once(':')
                .ok_or(Error::Unsupported("add-pppoe expects device:name"))?;
            let (account, password) = value
                .split_once(',')
                .ok_or(Error::Unsupported("add-pppoe expects account,password"))?;
            add_pppoe(device, name, account, password)
        }
        _ => Err(Error::Unsupported("vpn field")),
    }
}
