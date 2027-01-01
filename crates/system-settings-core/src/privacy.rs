//! Privacy & Security — TCC grants, Settings-URL requests, Gatekeeper unblock.
//!
//! User `TCC.db` is the inventory Settings shows for Camera/Mic/Photos-style
//! services. Full Disk Access / Screen Recording / Accessibility live in the
//! root-owned system database. Writes backup first, then `INSERT OR REPLACE`,
//! then reload `tccd`. Gatekeeper "Open Anyway" is quarantine xattr removal
//! plus `spctl --add` when assessments stay enabled.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::user_store::output;
use crate::{prefs, privileged, Error, Result};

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

/// Location Services lives in `locationd`, not `TCC.db`. Every TCC-shaped
/// entry point routes to the location store instead of writing a fake grant.
fn is_location_service(service: &str) -> bool {
    matches!(service, "kTCCServiceLocation" | "kTCCServiceLiverpool")
}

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
    ("privacy_listenevent", "kTCCServiceListenEvent"),
    ("apple-events", "kTCCServiceAppleEvents"),
    ("privacy_automation", "kTCCServiceAppleEvents"),
    ("developer", "kTCCServiceDeveloperTool"),
    ("privacy_devtools", "kTCCServiceDeveloperTool"),
    ("notifications", "kTCCServiceNotifications"),
    ("focus", "kTCCServiceFocusStatus"),
    ("privacy_focus", "kTCCServiceFocusStatus"),
    ("media", "kTCCServiceMediaLibrary"),
    ("privacy_media", "kTCCServiceMediaLibrary"),
    ("home", "kTCCServiceWillow"),
    ("privacy_homekit", "kTCCServiceWillow"),
    ("speech", "kTCCServiceSpeechRecognition"),
    ("privacy_speechrecognition", "kTCCServiceSpeechRecognition"),
    ("privacy_calendars", "kTCCServiceCalendar"),
    ("privacy_locationservices", "kTCCServiceLocation"),
    ("motion", "kTCCServiceMotion"),
    ("local-network", "kTCCServiceLocalNetwork"),
    ("automation", "kTCCServiceAppleEvents"),
    ("pasteboard", "kTCCServicePasteboard"),
    ("privacy_pasteboard", "kTCCServicePasteboard"),
    ("passkeys", "kTCCServiceWebBrowserPublicKeyCredential"),
    ("privacy_passkeyaccess", "kTCCServiceWebBrowserPublicKeyCredential"),
    ("app-management", "kTCCServiceSystemPolicyAppBundles"),
    ("privacy_appbundles", "kTCCServiceSystemPolicyAppBundles"),
    ("remote-desktop", "kTCCServiceRemoteDesktop"),
    ("privacy_remotedesktop", "kTCCServiceRemoteDesktop"),
    ("network-volumes", "kTCCServiceSystemPolicyNetworkVolumes"),
    (
        "removable-volumes",
        "kTCCServiceSystemPolicyRemovableVolumes",
    ),
];

/// One Privacy & Security list row, titles copied from
/// `SecurityPrivacyExtension` `Localizable.loctable` (`en`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionGroup {
    pub title: &'static str,
    pub summary: &'static str,
    pub services: &'static [&'static str],
    pub add_alias: Option<&'static str>,
}

/// Settings sidebar / inner-pane order from `TCCServiceList.plist`.
pub const PERMISSION_GROUPS: &[PermissionGroup] = &[
    PermissionGroup {
        title: "Location Services",
        summary: "Allow the applications and services below to determine your location.",
        services: &["kTCCServiceLocation", "kTCCServiceLiverpool"],
        add_alias: Some("location"),
    },
    PermissionGroup {
        title: "Contacts",
        summary: "Allow the applications below to access your contacts.",
        services: &["kTCCServiceAddressBook"],
        add_alias: Some("contacts"),
    },
    PermissionGroup {
        title: "Calendars",
        summary: "Allow the applications below to access your calendars.",
        services: &["kTCCServiceCalendar"],
        add_alias: Some("calendar"),
    },
    PermissionGroup {
        title: "Reminders",
        summary: "Allow the applications below to access your reminders.",
        services: &["kTCCServiceReminders"],
        add_alias: Some("reminders"),
    },
    PermissionGroup {
        title: "Photos",
        summary: "Allow the applications below to access your photos.",
        services: &["kTCCServicePhotos", "kTCCServicePhotosAdd"],
        add_alias: Some("photos"),
    },
    PermissionGroup {
        title: "Bluetooth",
        summary: "Allow the applications below to use Bluetooth.",
        services: &[
            "kTCCServiceBluetoothAlways",
            "kTCCServiceBluetoothWhileInUse",
            "kTCCServiceBluetoothPeripheral",
        ],
        add_alias: Some("bluetooth"),
    },
    PermissionGroup {
        title: "Local Network",
        summary: "Allow the applications below to find and communicate with devices on your local network.",
        services: &["kTCCServiceLocalNetwork"],
        add_alias: Some("local-network"),
    },
    PermissionGroup {
        title: "Microphone",
        summary: "Allow the applications below to access your microphone.",
        services: &["kTCCServiceMicrophone"],
        add_alias: Some("microphone"),
    },
    PermissionGroup {
        title: "Camera",
        summary: "Allow the applications below to access your camera.",
        services: &["kTCCServiceCamera"],
        add_alias: Some("camera"),
    },
    PermissionGroup {
        title: "Motion & Fitness",
        summary: "Allow the applications below to access your motion and fitness activity.",
        services: &["kTCCServiceMotion"],
        add_alias: Some("motion"),
    },
    PermissionGroup {
        title: "Home",
        summary: "Allow the applications below to access home data.",
        services: &["kTCCServiceWillow"],
        add_alias: Some("home"),
    },
    PermissionGroup {
        title: "Speech Recognition",
        summary: "Allow the applications below to access speech recognition. Speech recognition sends recorded voice to Apple to process your requests.",
        services: &["kTCCServiceSpeechRecognition"],
        add_alias: Some("speech"),
    },
    PermissionGroup {
        title: "Media & Apple Music",
        summary: "Allow the applications below to access Apple Music, your music and video activity, and your media library.",
        services: &["kTCCServiceMediaLibrary"],
        add_alias: Some("media"),
    },
    PermissionGroup {
        title: "Files & Folders",
        summary: "Allow the applications below to access files and folders.",
        services: &[
            "kTCCServiceSystemPolicyDesktopFolder",
            "kTCCServiceSystemPolicyDocumentsFolder",
            "kTCCServiceSystemPolicyDownloadsFolder",
            "kTCCServiceSystemPolicyNetworkVolumes",
            "kTCCServiceSystemPolicyRemovableVolumes",
            // Golden Gate's combined Files & Folders category also covers
            // `SystemPolicyAppData` ("other app data" in
            // `FILE_ACCESS_COMBINED_SUMMARY`); the appex provider adds the
            // `SystemPolicyAppDataDetailed` variant beside the folder services.
            "kTCCServiceSystemPolicyAppData",
        ],
        add_alias: Some("documents"),
    },
    PermissionGroup {
        title: "Full Disk Access",
        summary: "Allow the applications below to access data like Mail, Messages, Safari, Home, Time Machine backups, and certain administrative settings for all users on this Mac.",
        services: &["kTCCServiceSystemPolicyAllFiles"],
        add_alias: Some("full-disk"),
    },
    PermissionGroup {
        title: "Focus",
        summary: "Allow the applications below to see and share your Focus status.",
        services: &["kTCCServiceFocusStatus"],
        add_alias: Some("focus"),
    },
    PermissionGroup {
        // Golden Gate's `Localizable.loctable` maps key `ACCESSIBILITY` to this
        // title (the appex's `TCCServiceAccessibility` class supplies it), while
        // the AX navigator stays `Device Control and Data Access_Navigator` and
        // the URL token stays `Privacy_Accessibility`. This is the renamed
        // Accessibility category, not a separate row.
        title: "Device Control and Data Access",
        summary: "Allow the applications below to control your computer.",
        services: &["kTCCServiceAccessibility", "kTCCServicePostEvent"],
        add_alias: Some("accessibility"),
    },
    PermissionGroup {
        title: "Input Monitoring",
        summary: "Allow the applications below to monitor input from your keyboard even while using other applications.",
        services: &["kTCCServiceListenEvent"],
        add_alias: Some("input-monitoring"),
    },
    PermissionGroup {
        title: "Remote Desktop",
        summary: "Allow applications to access the contents of your screen and audio through Remote Desktop.",
        services: &["kTCCServiceRemoteDesktop"],
        add_alias: Some("remote-desktop"),
    },
    PermissionGroup {
        title: "Screen & System Audio Recording",
        summary: "Allow the applications below to record the content of your screen and audio, even while using other applications.",
        services: &["kTCCServiceScreenCapture", "kTCCServiceAudioCapture"],
        add_alias: Some("screen-recording"),
    },
    PermissionGroup {
        title: "Passkeys Access for Web Browsers",
        summary: "Allow the applications below to see which websites and applications you have saved passkeys for.",
        services: &["kTCCServiceWebBrowserPublicKeyCredential"],
        add_alias: Some("passkeys"),
    },
    PermissionGroup {
        title: "Automation",
        summary: "Allow the applications below to control other applications. This will provide access to documents and data in those applications, and to perform actions with them.",
        services: &["kTCCServiceAppleEvents"],
        add_alias: Some("automation"),
    },
    PermissionGroup {
        title: "App Management",
        summary: "Allow the applications below to update or delete other applications.",
        services: &["kTCCServiceSystemPolicyAppBundles"],
        add_alias: Some("app-management"),
    },
    PermissionGroup {
        title: "Developer Tools",
        summary: "Allow the applications below to run software locally that does not meet the system’s security policy.",
        services: &["kTCCServiceDeveloperTool"],
        add_alias: Some("developer"),
    },
    PermissionGroup {
        title: "Paste from Other Apps",
        summary: "Allow the applications below to access pasteboard contents from other applications at any time.",
        services: &["kTCCServicePasteboard"],
        add_alias: Some("pasteboard"),
    },
];

/// Settings-identical short title for a `kTCCService*` row.
pub fn service_title(service: &str) -> &'static str {
    group_for_service(service)
        .map(|group| group.title)
        .unwrap_or("Privacy")
}

pub fn service_summary(service: &str) -> &'static str {
    group_for_service(service)
        .map(|group| group.summary)
        .unwrap_or("")
}

pub fn group_for_service(service: &str) -> Option<&'static PermissionGroup> {
    PERMISSION_GROUPS
        .iter()
        .find(|group| group.services.iter().any(|item| *item == service))
}

/// Files & Folders / Screen inner labels from the same loctable.
pub fn service_scope_label(service: &str) -> Option<&'static str> {
    Some(match service {
        "kTCCServiceSystemPolicyDesktopFolder" => "Desktop Folder",
        "kTCCServiceSystemPolicyDocumentsFolder" => "Documents Folder",
        "kTCCServiceSystemPolicyDownloadsFolder" => "Downloads Folder",
        "kTCCServiceSystemPolicyNetworkVolumes" => "Network Volumes",
        "kTCCServiceSystemPolicyRemovableVolumes" => "Removable Volumes",
        "kTCCServiceSystemPolicyAppData" => "App Data",
        "kTCCServicePhotosAdd" => "Add Only Access",
        "kTCCServiceAudioCapture" => "System Audio Recording",
        "kTCCServiceScreenCapture" => "Screen Recording",
        _ => return None,
    })
}

fn bundle_display_name(app: &Path) -> Option<String> {
    let info = app.join("Contents/Info.plist");
    let dictionary = plist::Value::from_file(info)
        .ok()
        .and_then(plist::Value::into_dictionary)?;
    dictionary
        .get("CFBundleDisplayName")
        .or_else(|| dictionary.get("CFBundleName"))
        .and_then(plist::Value::as_string)
        .map(str::to_owned)
}

fn app_name_index() -> &'static HashMap<String, String> {
    static INDEX: OnceLock<HashMap<String, String>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::new();
        let mut roots = vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/Applications/Utilities"),
            PathBuf::from("/System/Applications"),
            PathBuf::from("/System/Applications/Utilities"),
            PathBuf::from("/System/Library/CoreServices"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join("Applications"));
        }
        for root in roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("app") {
                    continue;
                }
                let Some(path_str) = path.to_str() else {
                    continue;
                };
                let Some(id) = bundle_id(path_str) else {
                    continue;
                };
                if let Some(name) = bundle_display_name(&path) {
                    map.insert(id, name);
                }
            }
        }
        map
    })
}

fn path_display_name(path: &str) -> String {
    let path = Path::new(path);
    for ancestor in path.ancestors() {
        if ancestor.extension().and_then(|ext| ext.to_str()) == Some("app") {
            if let Some(name) = bundle_display_name(ancestor) {
                return name;
            }
            return ancestor
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
        }
    }
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// LaunchServices / bundle display name Settings shows in the app list.
pub fn client_display_name(client: &str) -> String {
    let client = client.trim();
    if client.starts_with('/') {
        return path_display_name(client);
    }
    if let Some(name) = app_name_index().get(client) {
        return name.clone();
    }
    client
        .rsplit('.')
        .next()
        .filter(|part| !part.is_empty())
        .unwrap_or(client)
        .to_string()
}

/// Settings hides Apple daemons that are not LaunchServices apps.
pub fn settings_visible_client(client: &str) -> bool {
    let client = client.trim();
    if client.is_empty() {
        return false;
    }
    if client.starts_with('/') || !client.starts_with("com.apple.") {
        return true;
    }
    app_name_index().contains_key(client)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TccGrant {
    pub service: String,
    pub client: String,
    pub client_type: i64,
    pub auth_value: i64,
    pub last_modified: i64,
    pub scope: String,
    /// Stored `access.csreq`: the code requirement `tccd` pins to this grant.
    /// `None` means the row is unpinned and matches any binary with the same
    /// identifier. `Some` is the raw requirement blob Settings wrote.
    pub code_requirement: Option<Vec<u8>>,
    /// `access.indirect_object_identifier` when it is not the `UNUSED`
    /// placeholder. Automation rows name the controlled app here.
    pub indirect_object: Option<String>,
    /// `access.indirect_object_identifier_type`. `0` is a bundle identifier on
    /// this OS; automation's target is stored that way.
    pub indirect_object_type: i64,
    /// `access.indirect_object_code_identity`: the controlled app's own code
    /// requirement. Settings needs it to render and enforce the pair; a row
    /// without it is invisible in the Automation pane.
    pub indirect_identity: Option<Vec<u8>>,
}

/// TCC `access.auth_value`.
///
/// `tccd` uses `0` for an explicit deny, `1` for an undecided request
/// (preflight only), `2` for allow and `3` for a limited grant (for example
/// Photos). A denied row is **not** a pending request: it is a recorded
/// decision. `pending()` therefore keeps only `auth_value == 1`.
pub const TCC_AUTH_DENIED: i64 = 0;
pub const TCC_AUTH_UNKNOWN: i64 = 1;
pub const TCC_AUTH_ALLOWED: i64 = 2;
pub const TCC_AUTH_LIMITED: i64 = 3;

impl TccGrant {
    pub fn allowed(&self) -> bool {
        self.auth_value == TCC_AUTH_ALLOWED
    }

    pub fn denied(&self) -> bool {
        self.auth_value == TCC_AUTH_DENIED
    }

    pub fn limited(&self) -> bool {
        self.auth_value == TCC_AUTH_LIMITED
    }

    /// A preflight/undecided row. Settings only prompts for these; it does not
    /// list a user's recorded denials as "pending".
    pub fn undetermined(&self) -> bool {
        self.auth_value == TCC_AUTH_UNKNOWN
    }

    pub fn key(&self) -> String {
        match &self.indirect_object {
            Some(target) if self.service == "kTCCServiceAppleEvents" => {
                automation_key(&self.client, target)
            }
            _ => format!("grant:{}:{}", self.service, self.client),
        }
    }

    /// Whether Settings' Automation pane would list this pair.
    ///
    /// `tccd`/the privacy appex drops indirect-object records whose
    /// `indirect_object_code_identity` is missing, so a bare `access` row is
    /// not enough to represent an Automation grant.
    pub fn automation_visible(&self) -> bool {
        self.service == "kTCCServiceAppleEvents"
            && self.indirect_object.is_some()
            && self.indirect_identity.is_some()
    }

    /// `true` when the row carries a stored code requirement.
    pub fn pinned(&self) -> bool {
        self.code_requirement
            .as_ref()
            .is_some_and(|blob| !blob.is_empty())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeRequirementState {
    /// Stored blob decodes to the client's current designated requirement.
    Match,
    /// The executable was re-signed after the grant; `tccd` no longer accepts it.
    Stale,
    /// Row exists but has no `csreq`, so any binary with that identifier matches.
    Unpinned,
    /// Row/client/requirement could not be resolved.
    Unknown,
}

impl CodeRequirementState {
    pub fn token(self) -> &'static str {
        match self {
            Self::Match => "match",
            Self::Stale => "stale",
            Self::Unpinned => "unpinned",
            Self::Unknown => "unknown",
        }
    }
}

/// Aggregate result of verifying every stored TCC code requirement.
///
/// This is deliberately an explicit diagnostic (`ss2 get privacy tcc-csreq-report`)
/// rather than part of `PrivacyStatus`: it runs `csreq` and `codesign` once per
/// grant, so a normal read must not pay for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeRequirementRow {
    pub service: String,
    pub client: String,
    pub state: CodeRequirementState,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeRequirementReport {
    pub matched: usize,
    pub stale: usize,
    pub unpinned: usize,
    pub unknown: usize,
    /// Per-grant detail so a caller can name the stale clients.
    pub rows: Vec<CodeRequirementRow>,
}

impl CodeRequirementReport {
    pub fn total(&self) -> usize {
        self.matched + self.stale + self.unpinned + self.unknown
    }

    fn record(&mut self, service: &str, client: &str, state: CodeRequirementState) {
        match state {
            CodeRequirementState::Match => self.matched += 1,
            CodeRequirementState::Stale => self.stale += 1,
            CodeRequirementState::Unpinned => self.unpinned += 1,
            CodeRequirementState::Unknown => self.unknown += 1,
        }
        self.rows.push(CodeRequirementRow {
            service: service.to_owned(),
            client: client.to_owned(),
            state,
        });
    }
}

/// Verify every grant in the user and system TCC databases.
///
/// The databases are read with the same `load_db` path `get()` uses, so a
/// missing user database contributes no rows instead of failing the report.
pub fn code_requirement_report() -> CodeRequirementReport {
    let mut report = CodeRequirementReport::default();
    let user_path = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(USER_TCC))
        .unwrap_or_default();
    for grant in load_db(&user_path, "user")
        .into_iter()
        .chain(load_db(Path::new(SYSTEM_TCC), "system"))
    {
        let state = code_requirement_state_for_grant(&grant);
        report.record(&grant.service, &grant.client, state);
    }
    report
}

fn code_requirement_state_for_grant(grant: &TccGrant) -> CodeRequirementState {
    match grant.code_requirement.as_deref() {
        None | Some([]) => CodeRequirementState::Unpinned,
        Some(stored) => requirement_state(&grant.client, stored),
    }
}

/// Collapse whitespace so `codesign`'s printed requirement and the stored
/// blob's `csreq -t` rendering compare equal.
fn normalize_requirement(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn requirement_text_from_blob(bytes: &[u8]) -> Option<String> {
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "ss2-csreq-read-{}-{}.bin",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.subsec_nanos())
            .unwrap_or(0)
    ));
    fs::write(&path, bytes).ok()?;
    let output = Command::new("/usr/bin/csreq")
        .args(["-r", path.to_str()?, "-t"])
        .output()
        .ok();
    let _ = fs::remove_file(&path);
    let output = output?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Compare the stored `csreq` for one grant with the client's current
/// designated requirement.
pub fn code_requirement_state(service: &str, client: &str) -> CodeRequirementState {
    let (client, client_type) = resolve_client(client);
    let Ok(path) = db_for_service(service) else {
        return CodeRequirementState::Unknown;
    };
    let Ok(service_sql) = sql_literal(service) else {
        return CodeRequirementState::Unknown;
    };
    let Ok(client_sql) = sql_literal(&client) else {
        return CodeRequirementState::Unknown;
    };
    let sql = format!(
        "SELECT hex(csreq) FROM access WHERE service='{service_sql}' AND client='{client_sql}' \
         AND client_type={client_type};"
    );
    let text = if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)
    } else {
        sqlite(&path, &sql)
    };
    let Ok(text) = text else {
        return CodeRequirementState::Unknown;
    };
    let Some(hex) = text.lines().next() else {
        return CodeRequirementState::Unknown;
    };
    if hex.is_empty() {
        return CodeRequirementState::Unpinned;
    }
    let Some(stored) = decode_hex(hex) else {
        return CodeRequirementState::Unknown;
    };
    requirement_state(&client, &stored)
}

