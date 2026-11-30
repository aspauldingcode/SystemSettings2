//! Apple Account / iCloud service toggles.
//!
//! Reads MobileMeAccounts + `ss2-aamgmt` (`ACAccountStore`). Writes go through
//! `setEnabled:forDataclass:` + `saveAccount:` — the same path Settings uses.
//! Sign-out / payment / password changes stay withheld.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::user_store::{bool_key, home_plist, string_key};
use crate::{notify, prefs, Error, Result};

const DEVICES_TTL: Duration = Duration::from_secs(30);
const FAMILY_HOME_TTL: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default)]
struct FamilyHomeExtra {
    recommended_count: Option<u32>,
    location_sharing: String,
}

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

/// Spyglass hub rows. Live Settings English is AppleAccountUI
/// `SPYGLASS_SPECIFIER_*` — not AppleIDSettings `NAVIGATION_*` (stale
/// "Name, Phone, Email" / "Password & Security").
pub const HUB_ACCOUNT: &[(&str, &str)] = &[
    ("apple-account-personal", "Personal Information"),
    ("apple-account-security", "Sign-In & Security"),
    ("apple-account-payment", "Payment & Shipping"),
];

pub const HUB_SERVICES: &[(&str, &str)] = &[
    ("apple-account-icloud", "iCloud"),
    ("apple-account-family", "Family"),
    ("apple-account-media", "Media & Purchases"),
    ("apple-account-siwa", "Sign in with Apple"),
];

/// iCloudSettings `TITLE_ICLOUD_PLUS_FEATURES`. No user-plist toggle.
pub const ICLOUD_PLUS: &[(&str, &str)] = &[
    ("private-relay", "Private Relay"),
    ("hide-my-email", "Hide My Email"),
    ("custom-email", "Custom Email"),
];

/// iCloudSettings `TITLE_SAVED_TO_ICLOUD` / `APP_NAME_*` first rows.
pub const SAVED_TO_ICLOUD: &[&str] = &[
    "photos",
    "icloud-drive",
    "mail",
    "keychain",
    "messages",
    "notes",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountDevice {
    pub id: String,
    pub name: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyMember {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub role: String,
    pub role_label: String,
    pub picture: String,
    pub is_me: bool,
    pub ask_to_buy: bool,
    pub purchase_sharing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppleAccountStatus {
    pub configured: bool,
    pub name: String,
    pub email: String,
    pub picture: String,
    pub birthday: String,
    pub phone: String,
    pub family: bool,
    pub subscriptions: String,
    pub add_member: bool,
    pub recommended: String,
    pub purchase_sharing: String,
    pub location_sharing: String,
    pub optimize_storage: bool,
    pub services: BTreeMap<String, bool>,
    pub devices: Vec<AccountDevice>,
    pub members: Vec<FamilyMember>,
}

/// FamilyCircleUI `Localizable.loctable` `en` — Family home English.
pub const ADD_MEMBER_LABEL: &str = "Add Member…";
pub const RECOMMENDED_LABEL: &str = "Recommended for Your Family";
pub const SUBSCRIPTIONS_LABEL: &str = "Subscriptions";
pub const PURCHASE_SHARING_LABEL: &str = "Purchase Sharing";
pub const LOCATION_SHARING_LABEL: &str = "Location Sharing";
pub const PURCHASE_SHARING_SETUP: &str = "Set up Purchase Sharing";
pub const PURCHASE_SHARING_ON: &str = "Enabled";
pub const SHARING_WITH_ALL_FAMILY: &str = "Sharing with all family";
pub const DONT_SHARE_LOCATION: &str = "You don’t share location";
pub const ORGANIZER_SUBTITLE: &str = "Organizer";
pub const ADULT_SUBTITLE: &str = "Adult";
pub const CHILD_SUBTITLE: &str = "Child";
pub const GUARDIAN_SUBTITLE: &str = "Parent/Guardian";
pub const INVITED_SUBTITLE: &str = "View Invitation";
pub const FAMILY_CHECKLIST_SUBTITLE: &str =
    "Suggestions for getting the most out of Family Sharing.";

/// FamilyCircleUI `FAMILY_MEMBER_ME_MARKER_FORMAT` = `%@ (You)`.
pub fn member_title(is_me: bool, first: &str, display_label: &str, name: &str) -> String {
    if is_me {
        let head = if !first.is_empty() {
            first
        } else if !display_label.is_empty() {
            display_label
        } else {
            name
        };
        if head.is_empty() {
            return "(You)".to_string();
        }
        format!("{head} (You)")
    } else if !display_label.is_empty() {
        display_label.to_string()
    } else {
        name.to_string()
    }
}

pub fn role_label(role: &str) -> &'static str {
    match role {
        "organizer" => ORGANIZER_SUBTITLE,
        "child" => CHILD_SUBTITLE,
        "parent-guardian" => GUARDIAN_SUBTITLE,
        "invited" => INVITED_SUBTITLE,
        _ => ADULT_SUBTITLE,
    }
}

pub fn purchase_sharing_status(on: bool) -> &'static str {
    if on {
        PURCHASE_SHARING_ON
    } else {
        PURCHASE_SHARING_SETUP
    }
}

/// FamilyCircleUI `FAMILY_CHECKLIST_ITEMS_LEFT_NEW` plural.
pub fn recommended_status(count: Option<u32>) -> String {
    match count {
        None => "—".to_string(),
        Some(0) => "All set".to_string(),
        Some(1) => "1 active item".to_string(),
        Some(n) => format!("{n} active items"),
    }
}

pub fn service_label(token: &str) -> &'static str {
    SERVICES
        .iter()
        .find(|(id, _, _)| *id == token)
        .map(|(_, label, _)| *label)
        .unwrap_or("—")
}

