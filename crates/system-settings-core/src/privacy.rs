//! Privacy & Security — TCC grants, Settings-URL requests, Gatekeeper unblock.
//!
//! User `TCC.db` is the inventory Settings shows for Camera/Mic/Photos-style
//! services. Full Disk Access / Screen Recording / Accessibility live in the
//! root-owned system database. Writes backup first, then `INSERT OR REPLACE`,
//! then reload `tccd`. Gatekeeper "Open Anyway" is quarantine xattr removal
//! plus `spctl --add` when assessments stay enabled.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::user_store::output;
use crate::{Error, Result};

const USER_TCC: &str = "Library/Application Support/com.apple.TCC/TCC.db";
const SYSTEM_TCC: &str = "/Library/Application Support/com.apple.TCC/TCC.db";

const SYSTEM_SERVICES: &[&str] = &[
    "kTCCServiceSystemPolicyAllFiles",
    "kTCCServiceScreenCapture",
    "kTCCServiceDeveloperTool",
    "kTCCServiceAccessibility",
    "kTCCServicePostEvent",
    "kTCCServiceListenEvent",
];

/// Short name → `kTCCService*` plus Apple Settings `Privacy_*` URL tokens.
const SERVICE_ALIASES: &[(&str, &str)] = &[
    ("camera", "kTCCServiceCamera"),
    ("privacy_camera", "kTCCServiceCamera"),
    ("microphone", "kTCCServiceMicrophone"),
    ("mic", "kTCCServiceMicrophone"),
    ("privacy_microphone", "kTCCServiceMicrophone"),
    ("photos", "kTCCServicePhotos"),
    ("privacy_photos", "kTCCServicePhotos"),
    ("contacts", "kTCCServiceAddressBook"),
    ("addressbook", "kTCCServiceAddressBook"),
    ("privacy_contacts", "kTCCServiceAddressBook"),
    ("calendar", "kTCCServiceCalendar"),
    ("reminders", "kTCCServiceReminders"),
    ("bluetooth", "kTCCServiceBluetoothAlways"),
    ("location", "kTCCServiceLocation"),
    ("privacy_location", "kTCCServiceLocation"),
    ("full-disk", "kTCCServiceSystemPolicyAllFiles"),
    ("fda", "kTCCServiceSystemPolicyAllFiles"),
    ("files", "kTCCServiceSystemPolicyAllFiles"),
    ("privacy_allfiles", "kTCCServiceSystemPolicyAllFiles"),
    ("desktop", "kTCCServiceSystemPolicyDesktopFolder"),
    ("documents", "kTCCServiceSystemPolicyDocumentsFolder"),
    ("downloads", "kTCCServiceSystemPolicyDownloadsFolder"),
    ("screen", "kTCCServiceScreenCapture"),
    ("screen-recording", "kTCCServiceScreenCapture"),
    ("privacy_screencapture", "kTCCServiceScreenCapture"),
    ("accessibility", "kTCCServiceAccessibility"),
    ("privacy_accessibility", "kTCCServiceAccessibility"),
    ("input-monitoring", "kTCCServiceListenEvent"),
    ("apple-events", "kTCCServiceAppleEvents"),
    ("developer", "kTCCServiceDeveloperTool"),
    ("notifications", "kTCCServiceNotifications"),
    ("focus", "kTCCServiceFocusStatus"),
    ("media", "kTCCServiceMediaLibrary"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TccGrant {
    pub service: String,
    pub client: String,
    pub client_type: i64,
    pub auth_value: i64,
    pub last_modified: i64,
    pub scope: String,
}

impl TccGrant {
    pub fn allowed(&self) -> bool {
        self.auth_value == 2
    }

    pub fn key(&self) -> String {
        format!("grant:{}:{}", self.service, self.client)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivacyStatus {
    pub user_grants: Vec<TccGrant>,
    pub system_grants: Vec<TccGrant>,
    pub gatekeeper_assessments: bool,
}

pub fn services() -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    for (alias, service) in SERVICE_ALIASES {
        if alias.starts_with("privacy_") {
            continue;
        }
        if !out.iter().any(|(_, existing)| existing == service) {
            out.push((*alias, *service));
        }
    }
    out
}

pub fn resolve_service(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.starts_with("kTCCService") {
        return Ok(trimmed.to_owned());
    }
    let key = trimmed.to_ascii_lowercase().replace('-', "_");
    SERVICE_ALIASES
        .iter()
        .find(|(alias, _)| alias.replace('-', "_") == key)
        .map(|(_, service)| (*service).to_owned())
        .ok_or(Error::Unsupported("unknown TCC service alias"))
}

/// Maps `ss2://privacy?...` and Apple `x-apple.systempreferences:?Privacy_*`.
pub fn parse_request_url(url: &str) -> Option<(String, Option<String>)> {
    let url = url.trim();
    if let Some(rest) = url
        .strip_prefix("ss2://privacy?")
        .or_else(|| url.strip_prefix("ss2:privacy?"))
    {
        let mut service = None;
        let mut client = None;
        for part in rest.split('&') {
            let (key, value) = part.split_once('=')?;
            match key {
                "service" => service = Some(urlencoding_decode(value)),
                "client" | "bundle" | "path" => client = Some(urlencoding_decode(value)),
                _ => {}
            }
        }
        return service.map(|service| (service, client));
    }
    let lower = url.to_ascii_lowercase();
    if let Some(idx) = lower.find("privacy_") {
        let token = url[idx + "privacy_".len()..]
            .split(|c: char| c == '&' || c == '#' || c == ' ')
            .next()
            .unwrap_or_default();
        if token.is_empty() {
            return None;
        }
        let alias = format!("privacy_{}", token.to_ascii_lowercase());
        let service = resolve_service(&alias).ok()?;
        return Some((service, None));
    }
    None
}

fn urlencoding_decode(value: &str) -> String {
    let mut out = String::new();
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[i + 1..i + 3], 16) {
                out.push(byte as char);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { ' ' } else { value[i..].chars().next().unwrap_or(' ') });
        i += value[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    out
}

fn user_tcc_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    Ok(PathBuf::from(home).join(USER_TCC))
}

fn sqlite(path: &Path, sql: &str) -> Result<String> {
    let path = path.to_str().ok_or(Error::Unsupported("TCC path"))?;
    let output = Command::new("/usr/bin/sqlite3")
        .args([path, sql])
        .output()?;
    if !output.status.success() {
        return Err(Error::Database(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn sqlite_privileged(path: &Path, sql: &str) -> Result<String> {
    if fs::metadata(path)
        .map(|meta| meta.permissions().readonly())
        .unwrap_or(true)
        && !writable(path)
    {
        let path = path.display();
        let escaped_sql = sql.replace('"', "\\\"");
        let script = format!(
            "do shell script \"/usr/bin/sqlite3 '{path}' \\\"{escaped_sql}\\\"\" with administrator privileges"
        );
        let output = Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .output()?;
        if !output.status.success() {
            return Err(Error::Database(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    sqlite(path, sql)
}

fn writable(path: &Path) -> bool {
    fs::OpenOptions::new().append(true).open(path).is_ok()
}

fn parse_grants(text: &str, scope: &str) -> Vec<TccGrant> {
    let mut grants = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(5, '|');
        let (Some(service), Some(client), Some(kind), Some(auth), Some(modified)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        grants.push(TccGrant {
            service: service.to_owned(),
            client: client.to_owned(),
            client_type: kind.parse().unwrap_or(0),
            auth_value: auth.parse().unwrap_or(0),
            last_modified: modified.parse().unwrap_or(0),
            scope: scope.to_owned(),
        });
    }
    grants
}

fn load_db(path: &Path, scope: &str) -> Vec<TccGrant> {
    sqlite(
        path,
        "SELECT service, client, client_type, auth_value, last_modified FROM access;",
    )
    .ok()
    .map(|text| parse_grants(&text, scope))
    .unwrap_or_default()
}

pub fn get() -> Result<PrivacyStatus> {
    let user_grants = load_db(&user_tcc_path()?, "user");
    let system_grants = load_db(Path::new(SYSTEM_TCC), "system");
    Ok(PrivacyStatus {
        user_grants,
        system_grants,
        gatekeeper_assessments: gatekeeper_assessments(),
    })
}

pub fn pending(status: &PrivacyStatus) -> Vec<TccGrant> {
    status
        .user_grants
        .iter()
        .chain(status.system_grants.iter())
        .filter(|grant| !grant.allowed())
        .cloned()
        .collect()
}

pub fn gatekeeper_assessments() -> bool {
    output("/usr/sbin/spctl", &["--status"])
        .unwrap_or_default()
        .to_ascii_lowercase()
        .contains("enabled")
}

pub fn gatekeeper_assess(path: &str) -> Result<String> {
    let output = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--verbose=4", path])
        .output()?;
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    Ok(text)
}

pub fn quarantine_flags(path: &str) -> bool {
    Command::new("/usr/bin/xattr")
        .args(["-p", "com.apple.quarantine", path])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Settings' Open Anyway: drop quarantine, then register with `spctl`.
pub fn unblock(path: &str) -> Result<()> {
    if path.trim().is_empty() {
        return Err(Error::Unsupported("unblock path is empty"));
    }
    let status = Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine", path])
        .status()?;
    if !status.success() {
        return Err(Error::Database(
            "xattr could not remove com.apple.quarantine".into(),
        ));
    }
    let _ = Command::new("/usr/sbin/spctl")
        .args(["--add", "--label", "SS2", path])
        .status();
    Ok(())
}

fn backup_db(path: &Path) -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let dir = PathBuf::from(home).join("Library/Application Support/ss2/tcc-backups");
    fs::create_dir_all(&dir)?;
    let dest = dir.join(format!(
        "{}-{stamp}.db",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("TCC")
    ));
    fs::copy(path, &dest)?;
    Ok(dest)
}

fn sql_literal(value: &str) -> Result<String> {
    if value.is_empty()
        || !value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '_' | '-' | '/' | ' ' | ':' | '@' | '+' | ',')
        })
    {
        return Err(Error::Unsupported("TCC client/service has unsupported characters"));
    }
    Ok(value.replace('\'', "''"))
}

fn bundle_id(path: &str) -> Option<String> {
    let info = Path::new(path).join("Contents/Info.plist");
    plist::Value::from_file(info)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .and_then(|dictionary| {
            dictionary
                .get("CFBundleIdentifier")
                .and_then(plist::Value::as_string)
                .map(str::to_owned)
        })
}

pub fn resolve_client(raw: &str) -> (String, i64) {
    let raw = raw.trim();
    if raw.starts_with('/') {
        if raw.ends_with(".app") {
            if let Some(bundle) = bundle_id(raw) {
                return (bundle, 0);
            }
        }
        return (raw.to_owned(), 1);
    }
    (raw.to_owned(), 0)
}

fn db_for_service(service: &str) -> PathBuf {
    if SYSTEM_SERVICES.contains(&service) {
        PathBuf::from(SYSTEM_TCC)
    } else {
        user_tcc_path().unwrap_or_else(|_| PathBuf::from(SYSTEM_TCC))
    }
}

fn reload_tccd() {
    let _ = Command::new("/usr/bin/killall").args(["tccd"]).status();
}

pub fn set_grant(service: &str, client: &str, allow: bool) -> Result<()> {
    let service = resolve_service(service)?;
    let (client, client_type) = resolve_client(client);
    let path = db_for_service(&service);
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let _ = backup_db(&path)?;
    let service_sql = sql_literal(&service)?;
    let client_sql = sql_literal(&client)?;
    let auth = if allow { 2 } else { 0 };
    let sql = format!(
        "INSERT INTO access (service, client, client_type, auth_value, auth_reason, auth_version, \
         indirect_object_identifier, flags, last_modified) VALUES \
         ('{service_sql}', '{client_sql}', {client_type}, {auth}, 3, 1, 'UNUSED', 0, \
         CAST(strftime('%s','now') AS INTEGER)) \
         ON CONFLICT(service, client, client_type, indirect_object_identifier) DO UPDATE SET \
         auth_value=excluded.auth_value, last_modified=excluded.last_modified;"
    );
    let privileged = path.starts_with("/Library/");
    if privileged {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

pub fn handle_url(url: &str) -> Result<(String, Option<String>)> {
    parse_request_url(url).ok_or(Error::Unsupported("not a Privacy Settings or ss2:// URL"))
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    if let Some(rest) = key.strip_prefix("grant:") {
        let (service, client) = rest
            .split_once(':')
            .ok_or(Error::Unsupported("grant key is service:client"))?;
        return set_grant(service, client, matches!(next, "on" | "allow" | "1" | "true"));
    }
    if let Some(service) = key.strip_prefix("add:") {
        return set_grant(service, next, true);
    }
    match key {
        "add-client" => {
            let (service, client) = next
                .split_once(',')
                .ok_or(Error::Unsupported("add-client expects service,path-or-bundle"))?;
            set_grant(service, client, true)
        }
        "revoke" => {
            let (service, client) = next
                .split_once(',')
                .ok_or(Error::Unsupported("revoke expects service,path-or-bundle"))?;
            set_grant(service, client, false)
        }
        "unblock" => unblock(next),
        "handle-url" => {
            let (service, client) = handle_url(next)?;
            if let Some(client) = client {
                set_grant(&service, &client, true)
            } else {
                Ok(())
            }
        }
        _ => Err(Error::Unsupported("privacy field")),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_request_url, resolve_client, resolve_service};

    #[test]
    fn service_aliases_map_settings_urls() {
        assert_eq!(resolve_service("camera").unwrap(), "kTCCServiceCamera");
        assert_eq!(
            resolve_service("Privacy_AllFiles").unwrap(),
            "kTCCServiceSystemPolicyAllFiles"
        );
        assert_eq!(
            resolve_service("kTCCServiceMicrophone").unwrap(),
            "kTCCServiceMicrophone"
        );
    }

    #[test]
    fn request_url_parses_apple_and_ss2() {
        let (service, client) = parse_request_url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera",
        )
        .unwrap();
        assert_eq!(service, "kTCCServiceCamera");
        assert!(client.is_none());
        let (service, client) =
            parse_request_url("ss2://privacy?service=kTCCServiceMicrophone&client=com.foo.app")
                .unwrap();
        assert_eq!(service, "kTCCServiceMicrophone");
        assert_eq!(client.as_deref(), Some("com.foo.app"));
    }

    #[test]
    fn path_clients_keep_absolute_binaries() {
        let (client, kind) = resolve_client("/usr/local/bin/ffmpeg");
        assert_eq!(client, "/usr/local/bin/ffmpeg");
        assert_eq!(kind, 1);
        let (client, kind) = resolve_client("com.example.tool");
        assert_eq!(client, "com.example.tool");
        assert_eq!(kind, 0);
    }
}
