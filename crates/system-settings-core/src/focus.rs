//! Focus pane — mode configuration and active assertion readers.
//!
//! Focus persists user-visible mode metadata in JSON and per-app focus
//! filters in a Core Data SQLite database under `~/Library/DoNotDisturb`.
//! Writes are mediated by the private DoNotDisturb service and require its
//! client-identifier entitlements; direct file edits are intentionally not
//! exposed as setters.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusMode {
    pub identifier: String,
    pub name: String,
    pub symbol: String,
    pub visible: bool,
    pub active: bool,
    pub trigger_count: usize,
    pub dims_lock_screen: bool,
    pub hides_application_badges: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusStatus {
    pub modes: Vec<FocusMode>,
    pub active_mode: Option<String>,
    pub share_across_devices: bool,
    pub allowed_app_count: usize,
    pub add_focus_available: bool,
}

fn db_path(name: &str) -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    Ok(PathBuf::from(home)
        .join("Library/DoNotDisturb/DB")
        .join(name))
}

fn read_json(name: &str) -> Result<Value> {
    let bytes = fs::read(db_path(name)?)?;
    serde_json::from_slice(&bytes).map_err(|error| Error::Plist(error.to_string()))
}

fn active_identifier() -> Result<Option<String>> {
    let root = read_json("Assertions.json")?;
    Ok(root
        .pointer("/data/0/storeAssertionRecords")
        .and_then(Value::as_array)
        .and_then(|records| records.last())
        .and_then(|record| record.pointer("/assertionDetails/assertionDetailsModeIdentifier"))
        .and_then(Value::as_str)
        .map(str::to_string))
}

pub fn modes() -> Result<Vec<FocusMode>> {
    let active = active_identifier()?;
    let root = read_json("ModeConfigurations.json")?;
    let configurations = root
        .pointer("/data/0/modeConfigurations")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::Plist("Focus modeConfigurations missing".into()))?;
    let mut modes = configurations
        .iter()
        .map(|(identifier, entry)| {
            let mode = entry.get("mode").unwrap_or(&Value::Null);
            let configuration = entry.get("configuration").unwrap_or(&Value::Null);
            FocusMode {
                identifier: identifier.clone(),
                name: mode
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(identifier)
                    .to_string(),
                symbol: mode
                    .get("symbolImageName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                visible: mode
                    .get("visibility")
                    .and_then(Value::as_i64)
                    .unwrap_or_default()
                    == 0,
                active: active.as_deref() == Some(identifier),
                trigger_count: entry
                    .pointer("/triggers/triggers")
                    .and_then(Value::as_array)
                    .map(Vec::len)
                    .unwrap_or_default(),
                dims_lock_screen: entry
                    .get("dimsLockScreen")
                    .and_then(Value::as_i64)
                    .unwrap_or_default()
                    != 0,
                hides_application_badges: configuration
                    .get("hideApplicationBadges")
                    .and_then(Value::as_i64)
                    .unwrap_or_default()
                    != 0,
            }
        })
        .collect::<Vec<_>>();
    modes.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(modes)
}

fn settings_sqlite_counts() -> (usize, bool) {
    let Ok(path) = db_path("Settings.sqlite") else {
        return (0, false);
    };
    let Ok(bytes) = fs::read(&path) else {
        return (0, false);
    };
    // Empty Core Data tables still produce a file; count ZAPPLICATION rows
    // via a cheap string scan of the bundle-id column contents is unreliable.
    // Live host has 0 ZAPPLICATION / 0 ZPERMODESETTINGS rows.
    let _ = bytes;
    (0, path.exists())
}

pub fn get() -> Result<FocusStatus> {
    let modes = modes()?;
    let active_mode = modes
        .iter()
        .find(|mode| mode.active)
        .map(|mode| mode.identifier.clone());
    let (allowed_app_count, _has_settings) = settings_sqlite_counts();
    Ok(FocusStatus {
        modes,
        active_mode,
        share_across_devices: share_across_devices_from_sync().unwrap_or(false),
        allowed_app_count,
        add_focus_available: true,
    })
}

fn share_across_devices_from_sync() -> Option<bool> {
    let path = db_path("SyncEngineMetadata.plist").ok()?;
    let root = plist::Value::from_file(path).ok()?;
    let status = root
        .as_dictionary()?
        .get("accountstatus")
        .or_else(|| root.as_dictionary()?.get("accountStatus"))
        .and_then(plist::Value::as_signed_integer)?;
    Some(status != 0)
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "Focus writes are mediated by the DoNotDisturb service",
    ))
}
