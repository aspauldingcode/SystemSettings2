//! Login Items & Extensions — inventory from the BTM store
//! (`/var/db/com.apple.backgroundtaskmanagement/BackgroundItems-v16.btm`).
//! Writes go through entitled `BTMManager` XPC (`docs/re/login-items.md`).

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

use crate::{Error, Result};

static BTM_CACHE: Mutex<Option<(SystemTime, LoginItemsStatus)>> = Mutex::new(None);

const BTM_V16: &str = "/var/db/com.apple.backgroundtaskmanagement/BackgroundItems-v16.btm";
const BTM_V13: &str = "/var/db/com.apple.backgroundtaskmanagement/BackgroundItems-v13.btm";

const TYPE_APP: u64 = 2;
const TYPE_LOGIN_HELPER: u64 = 4;
const TYPE_DEVELOPER: u64 = 32;
const TYPE_AGENT: u64 = 65_544;
const TYPE_AGENT_ALT: u64 = 65_552;
const FLAG_ALLOWED: u64 = 1;
const FLAG_HIDDEN: u64 = 64;
const DISPOSITION_OPEN_AT_LOGIN: u64 = 11;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginBackgroundItem {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginItemsStatus {
    pub item_lines: usize,
    pub open_at_login: String,
    pub background: usize,
    pub background_items: Vec<LoginBackgroundItem>,
}

fn uid_index(value: &plist::Value) -> Option<usize> {
    match value {
        plist::Value::Uid(uid) => usize::try_from(uid.get()).ok(),
        _ => None,
    }
}

fn resolve<'a>(objects: &'a [plist::Value], value: &'a plist::Value) -> Option<&'a plist::Value> {
    objects.get(uid_index(value)?)
}

fn resolve_string(objects: &[plist::Value], value: Option<&plist::Value>) -> Option<String> {
    let value = value?;
    if let Some(text) = value.as_string() {
        return Some(text.to_owned());
    }
    resolve(objects, value)?.as_string().map(str::to_owned)
}

fn resolve_u64(objects: &[plist::Value], value: Option<&plist::Value>) -> u64 {
    let Some(value) = value else {
        return 0;
    };
    if let Some(n) = value.as_unsigned_integer() {
        return n;
    }
    if let Some(n) = value.as_signed_integer() {
        return u64::try_from(n).unwrap_or(0);
    }
    resolve(objects, value)
        .and_then(|inner| inner.as_unsigned_integer().or_else(|| {
            inner.as_signed_integer().and_then(|n| u64::try_from(n).ok())
        }))
        .unwrap_or(0)
}

fn child_idents(objects: &[plist::Value], value: Option<&plist::Value>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let dict = value
        .as_dictionary()
        .or_else(|| resolve(objects, value).and_then(plist::Value::as_dictionary));
    let Some(dict) = dict else {
        return Vec::new();
    };
    let Some(list) = dict.get("NS.objects").and_then(plist::Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| resolve_string(objects, Some(entry)))
        .collect()
}

struct Record {
    identifier: String,
    name: String,
    type_id: u64,
    flags: u64,
    disposition: u64,
    container: String,
    children: Vec<String>,
}

fn records_from(path: &Path) -> Result<Vec<Record>> {
    let root = plist::Value::from_file(path).map_err(|err| Error::Plist(err.to_string()))?;
    let objects = root
        .as_dictionary()
        .and_then(|dict| dict.get("$objects"))
        .and_then(plist::Value::as_array)
        .ok_or(Error::Unsupported("BTM archive"))?;
    let mut records = Vec::new();
    for object in objects {
        let Some(dict) = object.as_dictionary() else {
            continue;
        };
        if !dict.contains_key("identifier") || !dict.contains_key("type") {
            continue;
        }
        let identifier = resolve_string(objects, dict.get("identifier")).unwrap_or_default();
        if identifier.is_empty() {
            continue;
        }
        let name = resolve_string(objects, dict.get("name"))
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| identifier.clone());
        records.push(Record {
            identifier,
            name,
            type_id: resolve_u64(objects, dict.get("type")),
            flags: resolve_u64(objects, dict.get("flags")),
            disposition: resolve_u64(objects, dict.get("disposition")),
            container: resolve_string(objects, dict.get("container")).unwrap_or_default(),
            children: child_idents(objects, dict.get("items")),
        });
    }
    Ok(records)
}

