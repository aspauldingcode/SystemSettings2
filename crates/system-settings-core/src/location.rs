//! Location Services store.
//!
//! Location is **not** TCC. Settings' Location Services pane reads
//! `/var/db/locationd/clients.plist` for per-client authorization and the
//! `LocationServicesEnabled` key in
//! `/var/db/locationd/Library/Preferences/ByHost/com.apple.locationd.<UUID>.plist`
//! for the master switch. `Authorized` is tri-state by presence:
//!
//! | Store | Settings row |
//! | --- | --- |
//! | `Authorized = true` | Allow |
//! | no `Authorized` key | Ask Next Time Or When I Share |
//! | `Authorized = false` | Never |
//!
//! `locationd` owns both files, so writes go through the non-interactive
//! privileged path and then restart `locationd`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use plist::{Dictionary, Value};

use crate::{privileged, Error, Result};

pub const CLIENTS_PLIST: &str = "/var/db/locationd/clients.plist";
const BYHOST_DIR: &str = "/var/db/locationd/Library/Preferences/ByHost";
const GLOBAL_PREFIX: &str = "com.apple.locationd.";
const GLOBAL_NOT_BACKED_UP: &str = "com.apple.locationd.notbackedup.";

/// Settings' three-way choice for one client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Allow,
    Ask,
    Never,
}

impl Access {
    pub fn token(self) -> &'static str {
        match self {
            Access::Allow => "allow",
            Access::Ask => "ask",
            Access::Never => "never",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token.trim().to_ascii_lowercase().as_str() {
            "allow" | "on" | "true" | "1" => Some(Access::Allow),
            "ask" | "reset" | "prompt" => Some(Access::Ask),
            "never" | "off" | "deny" | "false" | "0" => Some(Access::Never),
            _ => None,
        }
    }
}

/// One row Settings can show under Location Services.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// Full `clients.plist` key, e.g. `<uuid>:icom.apple.Safari:`.
    pub key: String,
    pub bundle_id: Option<String>,
    /// Display name resolved from the bundle on disk, else the bundle id.
    pub name: String,
    pub path: Option<String>,
    pub access: Access,
    /// `isSystemService` entries belong under System Services, not the app list.
    pub system: bool,
    /// `SuppressShowingInSettings` entries are hidden by Settings.
    pub hidden: bool,
}

impl Client {
    pub fn public_key(&self) -> String {
        match &self.bundle_id {
            Some(bundle) if !bundle.is_empty() => format!("location:{bundle}"),
            _ => format!("location:{}", self.key),
        }
    }

    /// Read-only diagnostic token for one `isSystemService` store row.
    ///
    /// These rows are not per-app grants, so they cannot share `location:`.
    /// Apple's System Services sheet does **not** read this `Authorized` flag
    /// (see [`SYSTEM_SERVICE_ROWS`]); the token is a store diagnostic only.
    pub fn system_client_key(&self) -> String {
        format!("location-system-client:{}", self.key)
    }
}

/// One row Apple draws in the Location Services → System Services sheet.
///
/// The labels and AX identifiers were captured from the live sheet; they are
/// stable Settings English. The sheet's switch state is **not**
/// `clients.plist`'s `Authorized` flag: `locationd` holds the gating map in
/// memory and the appex promotes/demotes bundles through an entitled XPC
/// call, so a non-interactive crate write cannot reproduce it. These rows are
/// therefore report-only (`settings-only`) and every write is `Unsupported`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemServiceRow {
    /// Stable kebab-case token suffix.
    pub slug: &'static str,
    /// Settings English label.
    pub title: &'static str,
    /// AX identifier of the switch.
    pub ax_id: &'static str,
}

/// Nine toggles plus the Control Center location-icon option, in sheet order.
pub const SYSTEM_SERVICE_ROWS: &[SystemServiceRow] = &[
    SystemServiceRow {
        slug: "alerts-shortcuts-automations",
        title: "Alerts & Shortcuts Automations",
        ax_id: "Alerts & Shortcuts Automations_Toggle",
    },
    SystemServiceRow {
        slug: "suggestions-search",
        title: "Suggestions & Search",
        ax_id: "Suggestions & Search_Toggle",
    },
    SystemServiceRow {
        slug: "setting-time-zone",
        title: "Setting time zone",
        ax_id: "Setting time zone_Toggle",
    },
    SystemServiceRow {
        slug: "system-customization",
        title: "System customization",
        ax_id: "System customization_Toggle",
    },
    SystemServiceRow {
        slug: "significant-locations-routes",
        title: "Significant locations & routes",
        ax_id: "Significant locations & routes_Toggle",
    },
    SystemServiceRow {
        slug: "find-my-mac",
        title: "Find My Mac",
        ax_id: "Find My Mac_Toggle",
    },
    SystemServiceRow {
        slug: "home",
        title: "Home",
        ax_id: "Home_Toggle",
    },
    SystemServiceRow {
        slug: "networking-wireless",
        title: "Networking and wireless",
        ax_id: "Networking and wireless_Toggle",
    },
    SystemServiceRow {
        slug: "mac-analytics",
        title: "Mac Analytics",
        ax_id: "Mac Analytics_Toggle",
    },
    SystemServiceRow {
        slug: "control-center-location-icon",
        title: "Show location icon in Control Center",
        ax_id: "System_Services_CLMenu_Toggle",
    },
];

