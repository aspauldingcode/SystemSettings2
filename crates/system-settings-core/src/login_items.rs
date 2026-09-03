//! Login Items & Extensions — launch-at-login inventory via sfltool.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginItemsStatus {
    pub item_lines: usize,
}

static CACHE: Mutex<Option<(Instant, LoginItemsStatus)>> = Mutex::new(None);

pub fn get() -> Result<LoginItemsStatus> {
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, status)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(30) {
                return Ok(status.clone());
            }
        }
    }
    let text = output("/usr/bin/sfltool", &["dumpbtm"]).unwrap_or_default();
    let status = LoginItemsStatus {
        item_lines: text
            .lines()
            .filter(|line| line.contains("URL:") || line.contains("Bundle ID:"))
            .count(),
    };
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), status.clone()));
    }
    Ok(status)
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "login-item mutation is SMAppService-mediated",
    ))
}