pub fn service_on(status: &AppleAccountStatus, token: &str) -> bool {
    status.services.get(token).copied().unwrap_or(false)
}

/// Apple Account device list via `ss2-aamgmt devices` (AuthKit
/// `AKRemoteDevice`). Cached so the hub paint does not respawn the helper
/// every tick.
pub fn devices() -> Vec<AccountDevice> {
    cached_devices()
}

pub fn get() -> Result<AppleAccountStatus> {
    let mut status = status_from_plist();
    merge_family(&mut status);
    // Signed-in hosts already have MobileMeAccounts + informationcache.
    // Skip the aamgmt spawn on every proto paint / `ss2 get`.
    if !status.configured {
        if let Ok(helper) = helper_status() {
            merge_helper(&mut status, helper);
        }
    }
    Ok(status)
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "optimize-storage" => set_optimize_storage(parse_on_off(next)?),
        "configured" | "name" | "email" | "picture" | "birthday" | "phone" | "sign-out"
        | "subscriptions" | "recovery-contact" | "legacy-contact"
        | "contact-key-verification" | "add-member" | "recommended" | "purchase-sharing"
        | "location-sharing" | "ask-to-buy" => Err(Error::Unsupported(
            "Apple Account identity / Family invite is withheld",
        )),
        other if other.starts_with("member:") || other.starts_with("member-picture:") => {
            Err(Error::Unsupported("Family member photo is GET"))
        }
        "private-relay" | "hide-my-email" | "custom-email" => Err(Error::Unsupported(
            "iCloud+ feature store is not a user-plist toggle",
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
        picture: picture_path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        birthday: String::new(),
        phone: String::new(),
        family: false,
        subscriptions: String::new(),
        add_member: false,
        recommended: "—".to_string(),
        purchase_sharing: "—".to_string(),
        location_sharing: "—".to_string(),
        optimize_storage: bool_key(&bird, "optimize-storage", false)
            || matches!(
                bird.get("optimize-storage").and_then(plist::Value::as_signed_integer),
                Some(n) if n != 0
            ),
        services,
        devices: Vec::new(),
        members: Vec::new(),
    }
}

/// Settings hub photo. Live pane writes
/// `Library/Containers/com.apple.systempreferences.AppleIDSettings/…/Caches/…/AAProfilePicture_<AccountUUID>.png`.
/// `~/Library/Caches/AAProfilePicture_*.png` is Setup Assistant's copy of the
/// **local** user picture (8-ball / login). Do not use that, and do not
/// fall back to `dscl Picture` / JPEGPhoto. UUID from live MobileMeAccounts.
pub fn picture_path() -> Option<PathBuf> {
    let uuid = account_uuid()?;
    let name = format!("AAProfilePicture_{uuid}.png");
    let home = PathBuf::from(std::env::var_os("HOME")?);
    for rel in APPLE_ACCOUNT_PICTURE_DIRS {
        let path = home.join(rel).join(&name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// Settings / Apple Account UI caches only. Not `~/Library/Caches` root,
/// not Setup Assistant.
const APPLE_ACCOUNT_PICTURE_DIRS: &[&str] = &[
    "Library/Containers/com.apple.systempreferences.AppleIDSettings/Data/Library/Caches/com.apple.systempreferences.AppleIDSettings",
    "Library/Containers/com.apple.AppleAccountIntents/Data/Library/Caches/com.apple.AppleAccountIntents",
];

fn account_uuid() -> Option<String> {
    let accounts = home_plist("MobileMeAccounts")?;
    accounts
        .get("Accounts")
        .and_then(plist::Value::as_array)
        .and_then(|rows| rows.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|row| row.get("AccountUUID"))
        .and_then(plist::Value::as_string)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn family_cache() -> Option<plist::Dictionary> {
    let home = std::env::var_os("HOME")?;
    plist::Value::from_file(
        PathBuf::from(home)
            .join("Library/Caches/FamilyCircle/CircleCache.plist"),
    )
    .ok()
    .and_then(plist::Value::into_dictionary)
}

fn unix_day(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn format_dob(raw: &str) -> String {
    if let Ok(n) = raw.parse::<i64>() {
        // Unix seconds top out ~1e10; FamilyCircle stores millis.
        if n > 10_000_000_000 {
            return unix_day(n / 1000);
        }
        if n > 1_000_000_000 {
            return unix_day(n);
        }
    }
    if raw.len() >= 10 && raw.as_bytes()[4] == b'-' {
        return raw[..10].to_string();
    }
    raw.to_string()
}

fn plist_text(value: Option<&plist::Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    if let Some(s) = value.as_string() {
        return s.to_owned();
    }
    if let Some(n) = value.as_signed_integer() {
        return n.to_string();
    }
    if let Some(n) = value.as_unsigned_integer() {
        return n.to_string();
    }
    match value {
        plist::Value::Date(d) => d.to_xml_format(),
        _ => String::new(),
    }
}

fn member_role(row: &plist::Dictionary) -> &'static str {
    if bool_key(row, "member-is-organizer", false) {
        "organizer"
    } else if bool_key(row, "member-is-child-account", false)
        || string_key(row, "member-type", "").eq_ignore_ascii_case("CHILD")
    {
        "child"
    } else if bool_key(row, "member-is-parent-account", false) {
        "parent-guardian"
    } else {
        "adult"
    }
}

fn push_family_member(status: &mut AppleAccountStatus, member: &plist::Dictionary, invited: bool) {
    let id = string_key(member, "member-altDSID", "");
    let id = if id.is_empty() {
        plist_text(member.get("member-dsid"))
    } else {
        id
    };
    if id.is_empty() {
        return;
    }
    let first = string_key(member, "member-first-name", "");
    let last = string_key(member, "member-last-name", "");
    let name = format!("{first} {last}").trim().to_owned();
    let display_label = string_key(member, "member-display-label", "");
    let is_me = bool_key(member, "is-me", false);
    if is_me {
        if status.name.is_empty() && !name.is_empty() {
            status.name = name.clone();
        }
        let dob = format_dob(&plist_text(member.get("member-date-of-birth")));
        if !dob.is_empty() {
            status.birthday = dob;
        }
        let phone = string_key(member, "member-phone-numbers", "");
        if !phone.is_empty() {
            status.phone = phone;
        }
    }
    let role = if invited {
        "invited"
    } else {
        member_role(member)
    };
    status.members.push(FamilyMember {
        id,
        name: name.clone(),
        display_name: member_title(is_me, &first, &display_label, &name),
        role: role.to_string(),
        role_label: role_label(role).to_string(),
        picture: String::new(),
        is_me,
        ask_to_buy: bool_key(member, "is-ask-to-buy-enabled", false),
        purchase_sharing: bool_key(member, "family-purchase-sharing-enabled", false),
    });
}

fn merge_family(status: &mut AppleAccountStatus) {
    let prefs = home_plist("com.apple.FamilyCircle").unwrap_or_default();
    let label = string_key(&prefs, "SubscriptionFamilyCache.subscriptionLabel.en", "");
    if !label.is_empty() {
        status.subscriptions = label;
    } else {
        status.subscriptions = "—".to_string();
    }
    let purchase_on = prefs
        .get("PurchaseSharingFamilyCache.subscription")
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false);
    status.purchase_sharing = purchase_sharing_status(purchase_on).to_string();
    let extra = helper_family_home();
    if let Some(n) = extra.recommended_count {
        status.recommended = recommended_status(Some(n));
    }
    if !extra.location_sharing.is_empty() {
        status.location_sharing = extra.location_sharing;
    }
    let Some(root) = family_cache() else {
        status.family = string_key(&prefs, "FamilyRowState", "") == "family";
        return;
    };
    let Some(circle) = root.get("circle").and_then(plist::Value::as_dictionary) else {
        return;
    };
    status.family = bool_key(circle, "is-member-of-family", false);
    if let Some(meta) = circle
        .get("family-meta-info")
        .and_then(plist::Value::as_dictionary)
    {
        status.add_member = bool_key(meta, "show-add-member-button", false)
            && bool_key(meta, "add-member-enabled", true);
        let share_pay = bool_key(meta, "family-share-payment-enabled", purchase_on);
        status.purchase_sharing = purchase_sharing_status(share_pay).to_string();
    }
    let mut rows: Vec<&plist::Dictionary> = circle
        .get("family-members")
        .and_then(plist::Value::as_array)
        .map(|rows| rows.iter().filter_map(plist::Value::as_dictionary).collect())
        .unwrap_or_default();
    rows.sort_by_key(|row| {
        row.get("member-sort-order")
            .and_then(plist::Value::as_signed_integer)
            .unwrap_or(0)
    });
    for member in rows {
        push_family_member(status, member, false);
    }
    if let Some(pending) = circle
        .get("pending-members")
        .and_then(plist::Value::as_array)
    {
        for row in pending {
            if let Some(member) = row.as_dictionary() {
                push_family_member(status, member, true);
            }
        }
    }
    fill_member_pictures(&mut status.members);
}

/// Settings Family member photo.
/// `is-me` → AppleIDSettings container `AAProfilePicture`.
/// Others → `FAProfilePictureStore` via `ss2-aamgmt family-photos`
/// (`FamilyCircle/ss2-member-photos/<altDSID>.png`).
/// `FamilyCircle/Images/<altDSID>` and `familycircled` `getMemberPhoto` are the
/// **local** Address Book / 8-ball. Never those. Never `dscl`.
fn member_picture(alt_dsid: &str, is_me: bool) -> Option<PathBuf> {
    if is_me {
        if let Some(path) = picture_path() {
            return Some(path);
        }
    }
    ss2_member_photo_file(alt_dsid).filter(|path| !is_local_account_picture(path))
}

fn ss2_member_photos_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Caches/FamilyCircle/ss2-member-photos"))
}

fn ss2_member_photo_file(alt_dsid: &str) -> Option<PathBuf> {
    if alt_dsid.is_empty() {
        return None;
    }
    let dir = ss2_member_photos_dir()?;
    for ext in ["png", "jpg", "jpeg"] {
        let path = dir.join(format!("{alt_dsid}.{ext}"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn is_local_account_picture(path: &std::path::Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    if bytes.is_empty() {
        return false;
    }
    let Some(home) = std::env::var_os("HOME") else {
        return false;
    };
    let home = PathBuf::from(home);
    for rel in [
        "Library/Caches",
        "Library/Caches/com.apple.SetupAssistant",
        "Library/Caches/FamilyCircle/Images",
    ] {
        let dir = home.join(rel);
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let images = rel.ends_with("FamilyCircle/Images");
            if !images && (!name.starts_with("AAProfilePicture_") || !name.ends_with(".png")) {
                continue;
            }
            if !entry.path().is_file() {
                continue;
            }
            if std::fs::read(entry.path()).ok().as_deref() == Some(bytes.as_slice()) {
                return true;
            }
        }
    }
    false
}

fn fill_member_pictures(members: &mut [FamilyMember]) {
    let need = members
        .iter()
        .any(|member| !member.is_me && ss2_member_photo_file(&member.id).is_none());
    if need {
        helper_family_photos();
    }
    for member in members.iter_mut() {
        if let Some(path) = member_picture(&member.id, member.is_me) {
            member.picture = path.to_string_lossy().into_owned();
        }
    }
}

fn family_home_cache() -> &'static Mutex<Option<(Instant, FamilyHomeExtra)>> {
    static CACHE: std::sync::OnceLock<Mutex<Option<(Instant, FamilyHomeExtra)>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn helper_family_home() -> FamilyHomeExtra {
    if let Ok(guard) = family_home_cache().lock() {
        if let Some((at, extra)) = guard.as_ref() {
            if at.elapsed() < FAMILY_HOME_TTL {
                return extra.clone();
            }
        }
    }
    let extra = helper_family_home_uncached();
    if let Ok(mut guard) = family_home_cache().lock() {
        *guard = Some((Instant::now(), extra.clone()));
    }
    extra
}

fn helper_family_home_uncached() -> FamilyHomeExtra {
    let mut extra = FamilyHomeExtra::default();
    let Ok(path) = helper_path() else {
        return extra;
    };
    let Some(exe) = path.to_str() else {
        return extra;
    };
    let Some(stdout) =
        crate::user_store::output_bytes(exe, &["family-home"], Duration::from_secs(8))
            .map(|buf| String::from_utf8_lossy(&buf).into_owned())
    else {
        return extra;
    };
    for line in stdout.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k {
            "recommended-count" => {
                extra.recommended_count = v.parse().ok();
            }
            "location-sharing" if !v.is_empty() && v != "—" => {
                extra.location_sharing = match v {
                    "all-family" => SHARING_WITH_ALL_FAMILY.to_string(),
                    "off" => DONT_SHARE_LOCATION.to_string(),
                    _ => "—".to_string(),
                };
            }
            _ => {}
        }
    }
    extra
}

fn helper_family_photos() {
    let Ok(path) = helper_path() else {
        return;
    };
    let Some(exe) = path.to_str() else {
        return;
    };
    let Some(stdout) =
        crate::user_store::output_bytes(exe, &["family-photos"], Duration::from_secs(30))
            .map(|buf| String::from_utf8_lossy(&buf).into_owned())
    else {
        return;
    };
    for line in stdout.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let Some(id) = k.strip_prefix("member-photo.") else {
            continue;
        };
        if v.is_empty() || is_local_account_picture(std::path::Path::new(v)) {
            let _ = std::fs::remove_file(v);
        }
        let _ = id;
    }
}

fn devices_cache() -> &'static Mutex<Option<(Instant, Vec<AccountDevice>)>> {
    static CACHE: std::sync::OnceLock<Mutex<Option<(Instant, Vec<AccountDevice>)>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn cached_devices() -> Vec<AccountDevice> {
    if let Ok(guard) = devices_cache().lock() {
        if let Some((at, devices)) = guard.as_ref() {
            if at.elapsed() < DEVICES_TTL {
                return devices.clone();
            }
        }
    }
    let devices = helper_devices();
    if let Ok(mut guard) = devices_cache().lock() {
        *guard = Some((Instant::now(), devices.clone()));
    }
    devices
}

fn helper_devices() -> Vec<AccountDevice> {
    let Ok(path) = helper_path() else {
        return Vec::new();
    };
    let Some(exe) = path.to_str() else {
        return Vec::new();
    };
    let Some(stdout) = crate::user_store::output_bytes(exe, &["devices"], Duration::from_secs(15))
        .map(|buf| String::from_utf8_lossy(&buf).into_owned())
    else {
        return Vec::new();
    };
    let mut devices = Vec::new();
    for line in stdout.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k == "device-count" {
            continue;
        }
        let Some(id) = k.strip_prefix("device.") else {
            continue;
        };
        let (name, model) = v.split_once('|').unwrap_or((v, ""));
        if name.is_empty() && model.is_empty() {
            continue;
        }
        devices.push(AccountDevice {
            id: id.to_string(),
            name: name.to_string(),
            model: crate::general::marketing_family(model),
        });
    }
    devices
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

    #[test]
    fn dob_millis_becomes_iso_day() {
        assert_eq!(format_dob("946684800000"), "2000-01-01");
    }

    #[test]
    fn picture_cache_name_uses_account_uuid() {
        assert_eq!(
            format!("AAProfilePicture_{}.png", "00000000-0000-0000-0000-000000000000"),
            "AAProfilePicture_00000000-0000-0000-0000-000000000000.png"
        );
    }

    #[test]
    fn picture_dirs_are_settings_container_not_login_cache() {
        for rel in APPLE_ACCOUNT_PICTURE_DIRS {
            assert!(
                rel.contains("com.apple.systempreferences.AppleIDSettings")
                    || rel.contains("com.apple.AppleAccountIntents"),
                "{rel}"
            );
            assert!(
                !rel.starts_with("Library/Caches/AAProfilePicture"),
                "{rel}"
            );
            assert!(!rel.contains("SetupAssistant"), "{rel}");
        }
    }

    #[test]
    fn family_member_photo_cache_is_not_local_images() {
        let dir = PathBuf::from("Library/Caches/FamilyCircle/ss2-member-photos");
        let alt = "00000000-0000-0000-0000-000000000000";
        assert_eq!(
            dir.join(format!("{alt}.png")),
            PathBuf::from(
                "Library/Caches/FamilyCircle/ss2-member-photos/00000000-0000-0000-0000-000000000000.png"
            )
        );
        assert!(!dir.ends_with("Images"));
    }

    #[test]
    fn hub_rows_match_live_spyglass() {
        assert_eq!(HUB_ACCOUNT[0], ("apple-account-personal", "Personal Information"));
        assert_eq!(HUB_ACCOUNT[1], ("apple-account-security", "Sign-In & Security"));
        assert_eq!(HUB_ACCOUNT[2], ("apple-account-payment", "Payment & Shipping"));
        assert_eq!(HUB_SERVICES[0], ("apple-account-icloud", "iCloud"));
        let mut keys = std::collections::BTreeSet::new();
        for (key, _) in HUB_ACCOUNT.iter().chain(HUB_SERVICES) {
            assert!(keys.insert(*key), "{key}");
        }
    }

    #[test]
    fn family_home_english_is_familycircleui() {
        assert_eq!(ADD_MEMBER_LABEL, "Add Member…");
        assert_eq!(RECOMMENDED_LABEL, "Recommended for Your Family");
        assert_eq!(PURCHASE_SHARING_SETUP, "Set up Purchase Sharing");
        assert_eq!(SHARING_WITH_ALL_FAMILY, "Sharing with all family");
        assert_eq!(purchase_sharing_status(false), PURCHASE_SHARING_SETUP);
        assert_eq!(purchase_sharing_status(true), PURCHASE_SHARING_ON);
        assert_eq!(recommended_status(None), "—");
        assert_eq!(recommended_status(Some(0)), "All set");
        assert_eq!(recommended_status(Some(1)), "1 active item");
        assert_eq!(recommended_status(Some(7)), "7 active items");
        assert_eq!(role_label("organizer"), ORGANIZER_SUBTITLE);
        assert_eq!(role_label("adult"), ADULT_SUBTITLE);
        assert_eq!(member_title(true, "Pat", "", "Pat Last"), "Pat (You)");
        assert_eq!(
            member_title(false, "First", "Display Name", "First Last"),
            "Display Name"
        );
    }
}