/// Settings' System Services rows, in sheet order.
pub fn system_service_rows() -> &'static [SystemServiceRow] {
    SYSTEM_SERVICE_ROWS
}

fn parse_error(context: &str, error: impl std::fmt::Display) -> Error {
    Error::Database(format!("{context}: {error}"))
}

fn read_plist(path: &Path) -> Result<Dictionary> {
    let value = Value::from_file(path).map_err(|e| parse_error("locationd plist", e))?;
    value
        .into_dictionary()
        .ok_or_else(|| Error::Database("locationd plist is not a dictionary".into()))
}

fn read_plist_privileged(path: &Path) -> Result<Dictionary> {
    let xml = privileged::output(
        "/usr/bin/plutil",
        &["-convert", "xml1", "-o", "-", &path.to_string_lossy()],
    )?;
    let value = Value::from_reader(std::io::Cursor::new(xml.into_bytes()))
        .map_err(|e| parse_error("locationd privileged plist", e))?;
    value
        .into_dictionary()
        .ok_or_else(|| Error::Database("locationd plist is not a dictionary".into()))
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

fn backup(path: &Path) -> Result<()> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let dir = PathBuf::from(home).join("Library/Application Support/ss2/location-backups");
    fs::create_dir_all(&dir)?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("clients.plist");
    let dest = dir.join(format!("{}-{name}", stamp()));
    if fs::copy(path, &dest).is_err() {
        // The ByHost global plist is 0600 `_locationd`; export XML as root.
        let xml = privileged::output(
            "/usr/bin/plutil",
            &["-convert", "xml1", "-o", "-", &path.to_string_lossy()],
        )?;
        fs::write(&dest, xml)?;
    }
    Ok(())
}

/// Serialize the dictionary to a temp file, then install it as `owner` with
/// `mode`. `install` keeps the atomic replace inside the privileged path.
fn write_privileged(path: &Path, dict: &Dictionary, owner: &str, mode: &str) -> Result<()> {
    let mut temp = std::env::temp_dir();
    temp.push(format!(
        "ss2-location-{}-{}.plist",
        std::process::id(),
        stamp()
    ));
    Value::Dictionary(dict.clone())
        .to_file_xml(&temp)
        .map_err(|e| parse_error("write locationd temp plist", e))?;
    let temp_s = temp.to_string_lossy().into_owned();
    let path_s = path.to_string_lossy().into_owned();
    let result = privileged::run(
        "/usr/bin/install",
        &["-o", owner, "-g", owner, "-m", mode, &temp_s, &path_s],
    );
    let _ = fs::remove_file(&temp);
    result
}

fn restart_locationd() {
    let _ = privileged::run("/usr/bin/killall", &["locationd"]);
}

/// The master switch is cached by the `_locationd` cfprefsd instance. Restart
/// `locationd` first, then `cfprefsd`, or the daemon starts from the stale
/// cached value and the file write is ignored.
fn restart_global_locationd() {
    let _ = privileged::run("/usr/bin/killall", &["locationd"]);
    std::thread::sleep(std::time::Duration::from_millis(700));
    let _ = privileged::run("/usr/bin/killall", &["cfprefsd"]);
}