/// Compare one stored requirement blob with the current signature of
/// `client` (a bundle id or an absolute path).
fn requirement_state(client: &str, stored: &[u8]) -> CodeRequirementState {
    if stored.is_empty() {
        return CodeRequirementState::Unpinned;
    }
    let (client, _) = resolve_client(client);
    let path = if client.starts_with('/') {
        PathBuf::from(&client)
    } else {
        match bundle_path(&client) {
            Some(path) => path,
            None => return CodeRequirementState::Unknown,
        }
    };
    let Some(current) = codesign_requirement(&path) else {
        return CodeRequirementState::Unknown;
    };
    match requirement_text_from_blob(stored) {
        Some(stored) if normalize_requirement(&stored) == normalize_requirement(&current) => {
            CodeRequirementState::Match
        }
        Some(_) => CodeRequirementState::Stale,
        None => CodeRequirementState::Unknown,
    }
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).ok())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivacyStatus {
    pub user_grants: Vec<TccGrant>,
    pub system_grants: Vec<TccGrant>,
    pub gatekeeper_assessments: bool,
    pub gatekeeper_source: String,
    /// Live `SecAssessmentControl` detail; `None` when the helper is absent.
    pub gatekeeper_detail: Option<GatekeeperStatus>,
    pub firewall: bool,
    pub filevault: bool,
    /// Parsed `fdesetup status -verbose` detail; `None` when fdesetup is
    /// unavailable.
    pub filevault_detail: Option<FileVaultStatus>,
    /// FileVault-enabled users from root-only `fdesetup list`; `None` when
    /// passwordless sudo is unavailable.
    pub filevault_users: Option<Vec<FileVaultUser>>,
    pub lockdown_mode: bool,
    /// Live `LockdownModeManager` state (account, threat date, exemptions).
    pub lockdown_detail: Option<LockdownStatus>,
    pub personalized_ads: Option<bool>,
    pub share_mac_analytics: Option<bool>,
    /// Settings' "Improve Siri & Dictation"; `com.apple.assistant.support`
    /// stores `1` for opted in and `2` for opted out.
    pub share_siri_analytics: Option<bool>,
    /// Settings' "Improve Assistive Voice Features" (`AXSAudioDonation…`).
    pub improve_assistive_voice: Option<bool>,
    pub share_with_app_developers: Option<bool>,
    /// Settings' "Share iCloud Analytics" (`iCloud_Analytics_Toggle`).
    pub share_icloud_analytics: Option<bool>,
    /// Authoritative diagnostics flags from `CrashReporterSupport` (the same
    /// API Settings asks), including whether a profile locks AutoSubmit.
    pub diagnostics: Option<DiagnosticsStatus>,
    pub location_access_days: Option<i64>,
    /// Master Location Services switch (`locationd`, not TCC).
    pub location_enabled: Option<bool>,
    /// Per-app Location Services rows from `locationd` `clients.plist`.
    pub location_clients: Vec<crate::location::Client>,
    /// Background Security Improvements (`SplatEnabled`, Software Update
    /// domain). Enabling is unauthenticated in Settings; disabling prompts for
    /// an administrator password.
    pub security_improvements: bool,
    /// Privacy Indicators on full-screen external displays (SkyLight SPI; the
    /// Settings switch is the inverse of `SuppressPrivacyIndicatorOnExternalDisplays`).
    pub privacy_indicators: Option<bool>,
    /// Apple Intelligence Report retention window (`reportDuration`).
    pub apple_intelligence_report: Option<ReportDuration>,
    /// Settings → Privacy & Security → Advanced: "Log out automatically after
    /// inactivity" (`com.apple.autologout` `AutoLogOutDelay`, seconds).
    pub auto_logout: bool,
    /// Settings → Privacy & Security → Advanced: "Require an administrator
    /// password to access system-wide settings" (authorizationdb rights).
    pub preferences_lock: Option<PreferencesLock>,
    /// Installed system extensions plus the db's developer-mode, reboot and
    /// policy signals. Read-only here: approval and enablement live in Login
    /// Items & Extensions and in the extension itself.
    pub system_extensions: SystemExtensionsStatus,
    /// Sensitive Content Warning row model (`NudityDetectionPreferencesHelper`).
    /// The actual setting is Screen Time Communication Safety.
    pub sensitive_content: Option<SensitiveContentStatus>,
    /// Apple Advertising model state: the store value plus the private
    /// `ADTrackingTransparency` visibility/availability flags Settings uses.
    pub advertising: Option<AdvertisingStatus>,
    /// Profile/enrollment/SIP/admin environment; a locked control must never
    /// be reported as writable.
    pub managed: ManagedStatus,
    /// Connected HID accessories and their `HIDRMDeviceState`.
    pub accessories: Vec<Accessory>,
    /// Secure Token for the effective user (`sysadminctl`); `None` when the
    /// tool cannot answer.
    pub secure_token: Option<bool>,
}

/// The whole `/Library/SystemExtensions/db.plist` inventory.
///
/// `rebootRequired` and `developerMode` are top-level db keys. The live db
/// omits `rebootRequired` when no reboot is pending, so absence is `false`,
/// not "unknown"; the same is true for `developerMode`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemExtensionsStatus {
    pub extensions: Vec<SystemExtension>,
    pub developer_mode: bool,
    pub reboot_required: bool,
    /// `extensionPolicies` entries (team identifiers/policy objects); the
    /// live db has none.
    pub policies: Vec<String>,
}

impl SystemExtensionsStatus {
    /// Extensions whose state is `activated_waiting_for_user` — the rows
    /// Login Items & Extensions shows with an approval prompt.
    pub fn pending(&self) -> usize {
        self.extensions
            .iter()
            .filter(|extension| extension.pending_approval())
            .count()
    }

    /// Any extension whose state defers work to the next boot.
    pub fn restart_required(&self) -> bool {
        self.reboot_required
            || self
                .extensions
                .iter()
                .any(SystemExtension::restart_required)
    }
}

/// One row of `/Library/SystemExtensions/db.plist`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemExtension {
    pub identifier: String,
    pub name: String,
    pub team_id: String,
    pub version: String,
    /// Raw db state, e.g. `activated_enabled`, `terminated_waiting_for_user`.
    pub state: String,
    /// `true` only for `activated_enabled`.
    pub enabled: bool,
    pub categories: Vec<String>,
    /// `originPath` of the containing app/extension bundle.
    pub path: String,
}

impl SystemExtension {
    /// `activated_waiting_for_user`: the user has not approved this extension
    /// in Login Items & Extensions yet.
    pub fn pending_approval(&self) -> bool {
        self.state == "activated_waiting_for_user"
    }

    /// A state that completes on the next boot (`*_on_reboot`).
    pub fn restart_required(&self) -> bool {
        self.state.ends_with("_on_reboot")
    }
}

/// The authorizationdb rights that gate system-wide Settings panes.
///
/// CIS/STIG check all eight for `class=user`, `authenticate-user=true`,
/// `session-owner=false`, `group=admin`; `shared=false` makes every pane ask
/// separately instead of one unlock covering the group.
pub const PREFS_LOCK_RIGHTS: [&str; 8] = [
    "system.preferences",
    "system.preferences.energysaver",
    "system.preferences.network",
    "system.preferences.printing",
    "system.preferences.sharing",
    "system.preferences.softwareupdate",
    "system.preferences.startupdisk",
    "system.preferences.timemachine",
];

/// Current authorizationdb state behind the Advanced pane-password toggle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreferencesLock {
    /// Rights whose rule could be read.
    pub checked: usize,
    /// Rights with `class=user` and `authenticate-user=true`.
    pub requiring_password: usize,
    /// Rights with `shared=true`: one unlock covers the whole group.
    pub shared: usize,
}

impl PreferencesLock {
    /// Every readable right requires an administrator password.
    pub fn requires_password(&self) -> bool {
        self.checked > 0 && self.requiring_password == self.checked
    }

    /// Every readable right shares one unlock for the login session.
    pub fn all_shared(&self) -> bool {
        self.checked > 0 && self.shared == self.checked
    }
}

/// Authoritative diagnostics-submission state from `CrashReporterSupport`.
///
/// The plist is the store, but these functions are what Settings and the
/// daemon read. `locked` is the managed/configuration-profile gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticsStatus {
    pub auto_submit: Option<bool>,
    pub third_party: Option<bool>,
    pub locked: Option<bool>,
}

impl DiagnosticsStatus {
    pub fn read() -> Option<Self> {
        let helper = crate::user_store::sidecar_helper(
            "SS2_CRREAD_HELPER",
            option_env!("SS2_CRREAD_HELPER"),
            "ss2-crread",
        )?;
        let text = output(helper.to_str()?, &[])?;
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut auto_submit = None;
        let mut third_party = None;
        let mut locked = None;
        let mut seen = false;
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once('=') else {
                continue;
            };
            let flag = parse_flag(value);
            match key {
                "auto-submit" => {
                    auto_submit = flag;
                    seen = true;
                }
                "third-party" => {
                    third_party = flag;
                    seen = true;
                }
                "locked" => {
                    locked = flag;
                    seen = true;
                }
                _ => {}
            }
        }
        seen.then_some(Self {
            auto_submit,
            third_party,
            locked,
        })
    }
}

/// Live Lockdown Mode state from the private `LockdownMode` framework.
///
/// The preference (`com.apple.LockdownMode Enabled`) is the store, but the
/// daemon-backed manager also reports the account state, the threat
/// notification date and the exempt contacts. When Lockdown Mode is off, the
/// manager refuses the exemption query with `lockdownModeDisabled`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockdownStatus {
    pub enabled: bool,
    pub enabled_in_account: bool,
    /// Epoch seconds of the threat notification, if one exists.
    pub threat_notification_date: Option<i64>,
    pub exemptions: Option<usize>,
    /// Kebab token (`disabled` when the mode is off; raw text otherwise).
    pub exemptions_error: Option<String>,
}

impl LockdownStatus {
    pub fn read() -> Option<Self> {
        let helper = crate::user_store::sidecar_helper(
            "SS2_LDREAD_HELPER",
            option_env!("SS2_LDREAD_HELPER"),
            "ss2-ldread",
        )?;
        let text = output(helper.to_str()?, &[])?;
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut enabled = None;
        let mut enabled_in_account = None;
        let mut threat_notification_date = None;
        let mut exemptions = None;
        let mut exemptions_error = None;
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once('=') else {
                continue;
            };
            match key {
                "enabled" => enabled = parse_flag(value),
                "enabled-in-account" => enabled_in_account = parse_flag(value),
                "threat-notification-date" => {
                    if value != "none" {
                        threat_notification_date = value.parse().ok();
                    }
                }
                "exemptions" => {
                    if value != "unavailable" {
                        exemptions = value.parse().ok();
                    }
                }
                "exemptions-error" => {
                    exemptions_error = Some(if value.contains("lockdownModeDisabled") {
                        "disabled".to_string()
                    } else {
                        value.to_string()
                    });
                }
                _ => {}
            }
        }
        Some(Self {
            enabled: enabled?,
            enabled_in_account: enabled_in_account?,
            threat_notification_date,
            exemptions,
            exemptions_error,
        })
    }
}

/// Sensitive Content Warning row state from the private
/// `CommunicationSafetySettingsUI` framework.
///
/// The value is Screen Time Communication Safety; this model decides whether
/// the Privacy row is rendered and which bundles the sheet lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SensitiveContentStatus {
    pub feature_enabled: bool,
    pub row_enabled: bool,
    pub label: String,
    /// `nudityDetectionOnOffLabel`; `None` when the label is not On/Off.
    pub state: Option<bool>,
    pub available_bundles: Vec<String>,
}

impl SensitiveContentStatus {
    pub fn read() -> Option<Self> {
        let helper = crate::user_store::sidecar_helper(
            "SS2_CSSREAD_HELPER",
            option_env!("SS2_CSSREAD_HELPER"),
            "ss2-cssread",
        )?;
        let text = output(helper.to_str()?, &[])?;
        Self::from_text(&text)
    }

    /// Settings renders the row only when both flags are on.
    pub fn visible(&self) -> bool {
        self.feature_enabled && self.row_enabled
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut feature_enabled = None;
        let mut row_enabled = None;
        let mut label = None;
        let mut state = None;
        let mut available_bundles = Vec::new();
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once('=') else {
                continue;
            };
            match key {
                "feature-enabled" => feature_enabled = parse_flag(value),
                "row-enabled" => row_enabled = parse_flag(value),
                "row-label" => label = Some(value.to_string()),
                "state" => state = parse_flag(value),
                _ => {
                    if let Some(bundle) = key.strip_prefix("available:") {
                        if parse_flag(value) == Some(true) {
                            available_bundles.push(bundle.to_string());
                        }
                    }
                }
            }
        }
        Some(Self {
            feature_enabled: feature_enabled?,
            row_enabled: row_enabled?,
            label: label?,
            state,
            available_bundles,
        })
    }
}

fn parse_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Apple Advertising model state from the private `LimitAdTracking` framework.
///
/// `personalized` mirrors `com.apple.AdLib allowApplePersonalizedAdvertising`;
/// the other fields decide whether Settings renders the toggle at all.
/// Gatekeeper "Allow applications from" state, read through the same
/// `SecAssessmentControl` SPI Settings uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatekeeperStatus {
    pub assessments: bool,
    pub developer_id: bool,
    pub notarized: bool,
    /// `app-store`, `app-store-and-notarized`,
    /// `app-store-and-known-developers` or `anywhere`.
    pub source: String,
}

impl GatekeeperStatus {
    pub fn read() -> Option<Self> {
        let helper = crate::user_store::sidecar_helper(
            "SS2_GKREAD_HELPER",
            option_env!("SS2_GKREAD_HELPER"),
            "ss2-gkread",
        )?;
        let text = output(helper.to_str()?, &[])?;
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut assessments = None;
        let mut developer_id = None;
        let mut notarized = None;
        let mut source = None;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "assessments" => assessments = parse_on_off(value.trim()).ok(),
                "developer-id" => developer_id = parse_on_off(value.trim()).ok(),
                "notarized" => notarized = parse_on_off(value.trim()).ok(),
                "source" => {
                    let value = value.trim();
                    if matches!(
                        value,
                        "app-store"
                            | "app-store-and-notarized"
                            | "app-store-and-known-developers"
                            | "anywhere"
                    ) {
                        source = Some(value.to_string());
                    }
                }
                _ => {}
            }
        }
        Some(Self {
            assessments: assessments?,
            developer_id: developer_id?,
            notarized: notarized?,
            source: source?,
        })
    }

    /// Settings English label for the picker value.
    pub fn label(&self) -> &'static str {
        match self.source.as_str() {
            "app-store" => "App Store",
            "app-store-and-notarized" => "App Store and notarized applications",
            "app-store-and-known-developers" => "App Store & Known Developers",
            _ => "Anywhere",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdvertisingStatus {
    pub personalized: bool,
    /// `shouldShowPersonalizedAdsToggle`; false means Settings shows only the
    /// footer and no switch.
    pub visible: bool,
    pub available: bool,
    pub switch_enabled: bool,
    /// `personalizedAdsSwitchDisabledReason`; `0` when not disabled.
    pub disabled_reason: i64,
    /// `acknowledgedVersionForPersonalizedAds`.
    pub consent_ack: i64,
    /// `latestVersionForPersonalizedAdsConsent`.
    pub consent_latest: i64,
    /// `shouldPresentPersonalizedAdsOnboarding`.
    pub onboarding: bool,
}

impl AdvertisingStatus {
    /// Read the model through the read-only `ss2-adread` helper.
    ///
    /// `sidecar_helper` prefers the wrapper's runtime path and falls back to
    /// the `build.rs` sidecar, so crate2nix builds (which skip that script)
    /// still compile.
    pub fn read() -> Option<Self> {
        let helper = crate::user_store::sidecar_helper(
            "SS2_ADREAD_HELPER",
            option_env!("SS2_ADREAD_HELPER"),
            "ss2-adread",
        )?;
        let text = output(helper.to_str()?, &[])?;
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Option<Self> {
        let mut personalized = None;
        let mut visible = None;
        let mut available = None;
        let mut switch_enabled = None;
        let mut disabled_reason = 0;
        let mut consent_ack = 0;
        let mut consent_latest = 0;
        let mut onboarding = None;
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once('=') else {
                continue;
            };
            let flag = match value {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            };
            match key {
                "personalized" => personalized = flag,
                "visible" => visible = flag,
                "available" => available = flag,
                "switch-enabled" => switch_enabled = flag,
                "disabled-reason" => disabled_reason = value.parse().unwrap_or(0),
                "consent-ack" => consent_ack = value.parse().unwrap_or(0),
                "consent-latest" => consent_latest = value.parse().unwrap_or(0),
                "onboarding" => onboarding = flag,
                _ => {}
            }
        }
        Some(Self {
            personalized: personalized?,
            visible: visible?,
            available: available?,
            switch_enabled: switch_enabled?,
            disabled_reason,
            consent_ack,
            consent_latest,
            // Older helpers omit onboarding=; treat missing as off when parse ok.
            onboarding: onboarding.unwrap_or(false),
        })
    }
}

/// Settings onboarding sheet dismiss → `setAcknowledgedVersionForPersonalizedAds:`.
pub fn acknowledge_personalized_ads_consent() -> Result<()> {
    let helper = crate::user_store::sidecar_helper(
        "SS2_ADREAD_HELPER",
        option_env!("SS2_ADREAD_HELPER"),
        "ss2-adread",
    )
    .ok_or_else(|| Error::Unsupported("ss2-adread helper missing"))?;
    let status = std::process::Command::new(helper)
        .arg("acknowledge")
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "ss2-adread acknowledge failed (LimitAdTracking)",
        ));
    }
    Ok(())
}

