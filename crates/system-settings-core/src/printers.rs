//! Printers & Scanners — CUPS destinations + sharing.
//!
//! Settings English: Default printer, Add Printer…, Remove Printer…,
//! Share this printer / printer sharing. Writes use `lpadmin` / `cupsctl`
//! (the same CUPS store Print-Scan Settings commits).

use std::sync::Mutex;

use crate::user_store::output;
use crate::{privileged, Error, Result};

pub const PAPER_SIZES: &[&str] = &["us-letter", "us-legal", "iso-a4", "iso-a5", "iso-a3"];

static DEFAULT_TOKENS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
static DEFAULT_SLICE: Mutex<Option<&'static [&'static str]>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintersStatus {
    pub destinations: Vec<String>,
    pub default_destination: String,
    pub sharing: bool,
    pub shared: Vec<(String, bool)>,
}

pub fn get() -> Result<PrintersStatus> {
    let text = output("/usr/bin/lpstat", &["-p", "-d"]).unwrap_or_default();
    let mut destinations = Vec::new();
    let mut default_destination = String::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("printer ") {
            if let Some(name) = name.split_whitespace().next() {
                destinations.push(name.to_owned());
            }
        }
        if let Some(name) = line.strip_prefix("system default destination: ") {
            default_destination = name.trim().to_owned();
        }
    }
    if default_destination.is_empty() {
        default_destination = "—".into();
    }
    let shared = destinations
        .iter()
        .map(|name| (name.clone(), printer_is_shared(name)))
        .collect();
    Ok(PrintersStatus {
        destinations,
        default_destination,
        sharing: cups_sharing(),
        shared,
    })
}

pub fn default_options(status: &PrintersStatus) -> &'static [&'static str] {
    let mut tokens = DEFAULT_TOKENS.lock().unwrap_or_else(|err| err.into_inner());
    let mut grew = tokens.is_empty();
    if tokens.is_empty() {
        tokens.push("—");
    }
    for dest in &status.destinations {
        if !tokens.iter().any(|token| *token == dest.as_str()) {
            tokens.push(Box::leak(dest.clone().into_boxed_str()));
            grew = true;
        }
    }
    let mut slice = DEFAULT_SLICE.lock().unwrap_or_else(|err| err.into_inner());
    if grew || slice.is_none() {
        *slice = Some(Box::leak(tokens.clone().into_boxed_slice()));
    }
    slice.unwrap()
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "default" => set_default(next),
        "sharing" => set_sharing(parse_on_off(next)?),
        "add" => add_printer(next),
        other if let Some(name) = other.strip_prefix("remove:") => {
            if next != "run" && next != "remove" && next != "on" {
                return Err(Error::Unsupported("remove:<printer> run"));
            }
            remove_printer(name)
        }
        other if let Some(name) = other.strip_prefix("share:") => {
            set_printer_shared(name, parse_on_off(next)?)
        }
        _ => Err(Error::Unsupported("printers field")),
    }
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_default(name: &str) -> Result<()> {
    if name.is_empty() || name == "—" {
        return Err(Error::Unsupported("default printer name"));
    }
    cups_run("/usr/sbin/lpadmin", &["-d", name])
}

fn set_sharing(on: bool) -> Result<()> {
    cups_run(
        "/usr/sbin/cupsctl",
        &[if on {
            "--share-printers"
        } else {
            "--no-share-printers"
        }],
    )
}

fn add_printer(spec: &str) -> Result<()> {
    let parts: Vec<&str> = spec.splitn(3, ',').map(str::trim).collect();
    if parts.is_empty() || parts[0].is_empty() {
        return Err(Error::Unsupported("add name[,uri][,ppd]"));
    }
    let name = parts[0];
    let uri = parts.get(1).copied().filter(|uri| !uri.is_empty());
    let ppd = parts.get(2).copied().filter(|ppd| !ppd.is_empty());
    let uri = uri.unwrap_or("socket://127.0.0.1:9");
    let mut args = vec!["-p", name, "-E", "-v", uri];
    if let Some(ppd) = ppd {
        args.extend(["-m", ppd]);
    } else {
        args.extend(["-m", "drv:///sample.drv/generic.ppd"]);
    }
    cups_run("/usr/sbin/lpadmin", &args)
}

fn remove_printer(name: &str) -> Result<()> {
    cups_run("/usr/sbin/lpadmin", &["-x", name])
}

fn set_printer_shared(name: &str, on: bool) -> Result<()> {
    cups_run(
        "/usr/sbin/lpadmin",
        &["-p", name, "-o", if on { "printer-is-shared=true" } else { "printer-is-shared=false" }],
    )
}

fn printer_is_shared(name: &str) -> bool {
    let text = output("/usr/bin/lpoptions", &["-p", name]).unwrap_or_default();
    text.contains("printer-is-shared=true")
}

fn cups_sharing() -> bool {
    let text = output("/usr/sbin/cupsctl", &[]).unwrap_or_default();
    text.lines()
        .any(|line| line.trim() == "_share_printers=1")
}

fn cups_run(program: &str, args: &[&str]) -> Result<()> {
    if privileged::run(program, args).is_ok() {
        return Ok(());
    }
    let status = std::process::Command::new(program).args(args).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Unsupported(
            "printers write needs CUPS / passwordless sudo",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_tokens_are_kebab() {
        assert!(PAPER_SIZES.contains(&"us-letter"));
        assert!(PAPER_SIZES.contains(&"iso-a4"));
    }
}