fn global_plists() -> Result<Vec<PathBuf>> {
    // ByHost is 0700 `_locationd`, so the user cannot enumerate it directly.
    let names = match privileged::output("/bin/ls", &["-1", BYHOST_DIR]) {
        Ok(text) => text,
        Err(_) => fs::read_dir(BYHOST_DIR)
            .map_err(|e| parse_error("read locationd ByHost", e))?
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let mut paths = Vec::new();
    for name in names.lines() {
        let name = name.trim();
        if name.starts_with(GLOBAL_PREFIX) && name.ends_with(".plist") {
            paths.push(Path::new(BYHOST_DIR).join(name));
        }
    }
    // `notbackedup` holds only the master switch and is the copy Settings
    // flips; read it first.
    paths.sort_by_key(|path| {
        !path
            .file_name()
            .and_then(|value| value.to_str())
            .map(|name| name.starts_with(GLOBAL_NOT_BACKED_UP))
            .unwrap_or(false)
    });
    if paths.is_empty() {
        return Err(Error::Unsupported("locationd ByHost preference not found"));
    }
    Ok(paths)
}

/// Master "Location Services" switch as `locationd` reports it.
///
/// The plist is only a cache. Ask CoreLocation first so a stale or
/// unauthenticated file write is never reported as the live state.
pub fn global_enabled() -> Option<bool> {
    if let Some(live) = live_global_enabled() {
        return Some(live);
    }
    for path in global_plists().ok()? {
        let dict = read_plist_privileged(&path).ok()?;
        if let Some(on) = dict
            .get("LocationServicesEnabled")
            .and_then(Value::as_boolean)
        {
            return Some(on);
        }
    }
    None
}

fn live_global_enabled() -> Option<bool> {
    // Same sidecar contract as the other helpers: runtime env first, then the
    // `build.rs` copy, then a sibling binary (crate2nix skips build.rs).
    let helper = crate::user_store::sidecar_helper(
        "SS2_LOCREAD_HELPER",
        option_env!("SS2_LOCREAD_HELPER"),
        "ss2-locread",
    )?;
    let output = std::process::Command::new(helper).output().ok()?;
    if !output.status.success() {
        return None;
    }
    match String::from_utf8_lossy(&output.stdout).trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

pub fn set_global_enabled(on: bool) -> Result<()> {
    let paths = global_plists()?;
    for path in &paths {
        let mut dict = read_plist_privileged(path)?;
        dict.insert("LocationServicesEnabled".into(), Value::Boolean(on));
        backup(path)?;
        write_privileged(path, &dict, "_locationd", "600")?;
    }
    restart_global_locationd();
    // Settings requires administrator authorization for this switch. Verify
    // the daemon accepted the write instead of trusting the cache file.
    for _ in 0..80 {
        if global_enabled() == Some(on) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err(Error::Unsupported(
        "locationd did not accept the master switch; administrator authorization is required",
    ))
}

fn bundle_display_name(bundle_path: &str) -> Option<String> {
    let path = Path::new(bundle_path);
    let extension = path.extension().and_then(|value| value.to_str());
    let info = match extension {
        Some("app" | "bundle") => path.join("Contents/Info.plist"),
        // A framework keeps its Info.plist under Resources.
        Some("framework") => path.join("Resources/Info.plist"),
        _ => {
            // Executable path: walk up to the enclosing .app.
            let mut cursor = path.parent();
            let mut found = None;
            while let Some(dir) = cursor {
                if dir.extension().and_then(|value| value.to_str()) == Some("app") {
                    found = Some(dir.join("Contents/Info.plist"));
                    break;
                }
                cursor = dir.parent();
            }
            found?
        }
    };
    let value = Value::from_file(info).ok()?.into_dictionary()?;
    value
        .get("CFBundleDisplayName")
        .or_else(|| value.get("CFBundleName"))
        .and_then(Value::as_string)
        .map(str::to_owned)
}

/// System-service keys embed their bundle/framework path as `p/System/...`
/// segments because those rows carry no `BundlePath`/`Executable`.
fn key_paths(key: &str) -> Vec<String> {
    key.split(':')
        .filter_map(|part| part.strip_prefix("p/").map(|path| format!("/{path}")))
        .collect()
}

/// First path in a system-service key that resolves a bundle display name.
fn key_display_name(key: &str) -> Option<String> {
    key_paths(key)
        .iter()
        .find_map(|path| bundle_display_name(path))
}

/// Build one row from a `clients.plist` entry. `Authorized` is tri-state by
/// presence: `true` Allow, `false` Never, missing Ask.
pub fn client_from_entry(key: &str, entry: &Dictionary) -> Client {
    let bundle_id = entry
        .get("BundleId")
        .and_then(Value::as_string)
        .map(str::to_owned);
    let path = entry
        .get("BundlePath")
        .or_else(|| entry.get("Executable"))
        .and_then(Value::as_string)
        .map(str::to_owned);
    let access = match entry.get("Authorized").and_then(Value::as_boolean) {
        Some(true) => Access::Allow,
        Some(false) => Access::Never,
        None => Access::Ask,
    };
    let system = entry
        .get("isSystemService")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    let hidden = entry
        .get("SuppressShowingInSettings")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    let name = path
        .as_deref()
        .and_then(bundle_display_name)
        .or_else(|| key_display_name(key))
        .or_else(|| bundle_id.clone())
        .or_else(|| path.clone())
        .or_else(|| {
            key_paths(key).last().map(|path| {
                Path::new(path)
                    .file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or(path)
                    .to_owned()
            })
        })
        .unwrap_or_else(|| key.to_owned());
    Client {
        key: key.to_owned(),
        bundle_id,
        name,
        path,
        access,
        system,
        hidden,
    }
}

/// Every client in the store, apps and system services included.
pub fn clients() -> Result<Vec<Client>> {
    let dict = read_plist(Path::new(CLIENTS_PLIST))?;
    let mut out = Vec::new();
    for (key, value) in dict.iter() {
        let Some(entry) = value.as_dictionary() else {
            continue;
        };
        out.push(client_from_entry(key, entry));
    }
    out.sort_by(|a, b| {
        a.system
            .cmp(&b.system)
            .then_with(|| a.hidden.cmp(&b.hidden))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
            .then_with(|| a.key.cmp(&b.key))
    });
    // The same bundle can appear under more than one storage token. Keep the
    // row Settings shows (the visible one) and drop the duplicate.
    out.dedup_by(|a, b| match (&a.bundle_id, &b.bundle_id) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    });
    Ok(out)
}

/// App rows Settings shows, system services excluded.
pub fn visible_clients() -> Vec<Client> {
    clients()
        .unwrap_or_default()
        .into_iter()
        .filter(|client| !client.system && !client.hidden)
        .collect()
}

/// Rows in `clients.plist` flagged `isSystemService`.
///
/// This is the store view, not Apple's nine-row sheet. Settings hides these
/// under System Services and reads the switch state from `locationd`'s
/// in-memory gating map, not from `Authorized`. Keep the rows as read-only
/// diagnostics; [`SYSTEM_SERVICE_ROWS`] is the user-facing sheet.
pub fn system_clients() -> Vec<Client> {
    let mut out: Vec<Client> = clients()
        .unwrap_or_default()
        .into_iter()
        .filter(|client| client.system && !client.hidden)
        .collect();
    out.dedup_by(|left, right| left.name == right.name);
    out
}

fn find_keys(dict: &Dictionary, target: &str) -> Vec<String> {
    if dict.contains_key(target) {
        return vec![target.to_owned()];
    }
    let target = target.trim();
    let mut keys = Vec::new();
    for (key, value) in dict.iter() {
        let Some(entry) = value.as_dictionary() else {
            continue;
        };
        if entry.get("BundleId").and_then(Value::as_string) == Some(target)
            || entry.get("BundlePath").and_then(Value::as_string) == Some(target)
            || entry.get("Executable").and_then(Value::as_string) == Some(target)
        {
            keys.push(key.clone());
        }
    }
    keys
}

/// Set one client's three-way choice. Ask removes `Authorized` so locationd
/// returns the app to prompt state instead of denying it.
pub fn set_access(client: &str, access: Access) -> Result<()> {
    let path = Path::new(CLIENTS_PLIST);
    let mut dict = read_plist(path)?;
    let mut keys = find_keys(&dict, client);
    if keys.is_empty() {
        // Settings' "Add" picker registers a client that has not requested
        // location yet. Create the row so the choice is visible.
        if client.trim().is_empty() {
            return Err(Error::Unsupported("location client is empty"));
        }
        let mut entry = Dictionary::new();
        entry.insert("BundleId".into(), Value::String(client.to_owned()));
        entry.insert("Registered".into(), Value::Boolean(true));
        let key = format!("ss2:{}:", client);
        dict.insert(key.clone(), Value::Dictionary(entry));
        keys.push(key);
    }
    for key in &keys {
        let Some(entry) = dict.get_mut(key).and_then(Value::as_dictionary_mut) else {
            continue;
        };
        match access {
            Access::Allow => {
                entry.insert("Authorized".into(), Value::Boolean(true));
            }
            Access::Never => {
                entry.insert("Authorized".into(), Value::Boolean(false));
            }
            Access::Ask => {
                entry.remove("Authorized");
            }
        }
    }
    backup(path)?;
    write_privileged(path, &dict, "_locationd", "644")?;
    restart_locationd();
    Ok(())
}

/// Register a new app row when Settings' "Add" picker is used. `locationd`
/// normally registers on first request; we only add the visible entry so the
/// row can be flipped immediately.
pub fn add_client(bundle_id: &str) -> Result<()> {
    if bundle_id.trim().is_empty() {
        return Err(Error::Unsupported("location bundle id is empty"));
    }
    let path = Path::new(CLIENTS_PLIST);
    let mut dict = read_plist(path)?;
    if !find_keys(&dict, bundle_id).is_empty() {
        return Ok(());
    }
    let mut entry = Dictionary::new();
    entry.insert("BundleId".into(), Value::String(bundle_id.to_owned()));
    entry.insert("Registered".into(), Value::Boolean(true));
    entry.insert("Authorized".into(), Value::Boolean(true));
    let key = format!("ss2:{}:", bundle_id);
    dict.insert(key, Value::Dictionary(entry));
    backup(path)?;
    write_privileged(path, &dict, "_locationd", "644")?;
    restart_locationd();
    Ok(())
}

/// `(bundle, access)` summary for callers that do not need the full row.
pub fn access_map() -> HashMap<String, Access> {
    clients()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|client| client.bundle_id.map(|bundle| (bundle, client.access)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(bundle: &str, authorized: Option<bool>) -> Dictionary {
        let mut entry = Dictionary::new();
        entry.insert("BundleId".into(), Value::String(bundle.into()));
        entry.insert(
            "BundlePath".into(),
            Value::String(format!("/Applications/{bundle}.app")),
        );
        if let Some(value) = authorized {
            entry.insert("Authorized".into(), Value::Boolean(value));
        }
        entry
    }

    #[test]
    fn authorized_presence_is_tri_state() {
        let allow = client_from_entry("k1", &entry("com.example.allow", Some(true)));
        assert_eq!(allow.access, Access::Allow);
        let never = client_from_entry("k2", &entry("com.example.never", Some(false)));
        assert_eq!(never.access, Access::Never);
        let ask = client_from_entry("k3", &entry("com.example.ask", None));
        assert_eq!(ask.access, Access::Ask);
    }

    #[test]
    fn system_and_hidden_flags_are_read() {
        let mut value = entry("com.apple.example", Some(true));
        value.insert("isSystemService".into(), Value::Boolean(true));
        value.insert("SuppressShowingInSettings".into(), Value::Boolean(true));
        let client = client_from_entry("root:p/System/Library/Example.bundle", &value);
        assert!(client.system);
        assert!(client.hidden);
    }

    #[test]
    fn system_service_keys_embed_their_paths() {
        let paths = key_paths("root:p/System/Library/LocationBundles/TimeZone.bundle:");
        assert_eq!(
            paths,
            vec!["/System/Library/LocationBundles/TimeZone.bundle".to_owned()]
        );
        let mut value = entry("com.apple.example", Some(true));
        value.remove("BundlePath");
        value.insert("isSystemService".into(), Value::Boolean(true));
        let client = client_from_entry(
            "root:p/System/Library/LocationBundles/TimeZone.bundle:",
            &value,
        );
        assert_eq!(client.name, "Time Zone & System Customization");
        assert_eq!(
            client.system_client_key(),
            "location-system-client:root:p/System/Library/LocationBundles/TimeZone.bundle:"
        );
    }

    #[test]
    fn system_service_rows_are_unique_and_kebab() {
        assert_eq!(system_service_rows().len(), 10);
        let mut slugs: Vec<&str> = system_service_rows().iter().map(|row| row.slug).collect();
        let before = slugs.len();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), before);
        for row in system_service_rows() {
            assert!(
                row.slug
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{} is not kebab-case",
                row.slug
            );
            assert!(!row.title.is_empty());
            assert!(row.ax_id.ends_with("_Toggle"));
        }
    }

    #[test]
    fn public_key_prefers_bundle_id() {
        let client = client_from_entry("uuid:icom.example:", &entry("com.example", None));
        assert_eq!(client.public_key(), "location:com.example");
    }

    #[test]
    fn access_tokens_cover_settings_and_public_aliases() {
        for token in ["allow", "on", "true", "1"] {
            assert_eq!(Access::from_token(token), Some(Access::Allow));
        }
        for token in ["ask", "reset", "prompt"] {
            assert_eq!(Access::from_token(token), Some(Access::Ask));
        }
        for token in ["never", "off", "deny", "false", "0"] {
            assert_eq!(Access::from_token(token), Some(Access::Never));
        }
        assert_eq!(Access::from_token("maybe"), None);
        assert_eq!(Access::Allow.token(), "allow");
        assert_eq!(Access::Ask.token(), "ask");
        assert_eq!(Access::Never.token(), "never");
    }
}