/// Managed / restricted environment for the Privacy & Security pane.
///
/// Settings locks controls for three independent reasons and this type keeps
/// them apart: a configuration profile forces a value (`com.apple.applicationaccess`),
/// the machine is enrolled (MDM/DEP, `CP_CaspianProfilesAreInstalled`), or the
/// app itself is in the profile-managed Accessibility list
/// (`CP_ManagedAccessibilityBundleIDs`). SIP and the current user's admin
/// membership decide whether a write can succeed at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedStatus {
    /// `csr_get_active_config` reports no relaxed bit.
    pub sip_enabled: bool,
    /// Raw `csr_get_active_config` mask.
    pub sip_config: u32,
    /// `profiles status -type enrollment` → `MDM enrollment: Yes`.
    pub mdm_enrolled: bool,
    /// `profiles status -type enrollment` → `Enrolled via DEP: Yes`.
    pub dep_enrolled: bool,
    /// `CP_CaspianProfilesAreInstalled()` from ConfigurationProfiles.
    pub caspian_profiles: bool,
    /// `CP_ManagedAccessibilityBundleIDs()`; these apps are granted and locked
    /// by a profile, so Settings does not offer an editable switch.
    pub managed_accessibility: Vec<String>,
    /// Effective (`getpwuid(getuid())`) user name; empty if it cannot resolve.
    pub user: String,
    pub user_admin: bool,
    /// Forced `com.apple.applicationaccess` values. `None` means the control is
    /// not managed. `Some` means a profile owns it; neither on nor off may be
    /// written by the user.
    pub apple_intelligence_report: Option<bool>,
    pub diagnostic_submission: Option<bool>,
    pub siri_server_logging: Option<bool>,
}

/// `com.apple.applicationaccess` restrictions the Privacy pane reads.
pub const MANAGED_RESTRICTIONS: &[(&str, &str)] = &[
    (
        "managed-apple-intelligence-report",
        "allowAppleIntelligenceReport",
    ),
    ("managed-diagnostic-submission", "allowDiagnosticSubmission"),
    ("managed-siri-server-logging", "allowSiriServerLogging"),
];

const APPLICATION_ACCESS: &str = "com.apple.applicationaccess";
const CONFIGURATION_PROFILES: &str =
    "/System/Library/PrivateFrameworks/ConfigurationProfiles.framework/ConfigurationProfiles";
const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(array: *const std::ffi::c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const std::ffi::c_void, index: isize)
        -> *const std::ffi::c_void;
    fn CFStringGetCString(
        string: *const std::ffi::c_void,
        buffer: *mut std::os::raw::c_char,
        size: isize,
        encoding: u32,
    ) -> u8;
}

impl Default for ManagedStatus {
    fn default() -> Self {
        Self {
            sip_enabled: true,
            sip_config: 0,
            mdm_enrolled: false,
            dep_enrolled: false,
            caspian_profiles: false,
            managed_accessibility: Vec::new(),
            user: String::new(),
            user_admin: false,
            apple_intelligence_report: None,
            diagnostic_submission: None,
            siri_server_logging: None,
        }
    }
}

impl ManagedStatus {
    pub fn read() -> Self {
        let sip = crate::sip::sip_status();
        let enrollment = output("/usr/bin/profiles", &["status", "-type", "enrollment"])
            .unwrap_or_default();
        let (mdm_enrolled, dep_enrolled) = parse_enrollment(&enrollment);
        let (caspian_profiles, managed_accessibility) = managed_profile_state();
        let user = current_user_name();
        let user_admin = user_is_admin(&user);
        Self {
            sip_enabled: !sip.disabled,
            sip_config: sip.config,
            mdm_enrolled,
            dep_enrolled,
            caspian_profiles,
            managed_accessibility,
            user,
            user_admin,
            apple_intelligence_report: forced_restriction("allowAppleIntelligenceReport"),
            diagnostic_submission: forced_restriction("allowDiagnosticSubmission"),
            siri_server_logging: forced_restriction("allowSiriServerLogging"),
        }
    }

    /// `true` when a profile owns this Accessibility client.
    pub fn accessibility_managed(&self, client: &str) -> bool {
        self.managed_accessibility
            .iter()
            .any(|bundle| bundle == client)
    }
}

/// Forced value of one `com.apple.applicationaccess` restriction.
///
/// `Some` only when `CFPreferencesAppValueIsForced` says a profile owns the
/// key; a value that merely exists is not managed.
pub fn forced_restriction(key: &str) -> Option<bool> {
    if !prefs::app_value_is_forced(APPLICATION_ACCESS, key).ok()? {
        return None;
    }
    prefs::get_bool_app(APPLICATION_ACCESS, key).ok().flatten()
}

/// `Some` when the profile forces this control, `None` when it is unmanaged.
pub fn managed_restriction(token: &str) -> Option<bool> {
    let (_, key) = MANAGED_RESTRICTIONS
        .iter()
        .find(|(name, _)| *name == token)?;
    forced_restriction(key)
}

/// `true` when a profile manages Accessibility access for this client.
pub fn accessibility_client_managed(client: &str) -> bool {
    managed_accessibility_bundle_ids()
        .iter()
        .any(|bundle| bundle == client)
}

fn parse_enrollment(text: &str) -> (bool, bool) {
    let mut mdm = false;
    let mut dep = false;
    for line in text.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("MDM enrollment:") {
            mdm = value.trim().eq_ignore_ascii_case("yes");
        } else if let Some(value) = line.strip_prefix("Enrolled via DEP:") {
            dep = value.trim().eq_ignore_ascii_case("yes");
        }
    }
    (mdm, dep)
}

fn current_user_name() -> String {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr((*pw).pw_name)
            .to_string_lossy()
            .into_owned()
    }
}

fn user_is_admin(user: &str) -> bool {
    if user.is_empty() {
        return false;
    }
    output(
        "/usr/sbin/dseditgroup",
        &["-o", "checkmember", "-m", user, "admin"],
    )
    .is_some_and(|text| text.contains("yes"))
}

fn managed_profile_state() -> (bool, Vec<String>) {
    unsafe {
        let handle = libc::dlopen(
            CONFIGURATION_PROFILES.as_ptr() as *const std::os::raw::c_char,
            libc::RTLD_LAZY,
        );
        if handle.is_null() {
            return (false, Vec::new());
        }
        let caspian = {
            let symbol = libc::dlsym(handle, c"CP_CaspianProfilesAreInstalled".as_ptr());
            if symbol.is_null() {
                false
            } else {
                let call: unsafe extern "C" fn() -> bool = std::mem::transmute(symbol);
                call()
            }
        };
        let bundles = {
            let symbol = libc::dlsym(handle, c"CP_ManagedAccessibilityBundleIDs".as_ptr());
            if symbol.is_null() {
                Vec::new()
            } else {
                let call: unsafe extern "C" fn() -> *const std::ffi::c_void =
                    std::mem::transmute(symbol);
                cf_array_strings(call())
            }
        };
        (caspian, bundles)
    }
}

fn managed_accessibility_bundle_ids() -> Vec<String> {
    managed_profile_state().1
}

unsafe fn cf_array_strings(array: *const std::ffi::c_void) -> Vec<String> {
    if array.is_null() {
        return Vec::new();
    }
    let count = CFArrayGetCount(array);
    let mut values = Vec::new();
    for index in 0..count {
        let item = CFArrayGetValueAtIndex(array, index);
        if item.is_null() {
            continue;
        }
        let mut buffer = [0i8; 1024];
        if CFStringGetCString(
            item,
            buffer.as_mut_ptr(),
            buffer.len() as isize,
            CF_STRING_ENCODING_UTF8,
        ) != 0
        {
            let text = std::ffi::CStr::from_ptr(buffer.as_ptr())
                .to_string_lossy()
                .into_owned();
            if !text.is_empty() {
                values.push(text);
            }
        }
    }
    // `CP_ManagedAccessibilityBundleIDs` follows the CF "Get" convention and
    // returns a non-owned array; releasing it would over-release the cache.
    values
}

fn ensure_control_unmanaged(token: &str) -> Result<()> {
    match managed_restriction(token) {
        Some(_) => Err(Error::Unsupported(
            "this setting has been configured by a profile and cannot be changed here",
        )),
        None => Ok(()),
    }
}

fn ensure_grant_unmanaged(service: &str, client: &str) -> Result<()> {
    if service == "kTCCServiceAccessibility" && accessibility_client_managed(client) {
        return Err(Error::Unsupported(
            "Accessibility access for this app is managed by a profile",
        ));
    }
    Ok(())
}

/// One HID accessory as the IORegistry reports it.
///
/// The Accessories pane's rows are backed by the `HIDRMDeviceState` property
/// on each `IOHIDDevice` node; `Allowed` is the same decision the pane labels
/// "Approved". The control plane is the entitlement-gated
/// `com.apple.private.accessory-access` XPC service (`accessoryaccessd`), so
/// this crate reads the kernel state and does not pretend to write it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accessory {
    pub product: String,
    pub vendor_id: Option<i64>,
    pub product_id: Option<i64>,
    pub transport: String,
    pub location_id: Option<i64>,
    pub built_in: bool,
    /// Raw `HIDRMDeviceState`, e.g. `Allowed`.
    pub state: String,
    /// `state == "Allowed"`.
    pub approved: bool,
}

impl Accessory {
    pub fn key(&self) -> String {
        let mut slug = String::new();
        for ch in self.product.chars() {
            if ch.is_ascii_alphanumeric() {
                slug.push(ch.to_ascii_lowercase());
            } else if !slug.is_empty() && !slug.ends_with('-') {
                slug.push('-');
            }
        }
        let slug = slug.trim_matches('-');
        if slug.is_empty() {
            format!(
                "accessory:{:04x}:{:04x}",
                self.vendor_id.unwrap_or(0),
                self.product_id.unwrap_or(0)
            )
        } else {
            format!("accessory:{slug}")
        }
    }
}

/// Connected HID accessories from `ioreg -a -r -l -w 0 -c IOHIDDevice`.
pub fn accessories() -> Vec<Accessory> {
    let Some(text) = output(
        "/usr/sbin/ioreg",
        &["-a", "-r", "-l", "-w", "0", "-c", "IOHIDDevice"],
    ) else {
        return Vec::new();
    };
    accessories_from_text(&text)
}

fn accessories_from_text(text: &str) -> Vec<Accessory> {
    let Ok(value) = plist::Value::from_reader(std::io::Cursor::new(text.as_bytes())) else {
        return Vec::new();
    };
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for entry in array {
        let Some(dict) = entry.as_dictionary() else {
            continue;
        };
        let Some(state) = dict.get("HIDRMDeviceState").and_then(|value| value.as_string()) else {
            continue;
        };
        let product = dict
            .get("Product")
            .and_then(|value| value.as_string())
            .unwrap_or("Accessory")
            .to_owned();
        let transport = dict
            .get("Transport")
            .and_then(|value| value.as_string())
            .unwrap_or("")
            .to_owned();
        let row = Accessory {
            product,
            vendor_id: dict_int(dict.get("VendorID")),
            product_id: dict_int(dict.get("ProductID")),
            transport,
            location_id: dict_int(dict.get("LocationID")),
            built_in: dict
                .get("Built-In")
                .and_then(|value| value.as_boolean())
                .unwrap_or(false),
            state: state.to_owned(),
            approved: state == "Allowed",
        };
        // One physical device exposes several usage interfaces; collapse them
        // to the row Settings shows.
        if rows.iter().any(|seen: &Accessory| {
            seen.product == row.product
                && seen.vendor_id == row.vendor_id
                && seen.product_id == row.product_id
                && seen.location_id == row.location_id
        }) {
            continue;
        }
        rows.push(row);
    }
    rows.sort_by(|a, b| a.product.cmp(&b.product));
    rows
}

fn dict_int(value: Option<&plist::Value>) -> Option<i64> {
    let value = value?;
    value
        .as_signed_integer()
        .or_else(|| value.as_unsigned_integer().and_then(|n| i64::try_from(n).ok()))
}

/// Secure Token state for a user, read through `sysadminctl`.
///
/// The Advanced sheet's `SecureToken.swift` gates FileVault and other
/// privileged user operations on this. `sysadminctl` logs the answer to
/// stderr, so the crate cannot use the shared stdout-only helper.
pub fn secure_token(user: &str) -> Option<bool> {
    if user.is_empty() {
        return None;
    }
    let output = Command::new("/usr/sbin/sysadminctl")
        .args(["-secureTokenStatus", user])
        .output()
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_secure_token(&text)
}

fn parse_secure_token(text: &str) -> Option<bool> {
    if text.contains("Secure token is ENABLED") {
        Some(true)
    } else if text.contains("Secure token is DISABLED") {
        Some(false)
    } else {
        None
    }
}

/// Secure Token state for the effective user.
pub fn current_secure_token() -> Option<bool> {
    secure_token(&current_user_name())
}

/// One parsed authorizationdb rule.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AuthorizationRule {
    class: String,
    authenticate_user: bool,
    shared: bool,
}

/// Golden Gate Analytics & Improvements store. `crashreporterd` writes
/// `AutoSubmit` (Share Mac Analytics) and `ThirdPartyDataSubmit` (Share with
/// app developers); the pane calls `CRSetIsAutoSubmitEnabled:` over them.
const DIAG_HISTORY: &str =
    "/Library/Application Support/CrashReporter/DiagnosticMessagesHistory.plist";
const DIAG_HISTORY_DOMAIN: &str =
    "/Library/Application Support/CrashReporter/DiagnosticMessagesHistory";

/// Apple Advertising store (`LimitAdTracking` / `ADTrackingTransparency`).
const ADLIB_APP: &str = "com.apple.AdLib";
const ADLIB_PERSONALIZED: &str = "allowApplePersonalizedAdvertising";

/// "Improve Siri & Dictation" (`Siri Data Sharing Opt-In Status`).
const ASSISTANT_SUPPORT: &str = "com.apple.assistant.support";
const SIRI_DATA_SHARING: &str = "Siri Data Sharing Opt-In Status";
const SIRI_OPTED_IN: i32 = 1;
const SIRI_OPTED_OUT: i32 = 2;

/// "Improve Assistive Voice Features" (`AXSAudioDonationSiriImprovementEnabled`).
const ACCESSIBILITY_APP: &str = "com.apple.Accessibility";
const ASSISTIVE_VOICE_DONATION: &str = "AXSAudioDonationSiriImprovementEnabled";

/// Share iCloud Analytics — Apple Account property (not DiagnosticMessagesHistory).
/// Live trap 2026-12-06: Settings `iCloud_Analytics_Toggle` ↔ Accounts4.sqlite
/// `ZACCOUNTPROPERTY` key `com.apple.idms.config.privacy.icloud.data` NSKeyedArchive
/// string `"0"` / `"1"`. Appex: `PrivacyAnalyticsService` / `kICloudPrivacyKey`.
const ACCOUNTS_DB: &str = "Library/Accounts/Accounts4.sqlite";
const ICLOUD_ANALYTICS_KEY: &str = "com.apple.idms.config.privacy.icloud.data";

/// Apple Intelligence Report "Report Duration" store.
const APPLE_INTELLIGENCE_REPORT: &str = "com.apple.AppleIntelligenceReport";
const REPORT_DURATION: &str = "reportDuration";
const REPORT_LAST_CHANGED: &str = "lastChanged";

/// Privacy & Security → Advanced → "Log out automatically after inactivity".
/// `loginwindow` reads `com.apple.autologout` `AutoLogOutDelay` in seconds,
/// treats `0` as off and ignores values below 150 seconds.
const AUTO_LOGOUT_APP: &str = "com.apple.autologout";
const AUTO_LOGOUT_DELAY: &str = "AutoLogOutDelay";
const AUTO_LOGOUT_MIN_SECONDS: i32 = 150;

/// Settings' three choices for the Apple Intelligence Report retention window.
///
/// The pane stores the choice as an integer number of seconds in
/// `com.apple.AppleIntelligenceReport` `reportDuration`; `0` means the report
/// is off and the root Privacy row reads "Off".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportDuration {
    Off,
    FifteenMinutes,
    SevenDays,
}

impl ReportDuration {
    pub const TOKENS: &'static [&'static str] = &["off", "15-minutes", "7-days"];

    pub fn token(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::FifteenMinutes => "15-minutes",
            Self::SevenDays => "7-days",
        }
    }

    pub fn from_token(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "15-minutes" => Some(Self::FifteenMinutes),
            "7-days" => Some(Self::SevenDays),
            _ => None,
        }
    }

    fn seconds(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::FifteenMinutes => 900,
            Self::SevenDays => 604_800,
        }
    }

    fn from_seconds(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Off),
            900 => Some(Self::FifteenMinutes),
            604_800 => Some(Self::SevenDays),
            _ => None,
        }
    }
}

