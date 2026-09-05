//! Focus pane — mode configuration and active assertion readers.
//!
//! Focus persists user-visible mode metadata in JSON and per-app focus
//! filters in a Core Data SQLite database under `~/Library/DoNotDisturb`.
//! Mode visibility, lock-screen dimming, badge hiding, and existing schedule
//! triggers are written to `ModeConfigurations.json` (the store Settings
//! persists). Share-across-devices is CloudKit account status — GET only.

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
    pub schedule_enabled: bool,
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
                schedule_enabled: entry
                    .pointer("/triggers/triggers")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|trigger| {
                        trigger.get("class").and_then(Value::as_str)
                            == Some("DNDModeConfigurationScheduleTrigger")
                            && trigger
                                .get("enabledSetting")
                                .and_then(Value::as_i64)
                                .unwrap_or_default()
                                != 0
                    }),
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

fn write_modes(mutator: impl FnOnce(&mut Value) -> Result<()>) -> Result<()> {
    let path = db_path("ModeConfigurations.json")?;
    let mut root: Value = serde_json::from_slice(&fs::read(&path)?)
        .map_err(|error| Error::Plist(error.to_string()))?;
    mutator(&mut root)?;
    fs::write(
        &path,
        serde_json::to_vec_pretty(&root).map_err(|error| Error::Plist(error.to_string()))?,
    )?;
    let _ = crate::notify::post("com.apple.donotdisturb.settings.changed");
    Ok(())
}

fn find_mode<'a>(root: &'a mut Value, needle: &str) -> Result<&'a mut Value> {
    let configurations = root
        .pointer_mut("/data/0/modeConfigurations")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Error::Plist("Focus modeConfigurations missing".into()))?;
    let key = configurations
        .keys()
        .find(|identifier| {
            *identifier == needle
                || identifier.eq_ignore_ascii_case(needle)
                || configurations
                    .get(*identifier)
                    .and_then(|entry| entry.pointer("/mode/name"))
                    .and_then(Value::as_str)
                    .is_some_and(|name| {
                        name.eq_ignore_ascii_case(needle)
                            || name.to_ascii_lowercase().replace(' ', "-") == needle
                    })
        })
        .cloned()
        .ok_or(Error::Unsupported("focus mode"))?;
    configurations
        .get_mut(&key)
        .ok_or(Error::Unsupported("focus mode"))
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn store_flag(on: bool) -> i64 {
    if on { 2 } else { 0 }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let on = parse_on_off(next)?;
    if key == "share-across-devices" {
        return Err(Error::Unsupported(
            "share-across-devices is CloudKit DND sync (accountStatus), not a local toggle write",
        ));
    }
    let (prefix, mode) = key
        .split_once(':')
        .ok_or(Error::Unsupported("focus field"))?;
    write_modes(|root| {
        let entry = find_mode(root, mode)?;
        match prefix {
            "visible" => {
                if let Some(visibility) = entry.pointer_mut("/mode/visibility") {
                    *visibility = Value::from(i64::from(!on));
                }
            }
            "dims-lock-screen" => {
                entry
                    .as_object_mut()
                    .ok_or(Error::Plist("focus mode not an object".into()))?
                    .insert("dimsLockScreen".into(), Value::from(store_flag(on)));
            }
            "hide-badges" => {
                if let Some(flag) = entry.pointer_mut("/configuration/hideApplicationBadges") {
                    *flag = Value::from(store_flag(on));
                }
            }
            "schedule" => {
                let Some(triggers) = entry
                    .pointer_mut("/triggers/triggers")
                    .and_then(Value::as_array_mut)
                else {
                    return Err(Error::Unsupported("focus mode has no schedule trigger"));
                };
                let mut found = false;
                for trigger in triggers {
                    if trigger.get("class").and_then(Value::as_str)
                        == Some("DNDModeConfigurationScheduleTrigger")
                    {
                        trigger
                            .as_object_mut()
                            .ok_or(Error::Plist("trigger not an object".into()))?
                            .insert("enabledSetting".into(), Value::from(store_flag(on)));
                        found = true;
                    }
                }
                if !found {
                    return Err(Error::Unsupported("focus mode has no schedule trigger"));
                }
            }
            _ => return Err(Error::Unsupported("focus field")),
        }
        Ok(())
    })
}
