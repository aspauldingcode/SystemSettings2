//! Notifications pane — global preferences and per-app inventory.

use std::io::Cursor;
use std::path::PathBuf;

use crate::{Error, Result};

/// Show previews.
pub const CONTENT_VISIBILITY: &[(&str, i64)] = &[("always", 0), ("when-unlocked", 1), ("never", 2)];
/// Notification grouping.
pub const SORT_ORDER: &[(&str, i64)] = &[("automatic", 0), ("by-app", 1), ("off", 2)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationsStatus {
    pub app_bundle_ids: Vec<String>,
    pub content_visibility: String,
    pub sort_order: String,
    pub summarize_previews: bool,
    pub play_forwarded_notification_sounds: bool,
    pub allow_when_display_sleeping: bool,
    pub allow_when_locked: bool,
    pub allow_when_mirroring: bool,
    pub per_app_alert_styles: Vec<(String, String)>,
}

fn preferences_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    Ok(PathBuf::from(home).join(
        "Library/Group Containers/group.com.apple.usernoted/Library/Preferences/group.com.apple.usernoted.plist",
    ))
}

pub fn get() -> Result<NotificationsStatus> {
    let root = plist::Value::from_file(preferences_path()?)
        .map_err(|error| Error::Plist(error.to_string()))?;
    let dictionary = root
        .as_dictionary()
        .ok_or_else(|| Error::Plist("usernoted preferences root not a dictionary".into()))?;
    let mut app_bundle_ids = dictionary
        .get("apps")
        .and_then(plist::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            entry
                .as_dictionary()
                .and_then(|app| app.get("bundle-id"))
                .and_then(plist::Value::as_string)
                .map(str::to_string)
        })
        .collect::<Vec<_>>();
    app_bundle_ids.sort();
    let dnd = dictionary
        .get("dnd_prefs")
        .and_then(plist::Value::as_data)
        .and_then(|data| plist::Value::from_reader(Cursor::new(data)).ok())
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    Ok(NotificationsStatus {
        app_bundle_ids,
        content_visibility: token_i64(
            CONTENT_VISIBILITY,
            dictionary
                .get("content_visibility")
                .and_then(plist::Value::as_signed_integer)
                .unwrap_or(0),
            "always",
        )
        .into(),
        sort_order: token_i64(
            SORT_ORDER,
            dictionary
                .get("sort_order")
                .and_then(plist::Value::as_signed_integer)
                .unwrap_or(0),
            "automatic",
        )
        .into(),
        summarize_previews: dictionary
            .get("summarize_previews")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        play_forwarded_notification_sounds: dictionary
            .get("play_forwarded_notifications_sounds")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        allow_when_display_sleeping: !dnd
            .get("dndDisplaySleep")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        allow_when_locked: !dnd
            .get("dndDisplayLock")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        allow_when_mirroring: !dnd
            .get("dndMirrored")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        per_app_alert_styles: dictionary
            .get("apps")
            .and_then(plist::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let app = entry.as_dictionary()?;
                let flags = app
                    .get("flags")
                    .and_then(plist::Value::as_signed_integer)
                    .unwrap_or_default();
                Some((
                    app.get("bundle-id")
                        .and_then(plist::Value::as_string)?
                        .to_string(),
                    if flags == 0 { "off" } else { "on" }.to_string(),
                ))
            })
            .collect(),
    })
}

fn token_i64(table: &'static [(&'static str, i64)], raw: i64, fallback: &'static str) -> &'static str {
    table
        .iter()
        .find(|(_, value)| *value == raw)
        .map(|(token, _)| *token)
        .unwrap_or(fallback)
}

fn lookup_i64(table: &[(&str, i64)], next: &str) -> Result<i32> {
    table
        .iter()
        .find(|(token, _)| *token == next)
        .map(|(_, value)| *value as i32)
        .ok_or(Error::Unsupported("notifications token"))
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn write_usernoted_plist(mutator: impl FnOnce(&mut plist::Dictionary) -> Result<()>) -> Result<()> {
    let path = preferences_path()?;
    let mut root = plist::Value::from_file(&path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    mutator(&mut root)?;
    plist::Value::Dictionary(root)
        .to_file_binary(&path)
        .map_err(|error| Error::Plist(error.to_string()))
}

fn set_dnd_flag(key: &str, allow: bool) -> Result<()> {
    write_usernoted_plist(|root| {
        let mut dnd = root
            .get("dnd_prefs")
            .and_then(plist::Value::as_data)
            .and_then(|data| plist::Value::from_reader(Cursor::new(data)).ok())
            .and_then(plist::Value::into_dictionary)
            .unwrap_or_default();
        dnd.insert(key.into(), plist::Value::Boolean(!allow));
        let mut encoded = Vec::new();
        plist::Value::Dictionary(dnd)
            .to_writer_binary(&mut encoded)
            .map_err(|error| Error::Plist(error.to_string()))?;
        root.insert("dnd_prefs".into(), plist::Value::Data(encoded));
        Ok(())
    })
}

fn set_app_enabled(bundle: &str, on: bool) -> Result<()> {
    write_usernoted_plist(|root| {
        let Some(apps) = root.get_mut("apps").and_then(plist::Value::as_array_mut) else {
            return Err(Error::Unsupported("usernoted apps missing"));
        };
        for entry in apps.iter_mut() {
            let Some(app) = entry.as_dictionary_mut() else {
                continue;
            };
            if app.get("bundle-id").and_then(plist::Value::as_string) == Some(bundle) {
                if !on {
                    app.insert("flags".into(), plist::Value::Integer(0.into()));
                } else if app
                    .get("flags")
                    .and_then(plist::Value::as_signed_integer)
                    .unwrap_or(0)
                    == 0
                {
                    app.insert("flags".into(), plist::Value::Integer(312483854.into()));
                }
                return Ok(());
            }
        }
        Err(Error::Unsupported("notification app not listed"))
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "summarize-previews" => write_usernoted_plist(|root| {
            root.insert(
                "summarize_previews".into(),
                plist::Value::Boolean(parse_on_off(next)?),
            );
            Ok(())
        }),
        "forwarded-sounds" => write_usernoted_plist(|root| {
            root.insert(
                "play_forwarded_notifications_sounds".into(),
                plist::Value::Boolean(parse_on_off(next)?),
            );
            Ok(())
        }),
        "content-visibility" | "show-previews" => write_usernoted_plist(|root| {
            root.insert(
                "content_visibility".into(),
                plist::Value::Integer(i64::from(lookup_i64(CONTENT_VISIBILITY, next)?).into()),
            );
            Ok(())
        }),
        "sort-order" => write_usernoted_plist(|root| {
            root.insert(
                "sort_order".into(),
                plist::Value::Integer(i64::from(lookup_i64(SORT_ORDER, next)?).into()),
            );
            Ok(())
        }),
        "allow-when-sleeping" => set_dnd_flag("dndDisplaySleep", parse_on_off(next)?),
        "allow-when-locked" => set_dnd_flag("dndDisplayLock", parse_on_off(next)?),
        "allow-when-mirroring" => set_dnd_flag("dndMirrored", parse_on_off(next)?),
        key if key.starts_with("app:") => {
            let bundle = key.trim_start_matches("app:");
            set_app_enabled(bundle, parse_on_off(next)?)
        }
        _ => Err(Error::Unsupported("notifications field")),
    }
}
