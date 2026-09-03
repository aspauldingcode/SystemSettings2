//! Storage — boot-volume capacity.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageStatus {
    pub boot_used: String,
    pub boot_avail: String,
    pub boot_capacity: String,
}

pub fn get() -> Result<StorageStatus> {
    let text = output("/bin/df", &["-h", "/"]).ok_or(Error::Unsupported("df -h / failed"))?;
    let line = text
        .lines()
        .nth(1)
        .ok_or(Error::Unsupported("df returned no volume row"))?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    Ok(StorageStatus {
        boot_used: cols.get(2).copied().unwrap_or("—").to_owned(),
        boot_avail: cols.get(3).copied().unwrap_or("—").to_owned(),
        boot_capacity: cols.get(4).copied().unwrap_or("—").to_owned(),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("storage recommendations are read-only"))
}
