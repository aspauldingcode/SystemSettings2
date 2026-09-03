//! Software Update — recommended update inventory.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoftwareUpdateStatus {
    pub recommended: Vec<String>,
}

static CACHE: Mutex<Option<(Instant, SoftwareUpdateStatus)>> = Mutex::new(None);

pub fn get() -> Result<SoftwareUpdateStatus> {
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, status)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(300) {
                return Ok(status.clone());
            }
        }
    }
    let text = output("/usr/sbin/softwareupdate", &["--list"]).unwrap_or_default();
    let recommended = text
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("* Label:")
                .or_else(|| trimmed.strip_prefix("Label:"))
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        })
        .collect();
    let status = SoftwareUpdateStatus { recommended };
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), status.clone()));
    }
    Ok(status)
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "installing system updates is withheld from the unattended loop",
    ))
}