fn diag_history_flag(flag: &str) -> Option<bool> {
    plist::Value::from_file(DIAG_HISTORY)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .and_then(|dictionary| {
            dictionary
                .get(flag)
                .and_then(plist::Value::as_boolean)
        })
}

fn set_diag_history_flag(flag: &str, on: bool) -> Result<()> {
    let value = if on { "true" } else { "false" };
    let status = Command::new("/usr/bin/defaults")
        .args(["write", DIAG_HISTORY_DOMAIN, flag, "-bool", value])
        .status()?;
    if status.success() {
        return Ok(());
    }
    privileged::run(
        "/usr/bin/defaults",
        &["write", DIAG_HISTORY_DOMAIN, flag, "-bool", value],
    )
}

/// `SecAssessmentControl` is the authoritative read (the same SPI Settings
/// uses); `spctl --status --verbose` cannot distinguish App Store from
/// "App Store and notarized applications", so it is only a fallback.
pub fn gatekeeper_source() -> String {
    if let Some(status) = GatekeeperStatus::read() {
        return status.source;
    }
    let output = Command::new("/usr/sbin/spctl")
        .args(["--status", "--verbose"])
        .output();
    let text = output
        .map(|out| {
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
        .unwrap_or_default()
        .to_ascii_lowercase();
    let assessments = text.contains("assessments enabled");
    let developer_id = text.contains("developer id enabled");
    match (assessments, developer_id) {
        (false, _) => "anywhere",
        (true, true) => "app-store-and-known-developers",
        (true, false) => "app-store",
    }
    .to_string()
}

pub fn set_gatekeeper_source(source: &str) -> Result<()> {
    // A no-op is honest when the live SPI already reports the request; a
    // real change still needs the Settings confirmation path.
    if let Some(status) = GatekeeperStatus::read() {
        if status.source == source {
            return Ok(());
        }
    }
    match source {
        // Settings' "Anywhere" is a global assessment switch. Golden Gate
        // refuses the CLI and asks for confirmation in System Settings.
        "anywhere" => spctl_gatekeeper("--global-disable"),
        "app-store-and-known-developers" => {
            spctl_gatekeeper("--global-enable")?;
            // `--global-enable` only covers the assessment half; the picker
            // also needs Developer ID, which `SecAssessmentControl` gates.
            match GatekeeperStatus::read() {
                Some(status) if status.source == "app-store-and-known-developers" => Ok(()),
                Some(status) => Err(Error::Unsupported(if status.source == "anywhere" {
                    "Gatekeeper changes must be confirmed in System Settings"
                } else {
                    "Developer ID/notarized Gatekeeper policy is authorization-gated"
                })),
                None => Err(Error::Unsupported(
                    "cannot verify Gatekeeper state: ss2-gkread is unavailable",
                )),
            }
        }
        // `SPExecutionPolicy setGatekeeperPolicy:error:` answers
        // SPErrorDomain 4 and `SecAssessmentControl` answers errKCAuthFailed;
        // both are authorization-gated on Golden Gate.
        "app-store" | "app-store-and-notarized" => Err(Error::Unsupported(
            "changing the Gatekeeper policy needs confirmation in System Settings; no non-interactive write is available",
        )),
        _ => Err(Error::Unsupported(
            "gatekeeper source must be app-store, app-store-and-known-developers or anywhere",
        )),
    }
}

fn spctl_gatekeeper(flag: &str) -> Result<()> {
    let output = Command::new("/usr/sbin/spctl").arg(flag).output()?;
    if output.status.success() {
        return Ok(());
    }
    // `spctl` writes the confirmation refusal to stdout on Golden Gate and
    // the current status to stderr, so inspect both streams.
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if text.contains("confirmed in System Settings") {
        return Err(Error::Unsupported(
            "Gatekeeper changes must be confirmed in System Settings",
        ));
    }
    if text.contains("Operation not permitted")
        || text.to_ascii_lowercase().contains("must be run as root")
    {
        return Err(Error::Unsupported(
            "Gatekeeper changes require administrator authorization",
        ));
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Unsupported("spctl declined the Gatekeeper change"));
    }
    Err(Error::Database(text.to_string()))
}

pub fn personalized_ads() -> Option<bool> {
    prefs::get_bool_app(ADLIB_APP, ADLIB_PERSONALIZED)
        .ok()
        .flatten()
}

pub fn set_personalized_ads(on: bool) -> Result<()> {
    prefs::set_bool_app(ADLIB_APP, ADLIB_PERSONALIZED, on)
}

pub fn share_mac_analytics() -> Option<bool> {
    diag_history_flag("AutoSubmit")
}

pub fn set_share_mac_analytics(on: bool) -> Result<()> {
    set_diag_history_flag("AutoSubmit", on)
}

/// Settings writes `1` when the switch is on and `2` when it is off. Any
/// other value (including a missing key) is not an opt-in.
pub fn share_siri_analytics() -> Option<bool> {
    prefs::get_i32_app(ASSISTANT_SUPPORT, SIRI_DATA_SHARING)
        .ok()
        .flatten()
        .map(|status| status == SIRI_OPTED_IN)
}

pub fn set_share_siri_analytics(on: bool) -> Result<()> {
    prefs::set_i32_app(
        ASSISTANT_SUPPORT,
        SIRI_DATA_SHARING,
        if on { SIRI_OPTED_IN } else { SIRI_OPTED_OUT },
    )
}

pub fn improve_assistive_voice() -> Option<bool> {
    prefs::get_bool_app(ACCESSIBILITY_APP, ASSISTIVE_VOICE_DONATION)
        .ok()
        .flatten()
}

pub fn set_improve_assistive_voice(on: bool) -> Result<()> {
    prefs::set_i32_app(ACCESSIBILITY_APP, ASSISTIVE_VOICE_DONATION, i32::from(on))
}

pub fn apple_intelligence_report() -> Option<ReportDuration> {
    prefs::get_i32_app(APPLE_INTELLIGENCE_REPORT, REPORT_DURATION)
        .ok()
        .flatten()
        .and_then(ReportDuration::from_seconds)
}

pub fn set_apple_intelligence_report(duration: ReportDuration) -> Result<()> {
    prefs::set_i32_app(APPLE_INTELLIGENCE_REPORT, REPORT_DURATION, duration.seconds())?;
    // Settings also stamps `lastChanged`; the pane does not require it, but
    // writing the same shape keeps the domain consistent with its own edits.
    if let Ok(output) = Command::new("/bin/date")
        .args(["+%Y-%m-%d %H:%M:%S %z"])
        .output()
    {
        let stamp = String::from_utf8_lossy(&output.stdout);
        let _ = prefs::set_string_app(APPLE_INTELLIGENCE_REPORT, REPORT_LAST_CHANGED, stamp.trim());
    }
    Ok(())
}

/// Installed system extensions. `db.plist` is world-readable, so this needs no
/// authorization; it is the same inventory `systemextensionsctl list` prints.
pub fn system_extensions() -> Result<SystemExtensionsStatus> {
    let db = plist::Value::from_file("/Library/SystemExtensions/db.plist")
        .map_err(|err| Error::Plist(format!("system extensions db: {err}")))?
        .into_dictionary()
        .ok_or_else(|| Error::Plist("system extensions db is not a dictionary".into()))?;

    let developer_mode = db
        .get("developerMode")
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let reboot_required = db
        .get("rebootRequired")
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let policies = db
        .get("extensionPolicies")
        .and_then(|value| value.as_array())
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_string().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut extensions = Vec::new();
    let entries = db
        .get("extensions")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    for entry in entries {
        let Some(record) = entry.as_dictionary() else {
            continue;
        };
        let string = |key: &str| {
            record
                .get(key)
                .and_then(|value| value.as_string())
                .unwrap_or_default()
                .to_string()
        };
        let identifier = string("identifier");
        if identifier.is_empty() {
            continue;
        }
        let state = string("state");
        let path = string("originPath");
        let version = record
            .get("bundleVersion")
            .and_then(|value| value.as_dictionary())
            .and_then(|value| value.get("CFBundleShortVersionString"))
            .and_then(|value| value.as_string())
            .unwrap_or_default()
            .to_string();
        let categories = record
            .get("categories")
            .and_then(|value| value.as_array())
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| value.as_string().map(str::to_string))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        extensions.push(SystemExtension {
            name: extension_display_name(&path).unwrap_or_else(|| {
                identifier
                    .rsplit('.')
                    .next()
                    .unwrap_or(&identifier)
                    .to_string()
            }),
            enabled: state == "activated_enabled",
            identifier,
            team_id: string("teamID"),
            version,
            state,
            categories,
            path,
        });
    }
    extensions.sort_by(|a, b| a.identifier.cmp(&b.identifier));
    Ok(SystemExtensionsStatus {
        extensions,
        developer_mode,
        reboot_required,
        policies,
    })
}

/// Raw `AutoLogOutDelay` in seconds (absent or `0` = never).
pub fn auto_logout_seconds() -> Option<i32> {
    prefs::get_i32_app(AUTO_LOGOUT_APP, AUTO_LOGOUT_DELAY)
        .ok()
        .flatten()
}

/// Whether Settings' Advanced "Log out automatically after inactivity" is on.
/// `loginwindow` ignores delays below 150 seconds, so a smaller stored value is
/// effectively off.
pub fn auto_logout() -> bool {
    auto_logout_from_seconds(auto_logout_seconds())
}

fn auto_logout_from_seconds(seconds: Option<i32>) -> bool {
    seconds.is_some_and(|seconds| seconds >= AUTO_LOGOUT_MIN_SECONDS)
}

/// Read `security authorizationdb read <right>` and extract the rule fields
/// the Advanced pane controls. `security -q` keeps the XML on stdout.
fn authorization_rule(right: &str) -> Option<AuthorizationRule> {
    let text = output(
        "/usr/bin/security",
        &["-q", "authorizationdb", "read", right],
    )?;
    authorization_rule_from_plist(&text)
}

fn authorization_rule_from_plist(text: &str) -> Option<AuthorizationRule> {
    let value = plist::Value::from_reader(std::io::Cursor::new(text.as_bytes())).ok()?;
    let dictionary = value.into_dictionary()?;
    Some(AuthorizationRule {
        class: dictionary.get("class")?.as_string()?.to_string(),
        authenticate_user: dictionary
            .get("authenticate-user")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
        shared: dictionary
            .get("shared")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false),
    })
}

/// Aggregate the eight system-wide pane rights. `None` only when no right can
/// be read; individual unreadable rights are skipped and counted in `checked`.
pub fn preferences_lock() -> Option<PreferencesLock> {
    let mut lock = PreferencesLock::default();
    for right in PREFS_LOCK_RIGHTS {
        let Some(rule) = authorization_rule(right) else {
            continue;
        };
        lock.checked += 1;
        if rule.class == "user" && rule.authenticate_user {
            lock.requiring_password += 1;
        }
        if rule.shared {
            lock.shared += 1;
        }
    }
    (lock.checked > 0).then_some(lock)
}

fn extension_display_name(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let info = Path::new(path).join("Contents/Info.plist");
    let dictionary = plist::Value::from_file(info).ok()?.into_dictionary()?;
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        if let Some(name) = dictionary.get(key).and_then(|value| value.as_string()) {
            return Some(name.to_string());
        }
    }
    None
}

fn parse_on_off(next: &str) -> Result<bool> {
    match next {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("expected on or off")),
    }
}

pub fn share_with_app_developers() -> Option<bool> {
    diag_history_flag("ThirdPartyDataSubmit")
}

pub fn set_share_with_app_developers(on: bool) -> Result<()> {
    set_diag_history_flag("ThirdPartyDataSubmit", on)
}

fn accounts_db_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(ACCOUNTS_DB))
}

fn parse_icloud_analytics_blob(bytes: &[u8]) -> Option<bool> {
    let value = plist::Value::from_reader(std::io::Cursor::new(bytes)).ok()?;
    let dict = value.as_dictionary()?;
    let objects = dict.get("$objects")?.as_array()?;
    // NSKeyedArchiver: $objects[0]=$null, $objects[1]=opt-in string "0"/"1".
    let token = objects.get(1)?.as_string()?;
    match token {
        "1" | "true" | "YES" => Some(true),
        "0" | "false" | "NO" => Some(false),
        _ => None,
    }
}

fn account_property_hex(key: &str) -> Option<Vec<u8>> {
    let path = accounts_db_path()?;
    let sql = format!("SELECT hex(ZVALUE) FROM ZACCOUNTPROPERTY WHERE ZKEY='{key}' LIMIT 1;");
    let hex = sqlite(&path, &sql).ok()?;
    let hex = hex.trim();
    if hex.is_empty() || hex.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    let chars: Vec<char> = hex.chars().collect();
    for pair in chars.chunks(2) {
        let hi = pair[0].to_digit(16)?;
        let lo = pair[1].to_digit(16)?;
        bytes.push(((hi << 4) | lo) as u8);
    }
    Some(bytes)
}

fn keyed_archive_string(bytes: &[u8]) -> Option<String> {
    let value = plist::Value::from_reader(std::io::Cursor::new(bytes)).ok()?;
    let dict = value.as_dictionary()?;
    let objects = dict.get("$objects")?.as_array()?;
    objects.get(1)?.as_string().map(str::to_owned)
}

fn apple_account_alt_dsid() -> Option<String> {
    let bytes = account_property_hex("altDSID")?;
    keyed_archive_string(&bytes).filter(|s| !s.is_empty())
}

/// Share iCloud Analytics — Apple Account `idms.config.privacy.icloud.data`.
pub fn share_icloud_analytics() -> Option<bool> {
    let bytes = account_property_hex(ICLOUD_ANALYTICS_KEY)?;
    parse_icloud_analytics_blob(&bytes)
}

pub fn set_share_icloud_analytics(on: bool) -> Result<()> {
    // Settings `PrivacyAnalyticsService.updateICloudAnalytics` →
    // `AKAppleIDAuthenticationController.setConfigurationInfo:forIdentifier:forAltDSID:`
    // with identifier `com.apple.idms.config.privacy.icloud.data` ("0"/"1").
    // Local Accounts4.sqlite UPDATE alone leaves IDMS/AX stale (proven 2026-12-06).
    // Prefer thin `ss2-idms` (AuthKit-only ents) over `ss2-aamgmt` (Accounts mix → SIGKILL).
    let alt = apple_account_alt_dsid().ok_or(Error::Unsupported(
        "Share iCloud Analytics SET needs altDSID from Accounts store",
    ))?;
    let helper = crate::user_store::sidecar_helper(
        "SS2_IDMS_HELPER",
        option_env!("SS2_IDMS_HELPER"),
        "ss2-idms",
    )
    .ok_or_else(|| Error::Unsupported("ss2-idms helper missing for Share iCloud Analytics SET"))?;
    let token = if on { "on" } else { "off" };
    let output = Command::new(&helper)
        .args(["icloud-analytics", &alt, token])
        .output()
        .map_err(|e| Error::Database(format!("ss2-idms spawn: {e}")))?;
    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Database(format!(
            "Share iCloud Analytics SET via AuthKit failed (ss2-idms exit {code}): {stderr}"
        )));
    }
    // Prefer live Accounts mirror after a successful IDMS write.
    match share_icloud_analytics() {
        Some(v) if v == on => Ok(()),
        Some(_) => Err(Error::Unsupported(
            "Share iCloud Analytics SET did not stick in Accounts mirror",
        )),
        None => Ok(()), // helper printed success; mirror lag
    }
}

/// `LocationAccessRecordsAge` is the retention window written by
/// `CLLocationAccessRecorder`; `0` is off (shipped default). Public tokens:
/// `off` / `7-days` (Settings change-duration copy).
pub fn location_access_days() -> Option<i64> {
    prefs::get_i32_app("com.apple.locationaccessstored", "LocationAccessRecordsAge")
        .ok()
        .flatten()
        .map(i64::from)
}

/// Public token for Location Access Report (`off` / `7-days` / `—`).
pub fn location_access_report_token() -> &'static str {
    match location_access_days() {
        Some(0) | None => "off",
        Some(7) => "7-days",
        Some(_) => "on", // non-zero age Settings still treats as active
    }
}

fn parse_location_access_days(token: &str) -> Result<i64> {
    match token.trim() {
        "off" | "0" => Ok(0),
        "7-days" | "7" | "on" => Ok(7),
        other => other
            .parse::<i64>()
            .map_err(|_| Error::Unsupported("location-access-report expects off|7-days")),
    }
}

pub fn set_location_access_days(days: i64) -> Result<()> {
    // Settings `LocationAccessReportModel` →
    // `CLLocationAccessRecorder.setLocationAccessRecordAsActiveForDays:completionHandler:`.
    // Plist Age alone does not surface the Privacy root row (proven 2026-12-06).
    let helper = crate::user_store::sidecar_helper(
        "SS2_LOCACCESS_HELPER",
        option_env!("SS2_LOCACCESS_HELPER"),
        "ss2-locaccess",
    )
    .ok_or_else(|| {
        Error::Unsupported("ss2-locaccess helper missing for Location Access Report SET")
    })?;
    let output = if days <= 0 {
        Command::new(&helper).args(["off"]).output()
    } else {
        Command::new(&helper)
            .args(["set", &days.to_string()])
            .output()
    }
    .map_err(|e| Error::Database(format!("ss2-locaccess spawn: {e}")))?;
    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Database(format!(
            "Location Access Report SET via CLLocationAccessRecorder failed (ss2-locaccess exit {code}): {stderr}"
        )));
    }
    match location_access_days() {
        Some(v) if (days <= 0 && v == 0) || (days > 0 && v == days) => Ok(()),
        Some(_) => Err(Error::Unsupported(
            "Location Access Report SET did not stick in locationaccessstored",
        )),
        None if days <= 0 => Ok(()),
        None => Ok(()), // helper printed success; prefs lag
    }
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

/// Where a Privacy & Security URL should land in the pane.
///
/// The appex publishes the `Privacy_*` reveal keys (`Privacy_Camera`,
/// `Privacy_Automation`, …); most map to one permission group, while a few
/// (`Privacy_Analytics`, `Privacy_Advertising`) own a non-TCC Settings row in
/// the same pane. `group` is the exact Slint group heading, so a client can
/// select the destination without re-deriving Settings' labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivacyRoute {
    pub page: &'static str,
    pub group: &'static str,
    pub service: Option<String>,
    pub client: Option<String>,
    pub anchor: &'static str,
}

