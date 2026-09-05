//! Spotlight — boot-volume index, Search Results categories, Privacy exclusions.
//!
//! Categories are `com.apple.Spotlight` `orderedItems` (`enabled` + `name`).
//! Privacy locations are `/System/Volumes/Data/.Spotlight-V100/VolumeConfiguration.plist`
//! `Exclusions` (root) plus a user-level `exclusions` array Settings also keeps.

use std::path::Path;
use std::process::Command;

use crate::user_store::{home_plist, invalidate_home_plist, output};
use crate::{privileged, Error, Result};

const DOMAIN: &str = "com.apple.Spotlight";
const VOLUME_CONFIG: &str = "/System/Volumes/Data/.Spotlight-V100/VolumeConfiguration.plist";

/// Settings Search Results rows (legacy `orderedItems` names).
pub const CATEGORIES: &[(&str, &str)] = &[
    ("applications", "APPLICATIONS"),
    ("calculator", "MENU_EXPRESSION"),
    ("contacts", "CONTACT"),
    ("conversion", "MENU_CONVERSION"),
    ("definition", "MENU_DEFINITION"),
    ("documents", "DOCUMENTS"),
    ("events", "EVENT_TODO"),
    ("folders", "DIRECTORIES"),
    ("fonts", "FONTS"),
    ("images", "IMAGES"),
    ("mail", "MESSAGES"),
    ("movies", "MOVIES"),
    ("music", "MUSIC"),
    ("other", "MENU_OTHER"),
    ("pdf", "PDF"),
    ("presentations", "PRESENTATIONS"),
    ("suggestions", "MENU_SPOTLIGHT_SUGGESTIONS"),
    ("spreadsheets", "SPREADSHEETS"),
    ("system-settings", "SYSTEM_PREFS"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpotlightStatus {
    pub boot_volume_indexing: bool,
    pub categories: Vec<(String, bool)>,
    pub exclusions: Vec<String>,
}

fn category_enabled(items: &[plist::Value], store: &str) -> bool {
    for item in items {
        let Some(dictionary) = item.as_dictionary() else {
            continue;
        };
        if dictionary
            .get("name")
            .and_then(plist::Value::as_string)
            == Some(store)
        {
            return dictionary
                .get("enabled")
                .and_then(|value| value.as_boolean().or_else(|| value.as_signed_integer().map(|n| n != 0)))
                .unwrap_or(true);
        }
    }
    true
}

fn exclusions_from_volume_config() -> Vec<String> {
    privileged::output("/usr/bin/plutil", &["-extract", "Exclusions", "json", "-o", "-", VOLUME_CONFIG])
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
        .unwrap_or_default()
}

fn exclusions_from_user() -> Vec<String> {
    home_plist(DOMAIN)
        .and_then(|dictionary| dictionary.get("exclusions").cloned())
        .and_then(|value| value.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_string().map(str::to_owned))
        .collect()
}

pub fn get() -> Result<SpotlightStatus> {
    let text = output("/usr/bin/mdutil", &["-s", "/"]).unwrap_or_default();
    let spotlight = home_plist(DOMAIN).unwrap_or_default();
    let items = spotlight
        .get("orderedItems")
        .and_then(plist::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut exclusions = exclusions_from_volume_config();
    if exclusions.is_empty() {
        exclusions = exclusions_from_user();
    }
    exclusions.sort();
    exclusions.dedup();
    Ok(SpotlightStatus {
        boot_volume_indexing: text.to_ascii_lowercase().contains("enabled"),
        categories: CATEGORIES
            .iter()
            .map(|(token, store)| ((*token).to_string(), category_enabled(&items, store)))
            .collect(),
        exclusions,
    })
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn write_ordered_items(categories: &[(String, bool)]) -> Result<()> {
    let mut items = Vec::<plist::Value>::new();
    for (token, enabled) in categories {
        let store = CATEGORIES
            .iter()
            .find(|(name, _)| *name == token)
            .map(|(_, store)| *store)
            .ok_or(Error::Unsupported("spotlight category"))?;
        let mut entry = plist::Dictionary::new();
        entry.insert("enabled".into(), plist::Value::Boolean(*enabled));
        entry.insert("name".into(), plist::Value::String(store.into()));
        items.push(plist::Value::Dictionary(entry));
    }
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let path = Path::new(&home).join("Library/Preferences/com.apple.Spotlight.plist");
    let mut root = plist::Value::from_file(&path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    root.insert("orderedItems".into(), plist::Value::Array(items));
    plist::Value::Dictionary(root)
        .to_file_xml(&path)
        .map_err(|error| Error::Plist(error.to_string()))?;
    invalidate_home_plist(DOMAIN);
    let _ = Command::new("/usr/bin/killall").arg("cfprefsd").status();
    Ok(())
}

fn set_category(token: &str, on: bool) -> Result<()> {
    let mut categories = get()?.categories;
    if let Some(entry) = categories.iter_mut().find(|(name, _)| name == token) {
        entry.1 = on;
    } else {
        return Err(Error::Unsupported("spotlight category"));
    }
    write_ordered_items(&categories)
}

fn set_exclusion(path: &str, add: bool) -> Result<()> {
    let path = path.trim();
    if path.is_empty() || !path.starts_with('/') {
        return Err(Error::Unsupported("exclusion path"));
    }
    let mut exclusions = get()?.exclusions;
    if add {
        if !exclusions.iter().any(|existing| existing == path) {
            exclusions.push(path.to_string());
        }
    } else {
        exclusions.retain(|existing| existing != path);
    }
    let json = serde_json::to_string(&exclusions).map_err(|error| Error::Plist(error.to_string()))?;
    let _ = privileged::run(
        "/usr/bin/plutil",
        &["-replace", "Exclusions", "-json", &json, VOLUME_CONFIG],
    );
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let user_path = Path::new(&home).join("Library/Preferences/com.apple.Spotlight.plist");
    let mut root = plist::Value::from_file(&user_path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    root.insert(
        "exclusions".into(),
        plist::Value::Array(exclusions.into_iter().map(plist::Value::String).collect()),
    );
    plist::Value::Dictionary(root)
        .to_file_xml(&user_path)
        .map_err(|error| Error::Plist(error.to_string()))?;
    invalidate_home_plist(DOMAIN);
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "index" | "boot-volume-indexing" => {
            let flag = if parse_on_off(next)? { "on" } else { "off" };
            let status = Command::new("/usr/bin/mdutil")
                .args(["-i", flag, "/"])
                .status()?;
            if status.success() {
                Ok(())
            } else {
                Err(Error::Unsupported("mdutil indexing change failed"))
            }
        }
        "exclude" => set_exclusion(next, true),
        "include" => set_exclusion(next, false),
        key if key.starts_with("category:") => {
            set_category(key.trim_start_matches("category:"), parse_on_off(next)?)
        }
        key if CATEGORIES.iter().any(|(token, _)| *token == key) => {
            set_category(key, parse_on_off(next)?)
        }
        _ => Err(Error::Unsupported("spotlight field")),
    }
}
