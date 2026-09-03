//! Notifications pane — global preferences and per-app inventory.

use std::io::Cursor;
use std::path::PathBuf;

use crate::{prefs, Error, Result};

const USERNOTED: &str = "group.com.apple.usernoted";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationsStatus {
    pub app_bundle_ids: Vec<String>,
    pub content_visibility: i64,
    pub sort_order: i64,
    pub summarize_previews: bool,
    pub play_forwarded_notification_sounds: bool,
    pub allow_when_display_sleeping: bool,
    pub allow_when_locked: bool,
    pub allow_when_mirroring: bool,
    pub per_app_alert_styles: Vec<(String, i64)>,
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
        content_visibility: dictionary
            .get("content_visibility")
            .and_then(plist::Value::as_signed_integer)
            .unwrap_or_default(),
        sort_order: dictionary
            .get("sort_order")
            .and_then(plist::Value::as_signed_integer)
            .unwrap_or_default(),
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
                Some((
                    app.get("bundle-id")
                        .and_then(plist::Value::as_string)?
                        .to_string(),
                    app.get("flags")
                        .and_then(plist::Value::as_signed_integer)
                        .unwrap_or_default(),
                ))
            })
            .collect(),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "summarize-previews" => prefs::set_bool_app(USERNOTED, "summarize_previews", next == "on"),
        "content-visibility" | "show-previews" => {
            let value = next
                .parse::<i32>()
                .map_err(|_| Error::Unsupported("content-visibility"))?;
            prefs::set_i32_app(USERNOTED, "content_visibility", value)
        }
        "sort-order" => {
            let value = next
                .parse::<i32>()
                .map_err(|_| Error::Unsupported("sort-order"))?;
            prefs::set_i32_app(USERNOTED, "sort_order", value)
        }
        _ => Err(Error::Unsupported("notifications field")),
    }
}