/// `(compact lowercase token, group title, stable anchor)`.
///
/// Tokens come from `SecurityPrivacyExtension`'s `Privacy_*` strings and the
/// `revealElementKeyName` values in `TCCServiceList.plist`. Compact matching
/// accepts `Privacy_LocationServices`, `privacy_location_services` and
/// `Privacy-location-services` alike.
const URL_ROUTES: &[(&str, &str, &str)] = &[
    ("location", "Location Services", "location"),
    ("locationservices", "Location Services", "location"),
    ("systemservices", "Location Services", "location-system-services"),
    ("contacts", "Contacts", "contacts"),
    ("addressbook", "Contacts", "contacts"),
    ("calendars", "Calendars", "calendars"),
    ("calendar", "Calendars", "calendars"),
    ("reminders", "Reminders", "reminders"),
    ("photos", "Photos", "photos"),
    ("bluetooth", "Bluetooth", "bluetooth"),
    ("localnetwork", "Local Network", "local-network"),
    ("microphone", "Microphone", "microphone"),
    ("camera", "Camera", "camera"),
    ("motion", "Motion & Fitness", "motion-fitness"),
    ("motionfitness", "Motion & Fitness", "motion-fitness"),
    ("homekit", "Home", "home"),
    ("home", "Home", "home"),
    ("speech", "Speech Recognition", "speech-recognition"),
    ("speechrecognition", "Speech Recognition", "speech-recognition"),
    ("media", "Media & Apple Music", "media"),
    ("filesandfolders", "Files & Folders", "files-folders"),
    ("desktopfolder", "Files & Folders", "files-folders"),
    ("documentsfolder", "Files & Folders", "files-folders"),
    ("downloadsfolder", "Files & Folders", "files-folders"),
    ("networkvolume", "Files & Folders", "files-folders"),
    ("removablevolume", "Files & Folders", "files-folders"),
    ("appcontainer", "Full Disk Access", "full-disk-access"),
    ("allfiles", "Full Disk Access", "full-disk-access"),
    ("focus", "Focus", "focus"),
    ("accessibility", "Device Control and Data Access", "accessibility"),
    ("listenevent", "Input Monitoring", "input-monitoring"),
    ("inputmonitoring", "Input Monitoring", "input-monitoring"),
    ("remotedesktop", "Remote Desktop", "remote-desktop"),
    ("screencapture", "Screen & System Audio Recording", "screen-recording"),
    ("recording", "Screen & System Audio Recording", "screen-recording"),
    ("passkeyaccess", "Passkeys Access for Web Browsers", "passkeys"),
    ("passkeys", "Passkeys Access for Web Browsers", "passkeys"),
    ("automation", "Automation", "automation"),
    ("appleevents", "Automation", "automation"),
    ("appbundles", "App Management", "app-management"),
    ("appmanagement", "App Management", "app-management"),
    ("devtools", "Developer Tools", "developer-tools"),
    ("developer", "Developer Tools", "developer-tools"),
    ("pasteboard", "Paste from Other Apps", "pasteboard"),
    ("analytics", "Analytics & Improvements", "analytics"),
    ("advertising", "Apple Advertising", "advertising"),
    (
        "appleintelligencereport",
        "Apple Intelligence Report",
        "apple-intelligence-report",
    ),
    (
        "locationaccessreport",
        "Location Access Report",
        "location-access-report",
    ),
    ("nuditydetection", "Security", "sensitive-content"),
];

/// Stable proto / deep-link slug (`privacy-{anchor}`) for a permission group.
pub fn group_anchor(group: &PermissionGroup) -> &'static str {
    URL_ROUTES
        .iter()
        .find(|(_, title, _)| *title == group.title)
        .map(|(_, _, anchor)| *anchor)
        .unwrap_or_else(|| group.add_alias.unwrap_or("privacy"))
}

/// Slint nested page id (`privacy-location`, …) for a route anchor.
pub fn nested_page_id(anchor: &str) -> String {
    format!("privacy-{anchor}")
}

fn compact_url_token(token: &str) -> String {
    token
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

/// Resolve a Settings deep link to a Privacy pane destination.
///
/// Accepts the Apple forms (`x-apple.systempreferences:…?Privacy_Camera`) and
/// the crate's own `ss2://privacy?service=…&client=…`. A client on the ss2
/// form is preserved so the caller can select that app's row.
pub fn route_url(url: &str) -> Result<PrivacyRoute> {
    let url = url.trim();
    if let Some(rest) = url
        .strip_prefix("ss2://privacy?")
        .or_else(|| url.strip_prefix("ss2:privacy?"))
    {
        let mut service_token = None;
        let mut client = None;
        for part in rest.split('&') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            match key {
                "service" => service_token = Some(urlencoding_decode(value)),
                "client" | "bundle" | "path" => client = Some(urlencoding_decode(value)),
                _ => {}
            }
        }
        let service_token = service_token
            .ok_or_else(|| Error::Unsupported("ss2://privacy needs a service parameter"))?;
        let service = resolve_service(&service_token)?;
        let group = service_title(&service);
        let anchor = URL_ROUTES
            .iter()
            .find(|(_, title, _)| *title == group)
            .map(|(_, _, anchor)| *anchor)
            .unwrap_or("privacy");
        return Ok(PrivacyRoute {
            page: "privacy",
            group,
            service: Some(service),
            client,
            anchor,
        });
    }

    // Read the token from the query, not the bundle id: Golden Gate's pane URL
    // is `com.apple.settings.PrivacySecurity.extension?Privacy_Camera`, and
    // searching the whole string would match `PrivacySecurity`.
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or(url);
    let lower = query.to_ascii_lowercase();
    let Some(idx) = lower.find("privacy") else {
        return Err(Error::Unsupported("not a Privacy Settings or ss2:// URL"));
    };
    let rest = &query[idx + "privacy".len()..];
    let rest = rest
        .strip_prefix('_')
        .or_else(|| rest.strip_prefix('-'))
        .unwrap_or(rest);
    let token = rest
        .split(|ch: char| ch == '&' || ch == '#' || ch == ' ' || ch == '?')
        .next()
        .unwrap_or_default();
    if token.is_empty() {
        return Err(Error::Unsupported("Privacy URL has no section token"));
    }
    let key = compact_url_token(token);
    let Some((_, group, anchor)) = URL_ROUTES.iter().find(|(known, _, _)| *known == key) else {
        return Err(Error::Unsupported("unknown Privacy_* URL"));
    };
    let service = resolve_service(&format!("privacy_{}", token.to_ascii_lowercase())).ok();
    Ok(PrivacyRoute {
        page: "privacy",
        group,
        service,
        client: None,
        anchor,
    })
}

/// Maps `ss2://privacy?...` and Apple `x-apple.systempreferences:?Privacy_*`.
pub fn parse_request_url(url: &str) -> Option<(String, Option<String>)> {
    let route = route_url(url).ok()?;
    Some((route.service?, route.client))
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
        out.push(if bytes[i] == b'+' {
            ' '
        } else {
            value[i..].chars().next().unwrap_or(' ')
        });
        i += value[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    out
}

/// Path of the per-user TCC database the crate reads and writes.
pub fn user_tcc_db_path() -> Result<PathBuf> {
    user_tcc_path()
}

/// Golden Gate moved the per-user TCC database out of `$HOME/Library` into a
/// per-user ProtectedSystem container. The container UUID is neither stable nor
/// derivable, and `REG.db` still lists the retired `$HOME` path, so resolve the
/// live database by owner uid instead of trusting either path.
const PROTECTED_TCC_ROOT: &str = "/private/var/containers/Data/ProtectedSystem";

fn user_tcc_path() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        let legacy = PathBuf::from(home).join(USER_TCC);
        if legacy.exists() {
            return Ok(legacy);
        }
    }
    protected_user_tcc_path().ok_or(Error::Unsupported("user TCC.db not found"))
}

/// Scan the ProtectedSystem containers for a TCC database owned by this user.
///
/// A root `ss2` run cannot claim a user's database, so the caller's real uid is
/// compared with the file owner. If several containers qualify on one uid, the
/// most recently modified database wins; that is the one `tccd` is writing.
fn protected_user_tcc_path() -> Option<PathBuf> {
    let uid = unsafe { libc::getuid() };
    let mut found: Option<(SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(PROTECTED_TCC_ROOT).ok()? {
        let entry = entry.ok()?;
        let candidate = entry.path().join("Data").join(USER_TCC);
        let Ok(meta) = fs::metadata(&candidate) else {
            continue;
        };
        use std::os::unix::fs::MetadataExt;
        if meta.uid() != uid {
            continue;
        }
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        if found.as_ref().is_none_or(|(seen, _)| modified > *seen) {
            found = Some((modified, candidate));
        }
    }
    found.map(|(_, path)| path)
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
    if writable(path) {
        return sqlite(path, sql);
    }
    let path = path.to_str().ok_or(Error::Unsupported("TCC path"))?;
    crate::privileged::output("/usr/bin/sqlite3", &[path, sql])
}

fn writable(path: &Path) -> bool {
    fs::OpenOptions::new().append(true).open(path).is_ok()
}

fn parse_grants(text: &str, scope: &str) -> Vec<TccGrant> {
    let mut grants = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(9, '|');
        let (Some(service), Some(client), Some(kind), Some(auth), Some(modified)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let csreq = parts.next().unwrap_or("");
        let indirect_type = parts.next().unwrap_or("0");
        let indirect = parts.next().unwrap_or("");
        let identity = parts.next().unwrap_or("");
        let indirect = indirect.trim();
        grants.push(TccGrant {
            service: service.to_owned(),
            client: client.to_owned(),
            client_type: kind.parse().unwrap_or(0),
            auth_value: auth.parse().unwrap_or(0),
            last_modified: modified.parse().unwrap_or(0),
            scope: scope.to_owned(),
            code_requirement: decode_hex(csreq).filter(|blob| !blob.is_empty()),
            indirect_object: (!indirect.is_empty() && indirect != "UNUSED")
                .then(|| indirect.to_owned()),
            indirect_object_type: indirect_type.parse().unwrap_or(0),
            indirect_identity: decode_hex(identity).filter(|blob| !blob.is_empty()),
        });
    }
    grants
}

fn load_db(path: &Path, scope: &str) -> Vec<TccGrant> {
    sqlite(
        path,
        "SELECT service, client, client_type, auth_value, last_modified, hex(csreq), \
         indirect_object_identifier_type, indirect_object_identifier, \
         hex(indirect_object_code_identity) FROM access;",
    )
    .ok()
    .map(|text| parse_grants(&text, scope))
    .unwrap_or_default()
}

fn firewall_on() -> bool {
    output(
        "/usr/libexec/ApplicationFirewall/socketfilterfw",
        &["--getglobalstate"],
    )
    .unwrap_or_default()
    .to_ascii_lowercase()
    .contains("enabled")
}

/// FileVault state as `fdesetup` reports it.
///
/// `fdesetup status -verbose` distinguishes plain on/off from the transitional
/// strings ("Off, but will be enabled after the next restart", "On, but needs
/// to be restarted to finish"), reports conversion progress and deferred
/// enablement. The boolean `on` alone hides all of that, so the crate keeps the
/// parsed detail alongside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileVaultStatus {
    pub on: bool,
    /// Kebab token: `off`, `on`, `off-pending-enable`, `on-pending-restart`,
    /// `off-pending-revert`.
    pub state: String,
    /// `fdesetup supportsauthrestart`; Settings' authenticated-restart support.
    pub authenticated_restart: bool,
    /// `Some(user)` when deferred enablement is active; `Some("")` when active
    /// but the line names no user.
    pub deferred_user: Option<String>,
    /// Raw "Encryption/Decryption in progress: …" line while a conversion runs.
    pub progress: Option<String>,
}

impl FileVaultStatus {
    pub fn read() -> Option<Self> {
        let text = output("/usr/bin/fdesetup", &["status", "-verbose"])?;
        let authenticated_restart = output("/usr/bin/fdesetup", &["supportsauthrestart"])
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Some(Self::from_status(&text, authenticated_restart))
    }

    fn from_status(text: &str, authenticated_restart: bool) -> Self {
        let mut on = false;
        let mut state = "unavailable".to_string();
        let mut deferred_user = None;
        let mut progress = None;
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(rest) = line.strip_prefix("FileVault is ") {
                let (flag, token) = if rest.starts_with("On, but needs to be restarted") {
                    (true, "on-pending-restart")
                } else if rest.starts_with("On") {
                    (true, "on")
                } else if rest.starts_with("Off, but will be enabled after the next restart") {
                    (false, "off-pending-enable")
                } else if rest.starts_with("Off, but needs to be restarted") {
                    (false, "off-pending-revert")
                } else if rest.starts_with("Off") {
                    (false, "off")
                } else {
                    continue;
                };
                on = flag;
                state = token.to_string();
            } else if line.starts_with("Deferred enablement appears to be active") {
                let user = line
                    .split_once("user '")
                    .and_then(|(_, rest)| rest.strip_suffix("'."))
                    .unwrap_or("")
                    .to_string();
                deferred_user = Some(user);
            } else if line.starts_with("Encryption in progress")
                || line.starts_with("Decryption in progress")
            {
                progress = Some(line.to_string());
            }
        }
        Self {
            on,
            state,
            authenticated_restart,
            deferred_user,
            progress,
        }
    }
}

/// One FileVault-enabled user from `fdesetup list`.
///
/// The command is root-only and prints `name,uuid` per line. Settings shows
/// the same users in the FileVault detail sheet; the crate keeps the name and
/// GUID so the client can render both without parsing shell text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileVaultUser {
    pub name: String,
    pub uuid: String,
}

impl FileVaultUser {
    pub fn key(&self) -> String {
        format!("filevault-user:{}", self.name)
    }
}

/// FileVault-enabled users (`sudo -n fdesetup list`).
///
/// `None` when passwordless sudo is unavailable, so the client can say the
/// list is unreadable instead of claiming FileVault has no users.
pub fn filevault_users() -> Option<Vec<FileVaultUser>> {
    let text = crate::privileged::output("/usr/bin/fdesetup", &["list"]).ok()?;
    Some(parse_filevault_users(&text))
}

fn parse_filevault_users(text: &str) -> Vec<FileVaultUser> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let (name, uuid) = line.split_once(',')?;
            let name = name.trim();
            let uuid = uuid.trim();
            if name.is_empty() || uuid.is_empty() {
                return None;
            }
            Some(FileVaultUser {
                name: name.to_owned(),
                uuid: uuid.to_owned(),
            })
        })
        .collect()
}

fn lockdown_on() -> bool {
    prefs::get_bool_app("com.apple.LockdownMode", "Enabled")
        .ok()
        .flatten()
        .or_else(|| {
            prefs::get_bool_app("com.apple.security.LockdownMode", "Enabled")
                .ok()
                .flatten()
        })
        .unwrap_or(false)
}

pub fn get() -> Result<PrivacyStatus> {
    let user_grants = user_tcc_path()
        .ok()
        .map(|path| load_db(&path, "user"))
        .unwrap_or_default();
    let system_grants = load_db(Path::new(SYSTEM_TCC), "system");
    let filevault_detail = FileVaultStatus::read();
    let filevault_users = filevault_users();
    let lockdown_detail = LockdownStatus::read();
    let diagnostics = DiagnosticsStatus::read();
    let gatekeeper_detail = GatekeeperStatus::read();
    Ok(PrivacyStatus {
        user_grants,
        system_grants,
        gatekeeper_assessments: gatekeeper_detail
            .as_ref()
            .map(|value| value.assessments)
            .unwrap_or_else(gatekeeper_assessments),
        gatekeeper_source: gatekeeper_detail
            .as_ref()
            .map(|value| value.source.clone())
            .unwrap_or_else(gatekeeper_source),
        gatekeeper_detail,
        firewall: firewall_on(),
        filevault: filevault_detail.as_ref().is_some_and(|value| value.on),
        filevault_detail,
        filevault_users,
        lockdown_mode: lockdown_detail
            .as_ref()
            .map(|value| value.enabled)
            .unwrap_or_else(lockdown_on),
        lockdown_detail,
        personalized_ads: personalized_ads(),
        share_mac_analytics: diagnostics
            .as_ref()
            .and_then(|value| value.auto_submit)
            .or_else(share_mac_analytics),
        share_siri_analytics: share_siri_analytics(),
        improve_assistive_voice: improve_assistive_voice(),
        share_with_app_developers: diagnostics
            .as_ref()
            .and_then(|value| value.third_party)
            .or_else(share_with_app_developers),
        share_icloud_analytics: share_icloud_analytics(),
        diagnostics,
        location_access_days: location_access_days(),
        location_enabled: crate::location::global_enabled(),
        location_clients: crate::location::clients().unwrap_or_default(),
        security_improvements: crate::security_improvements::enabled(),
        privacy_indicators: crate::privacy_indicator::enabled(),
        apple_intelligence_report: apple_intelligence_report(),
        auto_logout: auto_logout(),
        preferences_lock: preferences_lock(),
        system_extensions: system_extensions().unwrap_or_default(),
        sensitive_content: SensitiveContentStatus::read(),
        advertising: AdvertisingStatus::read(),
        managed: ManagedStatus::read(),
        accessories: accessories(),
        secure_token: current_secure_token(),
    })
}

/// Requests that have not been answered yet (`auth_value == 1`).
///
/// Earlier versions returned every non-allow row here, which labelled a host
/// with 47 recorded denials as having 47 "pending" requests. Denials and
/// limited grants are decisions, not pending prompts; use [`denied`] and
/// [`limited`] to count them.
pub fn pending(status: &PrivacyStatus) -> Vec<TccGrant> {
    status
        .user_grants
        .iter()
        .chain(status.system_grants.iter())
        .filter(|grant| grant.undetermined())
        .cloned()
        .collect()
}

/// Recorded deny decisions (`auth_value == 0`).
pub fn denied(status: &PrivacyStatus) -> Vec<TccGrant> {
    status
        .user_grants
        .iter()
        .chain(status.system_grants.iter())
        .filter(|grant| grant.denied())
        .cloned()
        .collect()
}

/// Limited grants such as Photos' selected-items scope (`auth_value == 3`).
pub fn limited(status: &PrivacyStatus) -> Vec<TccGrant> {
    status
        .user_grants
        .iter()
        .chain(status.system_grants.iter())
        .filter(|grant| grant.limited())
        .cloned()
        .collect()
}