pub(crate) fn public_id(identifier: &str, name: &str) -> String {
    let trimmed = identifier
        .strip_prefix("2.")
        .or_else(|| identifier.strip_prefix("4."))
        .or_else(|| identifier.strip_prefix("8."))
        .or_else(|| identifier.strip_prefix("16."))
        .or_else(|| identifier.strip_prefix("2048."))
        .unwrap_or(identifier);
    let source = if trimmed.contains('.') {
        trimmed
    } else {
        name
    };
    let mut id = String::new();
    for ch in source.chars() {
        let next = if ch.is_ascii_alphanumeric() {
            ch.to_ascii_lowercase()
        } else {
            '-'
        };
        if next == '-' && id.ends_with('-') {
            continue;
        }
        id.push(next);
    }
    id.trim_matches('-').to_owned()
}

fn is_agent(type_id: u64) -> bool {
    matches!(type_id, TYPE_LOGIN_HELPER | TYPE_AGENT | TYPE_AGENT_ALT)
}

fn parse_status() -> Result<LoginItemsStatus> {
    let path = if Path::new(BTM_V16).is_file() {
        Path::new(BTM_V16)
    } else {
        Path::new(BTM_V13)
    };
    if !path.is_file() {
        return Err(Error::Unsupported("BackgroundItems.btm"));
    }
    let records = records_from(path)?;
    let group_ids: Vec<String> = records
        .iter()
        .filter(|row| {
            row.type_id == TYPE_DEVELOPER
                && row.identifier != "Unknown Developer"
                && !row.children.is_empty()
        })
        .map(|row| row.identifier.clone())
        .collect();

    let open_at_login: Vec<String> = records
        .iter()
        .filter(|row| row.type_id == TYPE_APP && row.disposition == DISPOSITION_OPEN_AT_LOGIN)
        .map(|row| row.name.clone())
        .collect();

    let mut background_items = Vec::new();
    for row in &records {
        if row.flags & FLAG_HIDDEN != 0 {
            continue;
        }
        let include = if row.type_id == TYPE_DEVELOPER {
            row.identifier != "Unknown Developer" && !row.children.is_empty()
        } else if row.type_id == TYPE_APP {
            row.disposition != DISPOSITION_OPEN_AT_LOGIN
        } else if is_agent(row.type_id) {
            row.container.is_empty()
                || row.container == "Unknown Developer"
                || !group_ids.iter().any(|id| id == &row.container)
        } else {
            false
        };
        if !include {
            continue;
        }
        let enabled = row.flags & FLAG_ALLOWED != 0
            || row.type_id == TYPE_DEVELOPER
            || row.type_id == TYPE_APP;
        background_items.push(LoginBackgroundItem {
            id: public_id(&row.identifier, &row.name),
            name: row.name.clone(),
            enabled,
        });
    }
    background_items.sort_by(|left, right| left.id.cmp(&right.id));
    background_items.dedup_by(|left, right| left.id == right.id);

    Ok(LoginItemsStatus {
        item_lines: records
            .iter()
            .filter(|row| row.type_id != TYPE_DEVELOPER)
            .count(),
        open_at_login: if open_at_login.is_empty() {
            "—".into()
        } else {
            open_at_login.join(", ")
        },
        background: background_items.len(),
        background_items,
    })
}

fn btm_path() -> Option<&'static Path> {
    if Path::new(BTM_V16).is_file() {
        Some(Path::new(BTM_V16))
    } else if Path::new(BTM_V13).is_file() {
        Some(Path::new(BTM_V13))
    } else {
        None
    }
}

pub fn get() -> Result<LoginItemsStatus> {
    let path = btm_path().ok_or(Error::Unsupported("BackgroundItems.btm"))?;
    let mtime = fs::metadata(path)
        .and_then(|meta| meta.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    if let Ok(guard) = BTM_CACHE.lock() {
        if let Some((cached, status)) = &*guard {
            if *cached == mtime {
                return Ok(status.clone());
            }
        }
    }
    let status = parse_status()?;
    if let Ok(mut guard) = BTM_CACHE.lock() {
        *guard = Some((mtime, status.clone()));
    }
    Ok(status)
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "login-item mutation needs entitled BTMManager XPC",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_id_strips_btm_prefix() {
        assert_eq!(public_id("2.com.apple.Safari", "Safari"), "com-apple-safari");
        assert_eq!(public_id("4.abcdef", "Beeper Desktop"), "beeper-desktop");
        assert_eq!(public_id("8.foo--bar.baz", "X"), "foo-bar-baz");
        assert_eq!(public_id("16.Zoom", "zoom.us"), "zoom-us");
    }
}
