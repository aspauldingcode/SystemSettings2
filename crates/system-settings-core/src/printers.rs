//! Printers & Scanners — CUPS destination inventory.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintersStatus {
    pub destinations: Vec<String>,
    pub default_destination: Option<String>,
}

pub fn get() -> Result<PrintersStatus> {
    let text = output("/usr/bin/lpstat", &["-p", "-d"]).unwrap_or_default();
    let mut destinations = Vec::new();
    let mut default_destination = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("printer ") {
            if let Some(name) = name.split_whitespace().next() {
                destinations.push(name.to_owned());
            }
        }
        if let Some(name) = line.strip_prefix("system default destination: ") {
            default_destination = Some(name.trim().to_owned());
        }
    }
    Ok(PrintersStatus {
        destinations,
        default_destination,
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("no physical printer on this host"))
}