pub fn gatekeeper_assessments() -> bool {
    if let Some(status) = GatekeeperStatus::read() {
        return status.assessments;
    }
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

/// Columns the crate depends on when it writes a TCC decision. The access
/// table has grown over time (`indirect_object_identifier`, `auth_reason`,
/// `auth_version`, `csreq`, …); refuse to write if a future schema drops one of
/// these rather than guessing.
const REQUIRED_ACCESS_COLUMNS: [&str; 4] = ["service", "client", "client_type", "auth_value"];

/// Column names from `PRAGMA table_info(access);`, whose rows are
/// `cid|name|type|notnull|dflt_value|pk`.
fn schema_columns(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.split('|').nth(1))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

fn missing_access_columns(columns: &[String]) -> Vec<&'static str> {
    REQUIRED_ACCESS_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect()
}

/// Read the schema version and validate the `access` table before a write.
/// Returns `PRAGMA user_version` so the backup name records which schema it
/// captured.
fn ensure_schema(path: &Path) -> Result<i64> {
    let pragma = |sql: &str| -> Result<String> {
        if path.starts_with("/Library/") {
            sqlite_privileged(path, sql)
        } else {
            sqlite(path, sql)
        }
    };
    let version = pragma("PRAGMA user_version;")?
        .trim()
        .parse::<i64>()
        .unwrap_or(0);
    let columns = schema_columns(&pragma("PRAGMA table_info(access);")?);
    if columns.is_empty() {
        return Err(Error::Unsupported("TCC.db has no access table"));
    }
    let missing = missing_access_columns(&columns);
    if !missing.is_empty() {
        return Err(Error::Database(format!(
            "unsupported TCC schema: access is missing {}",
            missing.join(", ")
        )));
    }
    Ok(version)
}

/// Snapshot written before a TCC mutation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TccBackup {
    pub path: PathBuf,
    /// Journal mode persisted in the snapshot (`delete`, `wal`, …).
    pub journal_mode: String,
    pub bytes: u64,
}

fn backup_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    Ok(PathBuf::from(home).join("Library/Application Support/ss2/tcc-backups"))
}

/// Copy a TCC database through SQLite's online backup API.
///
/// `fs::copy` of a live database can capture a torn page set while `tccd` is
/// writing, and it ignores a `-wal`/`-shm` sidecar entirely. `.backup` takes a
/// transaction-consistent snapshot in every journal mode, then the snapshot is
/// opened and `PRAGMA integrity_check` must return `ok` before the caller is
/// allowed to mutate the live store.
fn backup_db(path: &Path, schema_version: i64) -> Result<TccBackup> {
    backup_db_to(path, schema_version, &backup_dir()?)
}

fn backup_db_to(path: &Path, schema_version: i64, dir: &Path) -> Result<TccBackup> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    fs::create_dir_all(dir)?;
    let stem = format!(
        "{}-{stamp}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("TCC")
    );
    let mut dest = dir.join(format!("{stem}-v{schema_version}.db"));
    if dest.exists() {
        // Two mutations inside one second must not share a snapshot name.
        // The schema tag stays last so the name still parses.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.subsec_nanos())
            .unwrap_or(0);
        dest = dir.join(format!("{stem}-{nanos}-v{schema_version}.db"));
    }
    let source = path.to_str().ok_or(Error::Unsupported("TCC path"))?;
    let dest_sql = dest.to_string_lossy().replace('\'', "''");
    let output = Command::new("/usr/bin/sqlite3")
        .args([source, ".timeout 5000", &format!(".backup '{dest_sql}'")])
        .output()?;
    if !output.status.success() {
        let _ = fs::remove_file(&dest);
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Database(format!(
            "TCC backup failed: {}",
            err.trim()
        )));
    }
    let mut backup = TccBackup {
        path: dest,
        journal_mode: String::new(),
        bytes: 0,
    };
    let query = |sql: &str| -> Result<String> {
        let out = Command::new("/usr/bin/sqlite3")
            .arg(&backup.path)
            .arg(sql)
            .output()?;
        if !out.status.success() {
            return Err(Error::Database(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let integrity = query("PRAGMA integrity_check;")?;
    if integrity != "ok" {
        let _ = fs::remove_file(&backup.path);
        return Err(Error::Database(format!(
            "TCC backup integrity_check: {integrity}"
        )));
    }
    backup.journal_mode = query("PRAGMA journal_mode;")?;
    backup.bytes = fs::metadata(&backup.path).map(|m| m.len()).unwrap_or(0);
    Ok(backup)
}

/// Newest snapshot in `~/Library/Application Support/ss2/tcc-backups`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TccBackupStatus {
    pub path: String,
    pub journal_mode: String,
    pub integrity: String,
    pub bytes: u64,
    pub schema_version: i64,
}

impl TccBackupStatus {
    pub fn read() -> Option<Self> {
        Self::read_from(&backup_dir().ok()?)
    }

    pub fn read_from(dir: &Path) -> Option<Self> {
        let mut newest: Option<(SystemTime, PathBuf)> = None;
        for entry in fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("db") {
                continue;
            }
            let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
                continue;
            };
            if newest.as_ref().is_none_or(|(at, _)| modified > *at) {
                newest = Some((modified, path));
            }
        }
        let (_, path) = newest?;
        let query = |sql: &str| -> Option<String> {
            let out = Command::new("/usr/bin/sqlite3")
                .arg(&path)
                .arg(sql)
                .output()
                .ok()?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        };
        let schema_version = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.rsplit_once("-v"))
            .and_then(|(_, tail)| tail.trim_end_matches(".db").parse().ok())
            .unwrap_or(0);
        Some(Self {
            path: path.to_string_lossy().into_owned(),
            journal_mode: query("PRAGMA journal_mode;").unwrap_or_else(|| "unknown".into()),
            integrity: query("PRAGMA integrity_check;").unwrap_or_else(|| "unknown".into()),
            bytes: fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0),
            schema_version,
        })
    }
}

