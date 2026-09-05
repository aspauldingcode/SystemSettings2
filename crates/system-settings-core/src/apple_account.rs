//! Apple Account / iCloud service toggles.
//!
//! Reads MobileMeAccounts + `ss2-aamgmt` (`ACAccountStore`). Writes go through
//! `setEnabled:forDataclass:` + `saveAccount:` — the same path Settings uses.
//! Sign-out / payment / password changes stay withheld.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use crate::user_store::{bool_key, home_plist, string_key};
use crate::{notify, prefs, Error, Result};

/// Settings English iCloud / Apple Account service rows.
pub const SERVICES: &[(&str, &str, &str)] = &[
    (
        "icloud-drive",
        "iCloud Drive",
        "com.apple.Dataclass.CloudDesktop",
    ),
    (
        "documents",
        "Documents & Data",
        "com.apple.Dataclass.Ubiquity",
    ),
    ("photos", "Photos", "com.apple.Dataclass.Photos"),
    ("mail", "iCloud Mail", "com.apple.Dataclass.Mail"),
    ("contacts", "Contacts", "com.apple.Dataclass.Contacts"),
    ("calendars", "Calendars", "com.apple.Dataclass.Calendars"),
    ("reminders", "Reminders", "com.apple.Dataclass.Reminders"),
    ("notes", "Notes", "com.apple.Dataclass.Notes"),
    ("safari", "Safari", "com.apple.Dataclass.Bookmarks"),
    ("messages", "Messages", "com.apple.Dataclass.Messages"),
    ("wallet", "Wallet", "com.apple.Dataclass.Shoebox"),
    (
        "keychain",
        "Passwords & Keychain",
        "com.apple.Dataclass.KeychainSync",
    ),
    (
        "find-my-mac",
        "Find My Mac",
        "com.apple.Dataclass.DeviceLocator",
    ),
    ("siri", "Siri", "com.apple.Dataclass.Siri"),
    ("freeform", "Freeform", "com.apple.Dataclass.Boards"),
    ("news", "News", "com.apple.Dataclass.News"),
    ("stocks", "Stocks", "com.apple.Dataclass.Stocks"),
    ("home", "Home", "com.apple.Dataclass.Home"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppleAccountStatus {
    pub configured: bool,
    pub name: String,
    pub email: String,
    pub optimize_storage: bool,
    pub services: BTreeMap<String, bool>,
}

pub fn get() -> Result<AppleAccountStatus> {
    let mut status = status_from_plist();
    // Signed-in hosts already have MobileMeAccounts + informationcache.
    // Skip the aamgmt spawn on every proto paint / `ss2 get`.
    if status.configured {
        return Ok(status);
    }
    if let Ok(helper) = helper_status() {
        merge_helper(&mut status, helper);
    }
    Ok(status)
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "optimize-storage" => set_optimize_storage(parse_on_off(next)?),
        "configured" | "name" | "email" | "sign-out" => Err(Error::Unsupported(
            "Apple Account identity / sign-out is withheld",
        )),
        other => set_service(other, parse_on_off(next)?),
    }
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_optimize_storage(on: bool) -> Result<()> {
    prefs::set_i32_app("com.apple.bird", "optimize-storage", if on { 1 } else { 0 })?;
    notify::post("com.apple.bird")?;
    notify::post("com.apple.icloud.optimize")
}

fn set_service(token: &str, on: bool) -> Result<()> {
    let Some((_, _, dataclass)) = SERVICES.iter().find(|(id, _, _)| *id == token) else {
        return Err(Error::Unsupported("apple-account field"));
    };
    run_helper(&["set", dataclass, if on { "on" } else { "off" }])?;
    Ok(())
}

fn status_from_plist() -> AppleAccountStatus {
    let cache = home_plist("com.apple.appleaccount.informationcache").unwrap_or_default();
    let accounts = home_plist("MobileMeAccounts").unwrap_or_default();
    let bird = home_plist("com.apple.bird").unwrap_or_default();
    let first = accounts
        .get("Accounts")
        .and_then(plist::Value::as_array)
        .and_then(|rows| rows.first())
        .and_then(plist::Value::as_dictionary);
    let email = first
        .and_then(|a| a.get("AccountID"))
        .and_then(plist::Value::as_string)
        .unwrap_or("")
        .to_owned();
    let mut services = BTreeMap::new();
    if let Some(list) = first
        .and_then(|a| a.get("Services"))
        .and_then(plist::Value::as_array)
    {
        for row in list {
            let Some(svc) = row.as_dictionary() else {
                continue;
            };
            let Some(sid) = svc.get("ServiceID").and_then(plist::Value::as_string) else {
                continue;
            };
            let Some((token, _, _)) = SERVICES.iter().find(|(_, _, id)| *id == sid) else {
                continue;
            };
            let on = svc
                .get("Enabled")
                .and_then(plist::Value::as_boolean)
                .unwrap_or_else(|| {
                    svc.get("status")
                        .and_then(plist::Value::as_string)
                        .is_some_and(|s| s.eq_ignore_ascii_case("active"))
                        || !svc.contains_key("Enabled")
                });
            services.insert((*token).to_string(), on);
        }
    }
    for (token, _, _) in SERVICES {
        services.entry((*token).to_string()).or_insert(false);
    }
    AppleAccountStatus {
        configured: !email.is_empty() || bool_key(&cache, "AAIsAccountSignedIn", false),
        name: string_key(&cache, "AAAccountFullName", ""),
        email,
        optimize_storage: bool_key(&bird, "optimize-storage", false)
            || matches!(
                bird.get("optimize-storage").and_then(plist::Value::as_signed_integer),
                Some(n) if n != 0
            ),
        services,
    }
}

fn merge_helper(status: &mut AppleAccountStatus, helper: BTreeMap<String, String>) {
    if helper.get("configured").is_some_and(|v| v == "1" || v == "on") {
        status.configured = true;
    }
    if let Some(user) = helper.get("username") {
        if !user.is_empty() && status.email.is_empty() {
            status.email = user.clone();
        }
    }
    for (token, _, dataclass) in SERVICES {
        let key = format!("dataclass.{dataclass}");
        if let Some(value) = helper.get(&key) {
            status.services.insert((*token).to_string(), value == "on");
        }
    }
}

fn helper_status() -> Result<BTreeMap<String, String>> {
    let path = helper_path()?;
    let stdout = crate::user_store::output(
        path.to_str()
            .ok_or_else(|| Error::Database("ss2-aamgmt path is not UTF-8".into()))?,
        &["status"],
    )
    .ok_or_else(|| Error::Database("ss2-aamgmt status timed out".into()))?;
    let mut map = BTreeMap::new();
    for line in stdout.lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.to_string(), v.to_string());
        }
    }
    Ok(map)
}

fn run_helper(args: &[&str]) -> Result<()> {
    let output = Command::new(helper_path()?)
        .args(args)
        .output()
        .map_err(Error::Io)?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::Database(helper_error(&output)))
}

fn helper_error(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        format!("ss2-aamgmt failed with {}", output.status)
    } else {
        stderr
    }
}

fn helper_path() -> Result<PathBuf> {
    crate::user_store::sidecar_helper(
        "SS2_AAMGMT_HELPER",
        option_env!("SS2_AAMGMT_HELPER"),
        "ss2-aamgmt",
    )
    .ok_or_else(|| {
        Error::Database("ss2-aamgmt helper missing (rebuild system-settings-core)".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_table_is_unique() {
        let mut tokens = std::collections::BTreeSet::new();
        for (token, _, _) in SERVICES {
            assert!(tokens.insert(*token), "{token}");
        }
        assert!(SERVICES.len() >= 16);
    }
}