/// Restore a snapshot taken by [`backup_db`] over a live TCC database.
///
/// Only snapshots under the crate's backup directory are accepted, so an
/// arbitrary SQLite file cannot be promoted to the permission store. The live
/// database is snapshotted first, its schema version must match the snapshot's,
/// and the restored file must pass `PRAGMA quick_check` before `tccd` reloads.
pub fn restore_backup(snapshot: &Path) -> Result<TccBackup> {
    let dir = fs::canonicalize(backup_dir()?).map_err(|_| {
        Error::Unsupported("no TCC backups exist yet; take one with a write first")
    })?;
    let snapshot = fs::canonicalize(snapshot)
        .map_err(|_| Error::Unsupported("TCC snapshot not found"))?;
    if !snapshot.starts_with(&dir) {
        return Err(Error::Unsupported(
            "TCC restore source must be an ss2 snapshot in the backup directory",
        ));
    }
    let read = |path: &Path, sql: &str| -> Result<String> {
        let out = Command::new("/usr/bin/sqlite3").arg(path).arg(sql).output()?;
        if !out.status.success() {
            return Err(Error::Database(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let integrity = read(&snapshot, "PRAGMA integrity_check;")?;
    if integrity != "ok" {
        return Err(Error::Database(format!(
            "TCC snapshot integrity_check: {integrity}"
        )));
    }

    let live = PathBuf::from(SYSTEM_TCC);
    let live_version = ensure_schema(&live)?;
    let snapshot_version = read(&snapshot, "PRAGMA user_version;")?
        .parse::<i64>()
        .unwrap_or(0);
    if snapshot_version != live_version {
        return Err(Error::Unsupported(
            "TCC snapshot schema differs from the live database",
        ));
    }

    let safety = backup_db(&live, live_version)?;
    let source_sql = snapshot.to_string_lossy().replace('\'', "''");
    let live_sql = live.to_string_lossy();
    privileged::output(
        "/usr/bin/sqlite3",
        &[&live_sql, &format!(".restore '{source_sql}'")],
    )?;
    let check = read(&live, "PRAGMA quick_check;")?;
    if check != "ok" {
        return Err(Error::Database(format!(
            "TCC restore quick_check: {check}; undo with {}",
            safety.path.display()
        )));
    }
    reload_tccd();
    Ok(safety)
}

fn sql_literal(value: &str) -> Result<String> {
    if value.is_empty()
        || !value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '.' | '_' | '-' | '/' | ' ' | ':' | '@' | '+' | ',')
        })
    {
        return Err(Error::Unsupported(
            "TCC client/service has unsupported characters",
        ));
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

fn bundle_path(bundle: &str) -> Option<PathBuf> {
    let output = Command::new("/usr/bin/mdfind")
        .arg(format!("kMDItemCFBundleIdentifier == '{bundle}'"))
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| line.ends_with(".app"))
        .map(PathBuf::from)
}

fn codesign_requirement(path: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-d", "-r-", path.to_str()?])
        .output()
        .ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    text.lines().find_map(|line| {
        // Ad-hoc / implicit requirements print as `# designated => …`.
        let line = line.strip_prefix("# ").unwrap_or(line);
        line.strip_prefix("designated => ").map(str::to_owned)
    })
}

fn csreq_blob(client: &str) -> Option<Vec<u8>> {
    let path = if client.starts_with('/') {
        PathBuf::from(client)
    } else {
        bundle_path(client)?
    };
    let requirement = codesign_requirement(&path)?;
    let dir = std::env::temp_dir();
    let dest = dir.join(format!(
        "ss2-csreq-{}-{}",
        std::process::id(),
        path.file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("client")
    ));
    let mut child = Command::new("/usr/bin/csreq")
        .args(["-r", "-", "-b"])
        .arg(&dest)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        stdin.write_all(requirement.as_bytes()).ok()?;
        stdin.write_all(b"\n").ok()?;
    }
    let status = child.wait().ok()?;
    let bytes = if status.success() {
        fs::read(&dest).ok()
    } else {
        None
    };
    let _ = fs::remove_file(&dest);
    bytes
}

fn hex_blob(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn db_for_service(service: &str) -> Result<PathBuf> {
    if SYSTEM_SERVICES.contains(&service) {
        Ok(PathBuf::from(SYSTEM_TCC))
    } else {
        user_tcc_path()
    }
}

fn reload_tccd() {
    // Golden Gate's `tccd` ignores SIGTERM, so `killall tccd` leaves both the
    // user and system instances running with their old state. `kickstart -k`
    // is the only call that actually replaces the user instance. Resolve the
    // uid at runtime; never assume this machine's login.
    let uid = unsafe { libc::getuid() };
    let label = format!("gui/{uid}/com.apple.tccd");
    let kicked = Command::new("/bin/launchctl")
        .args(["kickstart", "-k", &label])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !kicked {
        // Older hosts do honor SIGTERM; keep the legacy path as a fallback
        // rather than failing the mutation that already committed.
        let _ = Command::new("/usr/bin/killall").args(["tccd"]).status();
    }
    post_access_changed();
}

/// `tccd` posts `com.apple.tcc.access.changed` after it commits a decision
/// (`-[TCCDServer publishAccessChangedEvent:…]`). A direct database write does
/// not run that path, so post the same notify(3) name for Settings, the
/// privacy appex and other observers.
fn post_access_changed() {
    // A failed post must not fail an otherwise committed mutation.
    let _ = crate::notify::post("com.apple.tcc.access.changed");
}

/// Append an explicit checkpoint to a committed TCC mutation.
///
/// Golden Gate's database uses the rollback journal, where `TRUNCATE` is a
/// harmless no-op. A WAL database would otherwise leave the committed pages
/// in `-wal` until `tccd` or a later writer checkpoints them; doing it in the
/// same `sqlite3` invocation keeps the write self-contained. Checkpoint failure
/// (for example a competing reader) must not fail the mutation: SQLite will
/// checkpoint later, and the commit is already durable.
fn with_wal_checkpoint(sql: String) -> String {
    format!("{sql}\nPRAGMA wal_checkpoint(TRUNCATE);")
}

/// Settings "Ask Next Time": keep the client row but return it to prompt
/// state (`auth_value=0`, user-set reason). Distinct from deleting the row.
pub fn reset_client(service: &str, client: &str) -> Result<()> {
    let service = resolve_service(service)?;
    if is_location_service(&service) {
        return crate::location::set_access(client, crate::location::Access::Ask);
    }
    let (client, client_type) = resolve_client(client);
    let path = db_for_service(&service)?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let service_sql = sql_literal(&service)?;
    let client_sql = sql_literal(&client)?;
    let sql = with_wal_checkpoint(format!(
        "UPDATE access SET auth_value=0, auth_reason=3, \
         last_modified=CAST(strftime('%s','now') AS INTEGER) \
         WHERE service='{service_sql}' AND client='{client_sql}' AND client_type={client_type};"
    ));
    if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

/// Settings "Remove": delete the client row entirely so the app must request
/// access again from scratch. Not the same as denying or resetting.
pub fn remove_client(service: &str, client: &str) -> Result<()> {
    let service = resolve_service(service)?;
    if is_location_service(&service) {
        // Location Services has no "remove" row; return it to prompt state.
        return crate::location::set_access(client, crate::location::Access::Ask);
    }
    let (client, client_type) = resolve_client(client);
    let path = db_for_service(&service)?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let service_sql = sql_literal(&service)?;
    let client_sql = sql_literal(&client)?;
    let sql = with_wal_checkpoint(format!(
        "DELETE FROM access WHERE service='{service_sql}' AND client='{client_sql}' \
         AND client_type={client_type};"
    ));
    if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

pub fn set_grant(service: &str, client: &str, allow: bool) -> Result<()> {
    let service = resolve_service(service)?;
    if is_location_service(&service) {
        return crate::location::set_access(
            client,
            if allow {
                crate::location::Access::Allow
            } else {
                crate::location::Access::Never
            },
        );
    }
    let csreq = csreq_blob(client);
    let (client, client_type) = resolve_client(client);
    let path = db_for_service(&service)?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let service_sql = sql_literal(&service)?;
    let client_sql = sql_literal(&client)?;
    let auth = if allow { TCC_AUTH_ALLOWED } else { TCC_AUTH_DENIED };
    let reason = if csreq.is_some() { 4 } else { 3 };
    let csreq_sql = csreq
        .as_deref()
        .map(|bytes| format!("X'{}'", hex_blob(bytes)))
        .unwrap_or_else(|| "NULL".into());
    let sql = with_wal_checkpoint(format!(
        "INSERT INTO access (service, client, client_type, auth_value, auth_reason, auth_version, \
         csreq, indirect_object_identifier_type, indirect_object_identifier, flags, last_modified, \
         last_reminded) VALUES \
         ('{service_sql}', '{client_sql}', {client_type}, {auth}, {reason}, 1, {csreq_sql}, 0, \
         'UNUSED', 0, CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)) \
         ON CONFLICT(service, client, client_type, indirect_object_identifier) DO UPDATE SET \
         auth_value=excluded.auth_value, auth_reason=excluded.auth_reason, \
         csreq=COALESCE(excluded.csreq, access.csreq), \
         indirect_object_identifier_type=0, last_modified=excluded.last_modified, \
         last_reminded=excluded.last_reminded;"
    ));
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

/// Public token for one Automation row.
///
/// Automation is the one permission group whose rows are per sender→target
/// pair, so the pair is part of the key. The sender may be an absolute path
/// (shells and CLI tools), therefore split on the last colon.
pub fn automation_key(sender: &str, target: &str) -> String {
    format!("automation:{sender}:{target}")
}

/// Write one Automation decision.
///
/// Settings stores the controlled app in `access.indirect_object_identifier`
/// with `indirect_object_identifier_type = 0` (bundle identifier) and the
/// requesting app in `client`, which is exactly what
/// `TCCAccessSetForIndirectObject` commits from the privacy appex.
pub fn automation_grant(sender: &str, target: &str, allow: bool) -> Result<()> {
    let target = target.trim();
    if target.is_empty() {
        return Err(Error::Unsupported("automation target bundle is required"));
    }
    let csreq = csreq_blob(sender);
    let (client, client_type) = resolve_client(sender);
    let path = db_for_service("kTCCServiceAppleEvents")?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let client_sql = sql_literal(&client)?;
    let target_sql = sql_literal(target)?;
    let auth = if allow { TCC_AUTH_ALLOWED } else { TCC_AUTH_DENIED };
    let reason = if csreq.is_some() { 4 } else { 3 };
    let csreq_sql = csreq
        .as_deref()
        .map(|bytes| format!("X'{}'", hex_blob(bytes)))
        .unwrap_or_else(|| "NULL".into());
    // The privacy appex builds the row's indirect-object identity from this
    // blob; without it `tccd` drops the record from the Automation pane even
    // though the `access` row exists. It is the controlled app's own
    // requirement, not the sender's.
    let target_identity_sql = csreq_blob(target)
        .as_deref()
        .map(|bytes| format!("X'{}'", hex_blob(bytes)))
        .unwrap_or_else(|| "NULL".into());
    let sql = with_wal_checkpoint(format!(
        "INSERT INTO access (service, client, client_type, auth_value, auth_reason, auth_version, \
         csreq, indirect_object_identifier_type, indirect_object_identifier, \
         indirect_object_code_identity, flags, last_modified, last_reminded) VALUES \
         ('kTCCServiceAppleEvents', '{client_sql}', {client_type}, {auth}, {reason}, 1, \
         {csreq_sql}, 0, '{target_sql}', {target_identity_sql}, 0, \
         CAST(strftime('%s','now') AS INTEGER), CAST(strftime('%s','now') AS INTEGER)) \
         ON CONFLICT(service, client, client_type, indirect_object_identifier) DO UPDATE SET \
         auth_value=excluded.auth_value, auth_reason=excluded.auth_reason, \
         csreq=COALESCE(excluded.csreq, access.csreq), \
         indirect_object_identifier_type=0, \
         indirect_object_code_identity=COALESCE(excluded.indirect_object_code_identity, \
         access.indirect_object_code_identity), \
         last_modified=excluded.last_modified, last_reminded=excluded.last_reminded;"
    ));
    if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

/// Settings "Ask Next Time": keep the sender→target row but make it undecided.
pub fn reset_automation_grant(sender: &str, target: &str) -> Result<()> {
    let (client, client_type) = resolve_client(sender);
    let path = db_for_service("kTCCServiceAppleEvents")?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let client_sql = sql_literal(&client)?;
    let target_sql = sql_literal(target)?;
    let sql = with_wal_checkpoint(format!(
        "UPDATE access SET auth_value={TCC_AUTH_UNKNOWN}, auth_reason=3, \
         last_modified=CAST(strftime('%s','now') AS INTEGER) \
         WHERE service='kTCCServiceAppleEvents' AND client='{client_sql}' \
         AND client_type={client_type} AND indirect_object_identifier='{target_sql}';"
    ));
    if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

/// Remove one sender→target Automation row entirely.
pub fn remove_automation_grant(sender: &str, target: &str) -> Result<()> {
    let (client, client_type) = resolve_client(sender);
    let path = db_for_service("kTCCServiceAppleEvents")?;
    if !path.exists() {
        return Err(Error::Unsupported("TCC.db missing"));
    }
    let schema_version = ensure_schema(&path)?;
    backup_db(&path, schema_version)?;
    let client_sql = sql_literal(&client)?;
    let target_sql = sql_literal(target)?;
    let sql = with_wal_checkpoint(format!(
        "DELETE FROM access WHERE service='kTCCServiceAppleEvents' AND client='{client_sql}' \
         AND client_type={client_type} AND indirect_object_identifier='{target_sql}';"
    ));
    if path.starts_with("/Library/") {
        sqlite_privileged(&path, &sql)?;
    } else {
        sqlite(&path, &sql)?;
    }
    reload_tccd();
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    if let Some(rest) = key.strip_prefix("automation:") {
        let (sender, target) = rest
            .rsplit_once(':')
            .ok_or(Error::Unsupported("automation key is sender:target"))?;
        ensure_grant_unmanaged("kTCCServiceAppleEvents", sender)?;
        return match next {
            "ask" | "reset" => reset_automation_grant(sender, target),
            "remove" => remove_automation_grant(sender, target),
            other => automation_grant(
                sender,
                target,
                matches!(other, "on" | "allow" | "1" | "true"),
            ),
        };
    }
    if let Some(rest) = key.strip_prefix("grant:") {
        let (service, client) = rest
            .split_once(':')
            .ok_or(Error::Unsupported("grant key is service:client"))?;
        ensure_grant_unmanaged(service, client)?;
        return match next {
            "ask" | "reset" => reset_client(service, client),
            "remove" => remove_client(service, client),
            other => set_grant(service, client, matches!(other, "on" | "allow" | "1" | "true")),
        };
    }
    if key.starts_with("location-system") {
        return Err(Error::Unsupported(
            "System Services writes raise the administrator password sheet; use Settings",
        ));
    }
    if let Some(bundle) = key.strip_prefix("location:") {
        let access = crate::location::Access::from_token(next)
            .ok_or(Error::Unsupported("location expects allow, ask or never"))?;
        return crate::location::set_access(bundle, access);
    }
    if let Some(service) = key.strip_prefix("add:") {
        ensure_grant_unmanaged(service, next)?;
        return set_grant(service, next, true);
    }
    if let Some(rest) = key.strip_prefix("reset:") {
        let (service, client) = rest
            .split_once(':')
            .ok_or(Error::Unsupported("reset key is service:client"))?;
        ensure_grant_unmanaged(service, client)?;
        return reset_client(service, client);
    }
    if let Some(rest) = key.strip_prefix("remove:") {
        let (service, client) = rest
            .split_once(':')
            .ok_or(Error::Unsupported("remove key is service:client"))?;
        ensure_grant_unmanaged(service, client)?;
        return remove_client(service, client);
    }
    match key {
        "add-client" => {
            let (service, client) = next.split_once(',').ok_or(Error::Unsupported(
                "add-client expects service,path-or-bundle",
            ))?;
            ensure_grant_unmanaged(service, client)?;
            set_grant(service, client, true)
        }
        "revoke" => {
            let (service, client) = next
                .split_once(',')
                .ok_or(Error::Unsupported("revoke expects service,path-or-bundle"))?;
            ensure_grant_unmanaged(service, client)?;
            set_grant(service, client, false)
        }
        "unblock" => unblock(next),
        "tcc-restore" => restore_backup(Path::new(next)).map(|_| ()),
        "location-enabled" => {
            crate::location::set_global_enabled(matches!(next, "on" | "allow" | "1" | "true"))
        }
        "location-add" => crate::location::add_client(next),
        "security-improvements" => crate::security_improvements::set_enabled(matches!(
            next,
            "on" | "allow" | "1" | "true"
        )),
        "privacy-indicators" => crate::privacy_indicator::set_enabled(matches!(
            next,
            "on" | "allow" | "1" | "true"
        )),
        "apple-intelligence-report" => {
            ensure_control_unmanaged("managed-apple-intelligence-report")?;
            let duration = ReportDuration::from_token(next)
                .ok_or(Error::Unsupported("expected off, 15-minutes or 7-days"))?;
            set_apple_intelligence_report(duration)
        }
        "gatekeeper-source" => set_gatekeeper_source(next),
        "advertising-personalized" => {
            set_personalized_ads(matches!(next, "on" | "allow" | "1" | "true"))
        }
        "advertising-acknowledge-consent" => {
            if next != "run" {
                return Err(Error::Unsupported("expected run"));
            }
            acknowledge_personalized_ads_consent()
        }
        "analytics-share-mac" => {
            ensure_control_unmanaged("managed-diagnostic-submission")?;
            set_share_mac_analytics(matches!(next, "on" | "allow" | "1" | "true"))
        }
        "system-extensions" => Err(Error::Unsupported(
            "system extensions are approved in Login Items & Extensions; read them with get",
        )),
        "auto-logout" => Err(Error::Unsupported(
            "auto-logout is read-only; set it in Privacy & Security > Advanced",
        )),
        "preferences-lock" => Err(Error::Unsupported(
            "preferences-lock is read-only; set it in Privacy & Security > Advanced",
        )),
        "analytics-share-siri" => {
            ensure_control_unmanaged("managed-siri-server-logging")?;
            set_share_siri_analytics(parse_on_off(next)?)
        }
        "analytics-assistive-voice" => set_improve_assistive_voice(parse_on_off(next)?),
        "analytics-share-developers" => {
            ensure_control_unmanaged("managed-diagnostic-submission")?;
            set_share_with_app_developers(matches!(next, "on" | "allow" | "1" | "true"))
        }
        "analytics-share-icloud" => set_share_icloud_analytics(parse_on_off(next)?),
        "location-access-report" => {
            let days = parse_location_access_days(next)?;
            set_location_access_days(days)
        }
        "firewall" => {
            let flag = if matches!(next, "on") { "on" } else { "off" };
            privileged::run(
                "/usr/libexec/ApplicationFirewall/socketfilterfw",
                &["--setglobalstate", flag],
            )
        }
        "filevault" => Err(Error::Unsupported(
            "FileVault enable/disable is a privileged disk op (GET only)",
        )),
        "lockdown-mode" => {
            prefs::set_bool_app("com.apple.LockdownMode", "Enabled", matches!(next, "on"))
        }
        "handle-url" => {
            let (service, client) = handle_url(next)?;
            if let Some(client) = client {
                ensure_grant_unmanaged(&service, &client)?;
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
    use super::{
        group_for_service, parse_request_url, resolve_client, resolve_service, route_url,
        service_scope_label, service_title, AdvertisingStatus, DiagnosticsStatus, FileVaultStatus,
        GatekeeperStatus, LockdownStatus, ReportDuration, SensitiveContentStatus,
        PERMISSION_GROUPS, URL_ROUTES,
    };
    use std::fs;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    // Test-only constructors so the production build links no unused symbols.
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(value: *const std::ffi::c_void);
        fn CFArrayCreateMutable(
            allocator: *const std::ffi::c_void,
            capacity: isize,
            callbacks: *const std::ffi::c_void,
        ) -> *mut std::ffi::c_void;
        fn CFArrayAppendValue(array: *mut std::ffi::c_void, value: *const std::ffi::c_void);
        fn CFStringCreateWithCString(
            allocator: *const std::ffi::c_void,
            string: *const std::os::raw::c_char,
            encoding: u32,
        ) -> *mut std::ffi::c_void;
    }

    #[test]
    fn report_duration_tokens_round_trip() {
        for token in ReportDuration::TOKENS {
            let duration = ReportDuration::from_token(token).unwrap();
            assert_eq!(duration.token(), *token);
        }
        assert_eq!(ReportDuration::from_token("on"), None);
        assert_eq!(ReportDuration::from_token("1-hour"), None);
        assert_eq!(ReportDuration::Off.token(), "off");
    }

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
    fn url_routes_reach_every_permission_group() {
        for group in PERMISSION_GROUPS {
            assert!(
                URL_ROUTES.iter().any(|(_, title, _)| *title == group.title),
                "no Privacy_* route for {}",
                group.title
            );
        }
    }

    #[test]
    fn url_routes_cover_appex_reveal_keys() {
        let cases = [
            ("Privacy_Camera", "Camera", Some("kTCCServiceCamera")),
            ("Privacy_Microphone", "Microphone", Some("kTCCServiceMicrophone")),
            ("Privacy_Location", "Location Services", Some("kTCCServiceLocation")),
            (
                "Privacy_LocationServices",
                "Location Services",
                Some("kTCCServiceLocation"),
            ),
            ("Privacy_SystemServices", "Location Services", None),
            ("Privacy_Automation", "Automation", Some("kTCCServiceAppleEvents")),
            ("Privacy_DevTools", "Developer Tools", Some("kTCCServiceDeveloperTool")),
            ("Privacy_Photos", "Photos", Some("kTCCServicePhotos")),
            ("Privacy_FilesAndFolders", "Files & Folders", None),
            ("Privacy_AllFiles", "Full Disk Access", Some("kTCCServiceSystemPolicyAllFiles")),
            ("Privacy_Analytics", "Analytics & Improvements", None),
            ("Privacy_Advertising", "Apple Advertising", None),
            (
                "Privacy_AppleIntelligenceReport",
                "Apple Intelligence Report",
                None,
            ),
            ("Privacy_NudityDetection", "Security", None),
        ];
        for (token, group, service) in cases {
            let url = format!("x-apple.systempreferences:com.apple.preference.security?{token}");
            let route = route_url(&url).unwrap();
            assert_eq!(route.page, "privacy", "{token}");
            assert_eq!(route.group, group, "{token}");
            assert_eq!(route.service.as_deref(), service, "{token}");
            assert!(!route.anchor.is_empty(), "{token}");
        }
    }

    #[test]
    fn golden_gate_renamed_accessibility_category() {
        // Golden Gate's Privacy pane draws the accessibility category as
        // "Device Control and Data Access" (`Localizable.loctable` key
        // `ACCESSIBILITY`), while the URL token stays `Privacy_Accessibility`.
        assert_eq!(
            service_title("kTCCServiceAccessibility"),
            "Device Control and Data Access"
        );
        assert_eq!(
            service_title("kTCCServicePostEvent"),
            "Device Control and Data Access"
        );
        let route = route_url(
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility",
        )
        .unwrap();
        assert_eq!(route.group, "Device Control and Data Access");
        assert_eq!(route.anchor, "accessibility");
    }

    #[test]
    fn files_and_folders_include_app_data() {
        // `FILE_ACCESS_COMBINED_SUMMARY` says "files, folders, and other app
        // data", and the appex provider lists SystemPolicyAppData beside the
        // folder services.
        let group = group_for_service("kTCCServiceSystemPolicyAppData").expect("app data");
        assert_eq!(group.title, "Files & Folders");
        assert_eq!(
            service_scope_label("kTCCServiceSystemPolicyAppData"),
            Some("App Data")
        );
    }

    #[test]
    fn url_route_is_case_and_separator_tolerant() {
        for url in [
            "x-apple.systempreferences:com.apple.preference.security?privacy_camera",
            "x-apple.systempreferences:com.apple.preference.security?Privacy-Camera",
            "x-apple.systempreferences:com.apple.preference.security?Privacy_camera#top",
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Camera",
        ] {
            assert_eq!(route_url(url).unwrap().group, "Camera", "{url}");
        }
        assert!(route_url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_NotARealSection"
        )
        .is_err());
    }

    #[test]
    fn ss2_route_preserves_client() {
        let route =
            route_url("ss2://privacy?service=camera&client=com.foo.app%20bar").unwrap();
        assert_eq!(route.group, "Camera");
        assert_eq!(route.service.as_deref(), Some("kTCCServiceCamera"));
        assert_eq!(route.client.as_deref(), Some("com.foo.app bar"));
        assert_eq!(route.anchor, "camera");
        assert!(route_url("ss2://privacy?client=com.foo.app").is_err());
        assert!(route_url("ss2://privacy?service=not-a-service").is_err());
    }

    #[test]
    fn settings_titles_match_loctable() {
        assert_eq!(super::service_title("kTCCServiceCamera"), "Camera");
        assert_eq!(super::service_title("kTCCServiceMicrophone"), "Microphone");
        assert_eq!(
            super::service_title("kTCCServiceSystemPolicyAllFiles"),
            "Full Disk Access"
        );
        assert_eq!(
            super::service_title("kTCCServiceListenEvent"),
            "Input Monitoring"
        );
        assert_eq!(
            super::service_title("kTCCServiceScreenCapture"),
            "Screen & System Audio Recording"
        );
        assert_eq!(
            super::service_scope_label("kTCCServiceSystemPolicyDesktopFolder"),
            Some("Desktop Folder")
        );
        assert_eq!(super::client_display_name("com.example.MyApp"), "MyApp");
        assert_eq!(
            super::client_display_name("/usr/local/bin/ffmpeg"),
            "ffmpeg"
        );
    }

    #[test]
    fn authorization_rules_distinguish_password_and_shared() {
        let locked = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>class</key><string>user</string>
<key>authenticate-user</key><true/>
<key>shared</key><true/>
</dict></plist>"#;
        let rule = super::authorization_rule_from_plist(locked).unwrap();
        assert_eq!(rule.class, "user");
        assert!(rule.authenticate_user);
        assert!(rule.shared);

        let open = locked
            .replace("<string>user</string>", "<string>allow</string>")
            .replace("<key>authenticate-user</key><true/>", "");
        let rule = super::authorization_rule_from_plist(&open).unwrap();
        assert_eq!(rule.class, "allow");
        assert!(!rule.authenticate_user);

        let summary = super::PreferencesLock {
            checked: 8,
            requiring_password: 8,
            shared: 8,
        };
        assert!(summary.requires_password());
        assert!(summary.all_shared());
        let open_summary = super::PreferencesLock {
            checked: 8,
            requiring_password: 0,
            shared: 0,
        };
        assert!(!open_summary.requires_password());
        assert!(!open_summary.all_shared());
        assert!(!super::PreferencesLock::default().requires_password());
    }

    #[test]
    fn filevault_status_distinguishes_transitional_states() {
        let on = FileVaultStatus::from_status("FileVault is On.\n", true);
        assert!(on.on);
        assert_eq!(on.state, "on");
        assert!(on.authenticated_restart);

        let pending = FileVaultStatus::from_status(
            "FileVault is Off, but will be enabled after the next restart.\n             Deferred enablement appears to be active for user 'alex'.\n",
            false,
        );
        assert!(!pending.on);
        assert_eq!(pending.state, "off-pending-enable");
        assert_eq!(pending.deferred_user.as_deref(), Some("alex"));
        assert!(!pending.authenticated_restart);

        let reverting = FileVaultStatus::from_status(
            "FileVault is On, but needs to be restarted to finish.\n             Decryption in progress: Percent completed = 42%.\n",
            true,
        );
        assert!(reverting.on);
        assert_eq!(reverting.state, "on-pending-restart");
        assert!(reverting
            .progress
            .as_deref()
            .is_some_and(|line| line.contains("42%")));
    }

    #[test]
    fn filevault_users_parse_name_and_guid() {
        let users = super::parse_filevault_users(
            "alex,A1AF2655-781B-452E-9C6E-28B2A064DA4D\n\
             admin,6758F0D9-53FE-4E8F-85E7-746B89926479\n\
             \n\
             malformed-line\n\
             ,missing-name\n",
        );
        assert_eq!(users.len(), 2);
        assert_eq!(users[0].name, "alex");
        assert_eq!(users[0].uuid, "A1AF2655-781B-452E-9C6E-28B2A064DA4D");
        assert_eq!(users[1].key(), "filevault-user:admin");
        assert!(super::parse_filevault_users("no profiles\n").is_empty());
    }

    #[test]
    fn diagnostics_model_text_is_parsed() {
        let status = DiagnosticsStatus::from_text(
            "auto-submit=on\nthird-party=off\nlocked=off\n",
        )
        .expect("status");
        assert_eq!(status.auto_submit, Some(true));
        assert_eq!(status.third_party, Some(false));
        assert_eq!(status.locked, Some(false));

        let unavailable = DiagnosticsStatus::from_text(
            "auto-submit=unavailable\nthird-party=unavailable\nlocked=unavailable\n",
        )
        .expect("status");
        assert_eq!(unavailable.auto_submit, None);
        assert!(!DiagnosticsStatus::from_text("").is_some());
    }

    #[test]
    fn lockdown_model_text_is_parsed() {
        let off = LockdownStatus::from_text(
            "enabled=off\nenabled-in-account=off\nthreat-notification-date=none\n\
             exemptions=unavailable\n\
             exemptions-error=LockdownMode.LockdownModeManagerError.lockdownModeDisabled\n",
        )
        .expect("status");
        assert!(!off.enabled);
        assert!(!off.enabled_in_account);
        assert_eq!(off.threat_notification_date, None);
        assert_eq!(off.exemptions, None);
        assert_eq!(off.exemptions_error.as_deref(), Some("disabled"));

        let on = LockdownStatus::from_text(
            "enabled=on\nenabled-in-account=on\nthreat-notification-date=1700000000\n\
             exemptions=2\n",
        )
        .expect("status");
        assert!(on.enabled);
        assert_eq!(on.threat_notification_date, Some(1_700_000_000));
        assert_eq!(on.exemptions, Some(2));
        assert!(LockdownStatus::from_text("enabled=on\n").is_none());
    }

    #[test]
    fn sensitive_content_model_text_is_parsed() {
        let status = SensitiveContentStatus::from_text(
            "feature-enabled=on\nrow-enabled=on\nrow-label=Sensitive Content Warning\n\
             state=off\nstate-label=Off\navailable:com.apple.MobileSMS=on\n\
             available:com.apple.mail=off\n",
        )
        .expect("status");
        assert!(status.visible());
        assert_eq!(status.state, Some(false));
        assert_eq!(status.label, "Sensitive Content Warning");
        assert_eq!(status.available_bundles, ["com.apple.MobileSMS"]);
        assert!(SensitiveContentStatus::from_text("state=off\n").is_none());
    }

    #[test]
    fn advertising_model_text_is_parsed() {
        let status = AdvertisingStatus::from_text(
            "personalized=off\nvisible=off\navailable=on\nswitch-enabled=on\ndisabled-reason=0\n\
             consent-ack=0\nconsent-latest=1\nonboarding=on\n",
        )
        .expect("status");
        assert!(!status.personalized);
        assert!(!status.visible);
        assert!(status.available);
        assert!(status.switch_enabled);
        assert_eq!(status.disabled_reason, 0);
        assert_eq!(status.consent_ack, 0);
        assert_eq!(status.consent_latest, 1);
        assert!(status.onboarding);
        assert!(AdvertisingStatus::from_text("personalized=on\n").is_none());
    }

    #[test]
    fn gatekeeper_model_text_maps_picker_values() {
        let status = GatekeeperStatus::from_text(
            "assessments=on\ndeveloper-id=on\nnotarized=on\nsource=app-store-and-known-developers\n",
        )
        .expect("status");
        assert!(status.assessments && status.developer_id && status.notarized);
        assert_eq!(status.source, "app-store-and-known-developers");
        assert_eq!(status.label(), "App Store & Known Developers");

        let anywhere = GatekeeperStatus::from_text(
            "assessments=off\ndeveloper-id=off\nnotarized=off\nsource=anywhere\n",
        )
        .expect("anywhere");
        assert_eq!(anywhere.label(), "Anywhere");
        assert!(GatekeeperStatus::from_text("assessments=on\n").is_none());
        assert!(GatekeeperStatus::from_text("source=bogus\n").is_none());
    }

    #[test]
    fn auto_logout_treats_sub_minimum_delays_as_off() {
        assert!(!super::auto_logout_from_seconds(None));
        assert!(!super::auto_logout_from_seconds(Some(0)));
        assert!(!super::auto_logout_from_seconds(Some(149)));
        assert!(super::auto_logout_from_seconds(Some(150)));
        assert!(super::auto_logout_from_seconds(Some(3600)));
    }

    #[test]
    fn schema_columns_and_missing_detection() {
        let actual = "0|service|TEXT|1||1\n1|client|TEXT|1||2\n2|client_type|INTEGER|1||3\n3|auth_value|INTEGER|1||0\n4|auth_reason|INTEGER|1||0";
        let columns = super::schema_columns(actual);
        assert_eq!(
            columns,
            vec!["service", "client", "client_type", "auth_value", "auth_reason"]
        );
        assert!(super::missing_access_columns(&columns).is_empty());

        let old = "0|service|TEXT|1||1\n1|client|TEXT|1||2";
        let old_columns = super::schema_columns(old);
        assert_eq!(
            super::missing_access_columns(&old_columns),
            vec!["client_type", "auth_value"]
        );
    }

    fn grant(auth_value: i64) -> super::TccGrant {
        super::TccGrant {
            service: "kTCCServiceCamera".into(),
            client: "com.example.app".into(),
            client_type: 0,
            auth_value,
            last_modified: 0,
            scope: "user".into(),
            code_requirement: None,
            indirect_object: None,
            indirect_object_type: 0,
            indirect_identity: None,
        }
    }

    #[test]
    fn grants_parse_stored_code_requirements() {
        let grants = super::parse_grants(
            "kTCCServiceAccessibility|com.example.app|0|2|1700000000|FADE0C00\n\
             kTCCServiceCamera|com.example.other|0|0|1700000001|\n",
            "system",
        );
        assert_eq!(grants.len(), 2);
        assert!(grants[0].pinned());
        assert_eq!(
            grants[0].code_requirement.as_deref(),
            Some(&[0xFA, 0xDE, 0x0C, 0x00][..])
        );
        assert!(!grants[1].pinned());

        assert_eq!(
            super::normalize_requirement("identifier \"a\"   and\n anchor apple"),
            "identifier \"a\" and anchor apple"
        );
        assert_eq!(super::decode_hex("FADE"), Some(vec![0xFA, 0xDE]));
        assert_eq!(super::decode_hex("FAE"), None);
    }

    #[test]
    fn automation_rows_keep_the_controlled_app() {
        let grants = super::parse_grants(
            "kTCCServiceAppleEvents|com.todesktop.230313mzl4w4u92|0|2|1700000000||0|com.apple.Preview|FADE0C00\n\
             kTCCServiceAppleEvents|com.todesktop.230313mzl4w4u92|0|0|1700000001||0|com.apple.systemevents|FADE0C01\n\
             kTCCServiceAppleEvents|/bin/sh|1|2|1700000002||0|com.apple.systemevents|\n\
             kTCCServiceCamera|com.example.app|0|2|1700000003||0|UNUSED|\n",
            "user",
        );
        assert_eq!(grants.len(), 4);
        assert_eq!(grants[0].indirect_object.as_deref(), Some("com.apple.Preview"));
        assert!(grants[0].allowed());
        assert!(!grants[1].allowed());
        assert_eq!(grants[2].client_type, 1);
        assert_eq!(grants[2].indirect_object.as_deref(), Some("com.apple.systemevents"));
        assert_eq!(grants[3].indirect_object, None);
        assert!(grants[0].automation_visible());
        assert!(!grants[2].automation_visible());
        assert_eq!(
            grants[0].key(),
            "automation:com.todesktop.230313mzl4w4u92:com.apple.Preview"
        );
        assert_ne!(grants[0].key(), grants[1].key());
        assert_eq!(grants[3].key(), "grant:kTCCServiceCamera:com.example.app");
    }

    #[test]
    fn automation_key_round_trips_path_senders() {
        let key = super::automation_key("/bin/sh", "com.apple.systemevents");
        assert_eq!(key, "automation:/bin/sh:com.apple.systemevents");
        let rest = key.strip_prefix("automation:").unwrap();
        let (sender, target) = rest.rsplit_once(':').unwrap();
        assert_eq!(sender, "/bin/sh");
        assert_eq!(target, "com.apple.systemevents");
    }

    #[test]
    fn code_requirement_report_counts_every_state() {
        let mut report = super::CodeRequirementReport::default();
        for (index, state) in [
            super::CodeRequirementState::Match,
            super::CodeRequirementState::Match,
            super::CodeRequirementState::Stale,
            super::CodeRequirementState::Unpinned,
            super::CodeRequirementState::Unknown,
        ]
        .into_iter()
        .enumerate()
        {
            report.record("kTCCServiceCamera", &format!("com.example.{index}"), state);
        }
        assert_eq!(report.total(), 5);
        assert_eq!(report.matched, 2);
        assert_eq!(report.stale, 1);
        assert_eq!(report.unpinned, 1);
        assert_eq!(report.unknown, 1);
    }

    #[test]
    fn secure_token_text_maps_both_answers() {
        assert_eq!(
            super::parse_secure_token(
                "2026-12-06 sysadminctl[1:2] Secure token is ENABLED for user alice"
            ),
            Some(true)
        );
        assert_eq!(
            super::parse_secure_token("Secure token is DISABLED for user root"),
            Some(false)
        );
        assert_eq!(super::parse_secure_token("no answer"), None);
    }

    #[test]
    fn accessories_collapse_usage_interfaces_and_keep_state() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><array>
 <dict>
  <key>Product</key><string>Apple Internal Keyboard / Trackpad</string>
  <key>VendorID</key><integer>1452</integer>
  <key>ProductID</key><integer>641</integer>
  <key>Transport</key><string>SPI</string>
  <key>LocationID</key><integer>41</integer>
  <key>Built-In</key><true/>
  <key>HIDRMDeviceState</key><string>Allowed</string>
 </dict>
 <dict>
  <key>Product</key><string>Apple Internal Keyboard / Trackpad</string>
  <key>VendorID</key><integer>1452</integer>
  <key>ProductID</key><integer>641</integer>
  <key>Transport</key><string>SPI</string>
  <key>LocationID</key><integer>41</integer>
  <key>Built-In</key><true/>
  <key>HIDRMDeviceState</key><string>Allowed</string>
 </dict>
 <dict>
  <key>Product</key><string>USB Keyboard</string>
  <key>VendorID</key><integer>1</integer>
  <key>ProductID</key><integer>2</integer>
  <key>Transport</key><string>USB</string>
  <key>LocationID</key><integer>7</integer>
  <key>HIDRMDeviceState</key><string>NotApproved</string>
 </dict>
 <dict>
  <key>Product</key><string>Ignored (no policy)</string>
 </dict>
</array></plist>"#;
        let rows = super::accessories_from_text(xml);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].key(), "accessory:apple-internal-keyboard-trackpad");
        assert!(rows[0].approved && rows[0].built_in);
        assert_eq!(rows[0].state, "Allowed");
        assert_eq!(rows[1].key(), "accessory:usb-keyboard");
        assert_eq!(rows[1].state, "NotApproved");
        assert!(!rows[1].approved && !rows[1].built_in);
    }

    #[test]
    fn enrollment_text_and_managed_model_stay_separate() {
        assert_eq!(
            super::parse_enrollment("Enrolled via DEP: No\nMDM enrollment: No\n"),
            (false, false)
        );
        assert_eq!(
            super::parse_enrollment("Enrolled via DEP: Yes\nMDM enrollment: yes\n"),
            (true, true)
        );

        let mut managed = super::ManagedStatus::default();
        assert!(!managed.accessibility_managed("com.example.app"));
        managed.managed_accessibility = vec!["com.example.app".into()];
        assert!(managed.accessibility_managed("com.example.app"));
        assert!(!managed.accessibility_managed("com.example.other"));

        let mut tokens = super::MANAGED_RESTRICTIONS
            .iter()
            .map(|(token, key)| (*token, *key))
            .collect::<Vec<_>>();
        tokens.sort();
        tokens.dedup();
        assert_eq!(tokens.len(), super::MANAGED_RESTRICTIONS.len());
        assert!(tokens
            .iter()
            .any(|(_, key)| *key == "allowDiagnosticSubmission"));
        assert_eq!(
            super::managed_restriction("not-a-token"),
            None,
            "unknown tokens must not fall through to a live preference"
        );
    }

    #[test]
    fn managed_accessibility_array_decodes_cfstrings() {
        unsafe {
            let array = CFArrayCreateMutable(
                std::ptr::null(),
                0,
                std::ptr::null(),
            );
            assert!(!array.is_null());
            for bundle in ["com.example.one", "com.example.two"] {
                let text = std::ffi::CString::new(bundle).unwrap();
                let value = CFStringCreateWithCString(
                    std::ptr::null(),
                    text.as_ptr(),
                    super::CF_STRING_ENCODING_UTF8,
                );
                assert!(!value.is_null());
                CFArrayAppendValue(array, value);
            }
            let values = super::cf_array_strings(array);
            CFRelease(array);
            assert_eq!(
                values,
                vec!["com.example.one".to_string(), "com.example.two".to_string()]
            );
        }
    }

    #[test]
    fn auth_values_classify_decisions_not_pending() {
        assert!(grant(0).denied() && !grant(0).allowed() && !grant(0).undetermined());
        assert!(grant(1).undetermined());
        assert!(grant(2).allowed());
        assert!(grant(3).limited());

        let status = super::PrivacyStatus {
            user_grants: vec![grant(0), grant(1)],
            system_grants: vec![grant(2), grant(3), grant(1)],
            gatekeeper_assessments: false,
            gatekeeper_source: String::new(),
            gatekeeper_detail: None,
            firewall: false,
            filevault: false,
            filevault_detail: None,
            filevault_users: None,
            lockdown_mode: false,
            lockdown_detail: None,
            personalized_ads: None,
            share_mac_analytics: None,
            share_siri_analytics: None,
            improve_assistive_voice: None,
            share_with_app_developers: None,
            share_icloud_analytics: None,
            diagnostics: None,
            location_access_days: None,
            location_enabled: None,
            location_clients: Vec::new(),
            security_improvements: true,
            privacy_indicators: None,
            apple_intelligence_report: None,
            auto_logout: false,
            preferences_lock: None,
            system_extensions: super::SystemExtensionsStatus::default(),
            sensitive_content: None,
            advertising: None,
            managed: super::ManagedStatus::default(),
            accessories: Vec::new(),
            secure_token: None,
        };
        assert_eq!(super::pending(&status).len(), 2);
        assert_eq!(super::denied(&status).len(), 1);
        assert_eq!(super::limited(&status).len(), 1);
    }

    #[test]
    fn system_extension_rows_are_consistent() {
        // The db is world-readable, so this parses on any Mac; an empty list is
        // legitimate when no extension is installed.
        let status = super::system_extensions().unwrap_or_default();
        for extension in &status.extensions {
            assert!(!extension.identifier.is_empty());
            assert_eq!(extension.enabled, extension.state == "activated_enabled");
            assert_eq!(
                extension.pending_approval(),
                extension.state == "activated_waiting_for_user"
            );
            assert_eq!(
                extension.restart_required(),
                extension.state.ends_with("_on_reboot")
            );
        }
        let mut sorted = status.extensions.clone();
        sorted.sort_by(|a, b| a.identifier.cmp(&b.identifier));
        assert_eq!(status.extensions, sorted);
        assert_eq!(
            status.pending(),
            status
                .extensions
                .iter()
                .filter(|extension| extension.pending_approval())
                .count()
        );
    }

    #[test]
    fn system_extension_state_tokens_match_sysextd() {
        // Vocabulary read from sysextd: activated_disabled/enabled/enabling,
        // activated_waiting_for_user, *_on_reboot and
        // terminated_waiting_to_uninstall_on_reboot.
        let extension = |state: &str| super::SystemExtension {
            identifier: "com.example.extension".into(),
            name: "Example".into(),
            team_id: "TEAM".into(),
            version: "1".into(),
            state: state.into(),
            enabled: state == "activated_enabled",
            categories: Vec::new(),
            path: String::new(),
        };
        assert!(extension("activated_enabled").enabled);
        assert!(extension("activated_waiting_for_user").pending_approval());
        assert!(extension("activated_waiting_to_upgrade_on_reboot").restart_required());
        assert!(extension("terminated_waiting_to_uninstall_on_reboot").restart_required());
        assert!(!extension("activated_disabled").pending_approval());
        assert!(!extension("activated_enabled").restart_required());

        let status = super::SystemExtensionsStatus {
            extensions: vec![
                extension("activated_enabled"),
                extension("activated_waiting_for_user"),
            ],
            ..Default::default()
        };
        assert_eq!(status.pending(), 1);
        assert!(!status.restart_required());
        let reboot = super::SystemExtensionsStatus {
            reboot_required: true,
            ..Default::default()
        };
        assert!(reboot.restart_required());
    }

    #[test]
    fn mutation_checkpoint_truncates_wal_sidecar() {
        use std::io::Write;

        let root = std::env::temp_dir().join(format!(
            "ss2-tcc-checkpoint-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("TCC.db");

        // Hold a connection open so the committed row lives in `-wal`
        // instead of being checkpointed when the writer exits.
        let mut writer = Command::new("/usr/bin/sqlite3")
            .arg(&source)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("sqlite3");
        {
            let stdin = writer.stdin.as_mut().expect("stdin");
            stdin
                .write_all(
                    b"PRAGMA journal_mode=WAL;\n\
                      PRAGMA wal_autocheckpoint=0;\n\
                      CREATE TABLE access (service TEXT, client TEXT, client_type INTEGER, auth_value INTEGER);\n\
                      INSERT INTO access VALUES ('kTCCServiceCamera','com.example.first',0,2);\n",
                )
                .unwrap();
            stdin.flush().unwrap();
        }
        let wal = root.join("TCC.db-wal");
        for _ in 0..50 {
            if wal.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(wal.exists(), "WAL sidecar should exist while the writer is open");

        let sql = super::with_wal_checkpoint(
            "INSERT INTO access VALUES ('kTCCServiceCamera','com.example.second',0,2);".into(),
        );
        super::sqlite(&source, &sql).expect("mutation");
        let wal_bytes = fs::metadata(&wal).map(|value| value.len()).unwrap_or(0);
        let _ = writer.kill();
        let _ = writer.wait();

        let rows = Command::new("/usr/bin/sqlite3")
            .arg(&source)
            .arg("SELECT count(*) FROM access;")
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(wal_bytes, 0, "checkpoint should leave an empty WAL sidecar");
        assert_eq!(String::from_utf8_lossy(&rows.stdout).trim(), "2");
    }

    #[test]
    fn tcc_backup_uses_online_snapshot_under_wal() {
        use std::io::Write;

        let root = std::env::temp_dir().join(format!(
            "ss2-tcc-backup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        let backups = root.join("backups");
        fs::create_dir_all(&backups).unwrap();
        let source = root.join("TCC.db");

        // Hold a connection open with WAL auto-checkpoint disabled so the
        // snapshot has to read through the live `-wal` sidecar.
        let mut writer = Command::new("/usr/bin/sqlite3")
            .arg(&source)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("sqlite3");
        {
            let stdin = writer.stdin.as_mut().expect("stdin");
            stdin
                .write_all(
                    b"PRAGMA journal_mode=WAL;\n\
                      PRAGMA wal_autocheckpoint=0;\n\
                      CREATE TABLE access (service TEXT, client TEXT, client_type INTEGER, auth_value INTEGER);\n\
                      INSERT INTO access VALUES ('kTCCServiceCamera','com.example.wal',0,2);\n",
                )
                .unwrap();
            stdin.flush().unwrap();
        }
        let wal = root.join("TCC.db-wal");
        for _ in 0..50 {
            if wal.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(wal.exists(), "WAL sidecar should exist while the writer is open");

        let backup = super::backup_db_to(&source, 0, &backups).expect("backup");
        let _ = writer.kill();
        let _ = writer.wait();

        let rows = Command::new("/usr/bin/sqlite3")
            .arg(&backup.path)
            .arg("SELECT client FROM access;")
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&rows.stdout).trim(),
            "com.example.wal"
        );
        assert_eq!(backup.journal_mode, "wal");

        let status = super::TccBackupStatus::read_from(&backups).expect("status");
        assert_eq!(status.integrity, "ok");
        assert_eq!(status.journal_mode, "wal");
        assert_eq!(status.schema_version, 0);
        assert!(status.bytes > 0);

        let _ = fs::remove_dir_all(&root);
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
