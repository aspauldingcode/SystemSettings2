//! Users & Groups — ADMGuestUserConfig / ADMUser / ADMLoginPrefs.
//!
//! Writes go through `ss2-usermgmt` (same SystemAdministration types Settings
//! uses). Guest shared-folders is `sysadminctl -smbGuestAccess` /
//! `-afpGuestAccess`. Do not delete the logged-in user or the last admin.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::user_store::output;
use crate::{privileged, Error, Result};

mod picture;
pub use picture::{
    picture_gallery, picture_source, picture_suggestion_options, PictureTile, MEMOJI_CHARACTERS,
    PICTURE_SOURCES, PICTURE_STYLES,
};

static ADD_NAME: Mutex<Option<String>> = Mutex::new(None);
static ADD_FULL: Mutex<Option<String>> = Mutex::new(None);
static ADD_PASSWORD: Mutex<Option<String>> = Mutex::new(None);
static ADD_ADMIN: Mutex<bool> = Mutex::new(false);
static AUTO_TOKENS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
static AUTO_SLICE: Mutex<Option<&'static [&'static str]>> = Mutex::new(None);
static GET_CACHE: Mutex<Option<(Instant, UsersGroupsStatus)>> = Mutex::new(None);
const GET_TTL: Duration = Duration::from_millis(400);

fn invalidate_get() {
    *GET_CACHE.lock().unwrap_or_else(|err| err.into_inner()) = None;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalUser {
    pub name: String,
    pub full_name: String,
    pub unique_id: i64,
    pub admin: bool,
    pub current: bool,
    pub kind: String,
    pub picture: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalGroup {
    pub name: String,
    pub gid: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsersGroupsStatus {
    pub guest: bool,
    pub guest_shared_folders: bool,
    pub automatic_login: String,
    pub filevault: bool,
    pub users: Vec<LocalUser>,
    pub groups: Vec<LocalGroup>,
}

pub fn get() -> Result<UsersGroupsStatus> {
    if let Ok(guard) = GET_CACHE.lock() {
        if let Some((at, status)) = &*guard {
            if at.elapsed() < GET_TTL {
                return Ok(status.clone());
            }
        }
    }
    let status = get_uncached()?;
    *GET_CACHE.lock().unwrap_or_else(|err| err.into_inner()) =
        Some((Instant::now(), status.clone()));
    Ok(status)
}

fn get_uncached() -> Result<UsersGroupsStatus> {
    let mut status = parse_status(&helper_output(&["status"])?);
    status.guest_shared_folders = guest_sharing_on();
    if status.users.is_empty() {
        status.users = dscl_users();
    }
    Ok(status)
}

pub fn automatic_login_options(status: &UsersGroupsStatus) -> &'static [&'static str] {
    let mut tokens = AUTO_TOKENS.lock().unwrap_or_else(|err| err.into_inner());
    let mut grew = tokens.is_empty();
    if tokens.is_empty() {
        tokens.push("off");
    }
    for user in &status.users {
        if !tokens.iter().any(|token| *token == user.name) {
            tokens.push(Box::leak(user.name.clone().into_boxed_str()));
            grew = true;
        }
    }
    let mut slice = AUTO_SLICE.lock().unwrap_or_else(|err| err.into_inner());
    if grew || slice.is_none() {
        *slice = Some(Box::leak(tokens.clone().into_boxed_slice()));
    }
    slice.unwrap()
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    if !matches!(
        key,
        "add-name" | "add-full-name" | "add-password" | "add-admin"
    ) {
        invalidate_get();
    }
    match key {
        "guest" => set_guest(parse_on_off(next)?),
        "guest-shared-folders" => set_guest_shared_folders(parse_on_off(next)?),
        "automatic-login" => set_automatic_login(next),
        "add-name" => {
            remember(&ADD_NAME, next);
            Ok(())
        }
        "add-full-name" => {
            remember(&ADD_FULL, next);
            Ok(())
        }
        "add-password" => {
            remember(&ADD_PASSWORD, next);
            Ok(())
        }
        "add-admin" => {
            *ADD_ADMIN.lock().unwrap_or_else(|err| err.into_inner()) = parse_on_off(next)?;
            Ok(())
        }
        "add" => {
            if next.contains(',') {
                add_user(next)
            } else {
                let name = slot(&ADD_NAME).ok_or(Error::Unsupported("add-name first"))?;
                let full = slot(&ADD_FULL).unwrap_or_else(|| name.clone());
                let password =
                    slot(&ADD_PASSWORD).ok_or(Error::Unsupported("add-password first"))?;
                let admin = *ADD_ADMIN.lock().unwrap_or_else(|err| err.into_inner());
                add_user(&format!(
                    "{name},{full},{password},{}",
                    if admin { "admin" } else { "standard" }
                ))
            }
        }
        other if let Some(name) = other.strip_prefix("allow-admin:") => {
            set_admin(name, parse_on_off(next)?)
        }
        other if let Some(name) = other.strip_prefix("full-name:") => set_full_name(name, next),
        other if let Some(name) = other.strip_prefix("remove:") => {
            if next != "run" && next != "remove" && next != "on" {
                return Err(Error::Unsupported("remove:<user> run"));
            }
            remove_user(name)
        }
        "picture" | "picture-source" | "picture-suggestion" | "picture-emoji"
        | "picture-monogram" | "picture-memoji" | "picture-photos" | "picture-camera" => {
            let name = current_user_name().ok_or(Error::Unsupported("current user"))?;
            picture::apply_field(&name, key, next)
        }
        other if let Some((kind, name)) = picture_user_key(other) => {
            picture::apply_field(name, kind, next)
        }
        _ => Err(Error::Unsupported("users-groups field")),
    }
}

fn picture_user_key(key: &str) -> Option<(&str, &str)> {
    for prefix in [
        "picture-suggestion:",
        "picture-emoji:",
        "picture-monogram:",
        "picture-memoji:",
        "picture-photos:",
        "picture-camera:",
        "picture-source:",
        "picture:",
    ] {
        if let Some(name) = key.strip_prefix(prefix) {
            let kind = prefix.trim_end_matches(':');
            return Some((kind, name));
        }
    }
    None
}

fn current_user_name() -> Option<String> {
    users_from_helper()
        .into_iter()
        .find(|user| user.current)
        .map(|user| user.name)
}

fn remember(slot: &Mutex<Option<String>>, next: &str) {
    *slot.lock().unwrap_or_else(|err| err.into_inner()) = Some(next.to_string());
}

fn slot(slot: &Mutex<Option<String>>) -> Option<String> {
    slot.lock().unwrap_or_else(|err| err.into_inner()).clone()
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_guest(on: bool) -> Result<()> {
    let token = if on { "on" } else { "off" };
    if run_helper(&["guest", token]).is_ok() && get_uncached().is_ok_and(|s| s.guest == on) {
        return Ok(());
    }
    privileged::run("/usr/sbin/sysadminctl", &["-guestAccount", token])
}

fn set_guest_shared_folders(on: bool) -> Result<()> {
    let token = if on { "on" } else { "off" };
    privileged::run("/usr/sbin/sysadminctl", &["-smbGuestAccess", token])?;
    let _ = privileged::run("/usr/sbin/sysadminctl", &["-afpGuestAccess", token]);
    Ok(())
}

fn set_automatic_login(next: &str) -> Result<()> {
    let next = next.trim();
    if next.eq_ignore_ascii_case("off") || next.is_empty() {
        return run_helper(&["automatic-login", "off"]);
    }
    if let Some((user, password)) = next.split_once(',') {
        return run_helper(&["automatic-login", user.trim(), password]);
    }
    run_helper(&["automatic-login", next])
}

fn set_admin(name: &str, on: bool) -> Result<()> {
    run_helper(&["admin", name, if on { "on" } else { "off" }])
}

fn set_full_name(name: &str, full: &str) -> Result<()> {
    run_helper(&["full-name", name, full])
}

fn add_user(spec: &str) -> Result<()> {
    let parts: Vec<&str> = spec.splitn(4, ',').map(str::trim).collect();
    if parts.len() < 3 || parts[0].is_empty() || parts[2].is_empty() {
        return Err(Error::Unsupported(
            "add name,full-name,password[,admin|standard]",
        ));
    }
    let role = parts.get(3).copied().unwrap_or("standard");
    run_helper(&["add", parts[0], parts[1], parts[2], role])?;
    let name = parts[0];
    if get()?.users.iter().any(|user| user.name == name) {
        return Ok(());
    }
    privileged::run(
        "/usr/sbin/sysadminctl",
        &[
            "-addUser",
            name,
            "-fullName",
            parts[1],
            "-password",
            parts[2],
        ],
    )
}

fn remove_user(name: &str) -> Result<()> {
    let current = users_from_helper()
        .into_iter()
        .find(|user| user.current)
        .map(|user| user.name);
    if current.as_deref() == Some(name) {
        return Err(Error::Unsupported("cannot delete the logged-in user"));
    }
    run_helper(&["remove", name])
}

fn users_from_helper() -> Vec<LocalUser> {
    helper_output(&["status"])
        .map(|text| parse_status(&text).users)
        .unwrap_or_default()
}

fn guest_sharing_on() -> bool {
    let text = privileged::output("/usr/sbin/sysadminctl", &["-smbGuestAccess", "status"])
        .or_else(|_| {
            output("/usr/sbin/sysadminctl", &["-smbGuestAccess", "status"])
                .ok_or(Error::Unsupported("sysadminctl"))
        })
        .unwrap_or_default();
    text.to_ascii_lowercase().contains("enabled")
}

fn parse_status(text: &str) -> UsersGroupsStatus {
    let mut status = UsersGroupsStatus {
        guest: false,
        guest_shared_folders: false,
        automatic_login: "off".into(),
        filevault: false,
        users: Vec::new(),
        groups: Vec::new(),
    };
    let mut users: Vec<LocalUser> = Vec::new();
    let mut groups: Vec<LocalGroup> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "guest" => status.guest = value == "1",
            "automatic-login" => {
                status.automatic_login = if value.is_empty() || value == "-" {
                    "off".into()
                } else {
                    value.to_string()
                }
            }
            "filevault" => status.filevault = value == "1",
            other if let Some(rest) = other.strip_prefix("user.") => {
                if let Some((index, field)) = rest.split_once('.') {
                    let idx: usize = index.parse().unwrap_or(0);
                    while users.len() <= idx {
                        users.push(empty_user());
                    }
                    match field {
                        "full-name" => users[idx].full_name = value.to_string(),
                        "uid" => users[idx].unique_id = value.parse().unwrap_or(-1),
                        "admin" => {
                            users[idx].admin = value == "1";
                            users[idx].kind = if users[idx].admin {
                                "admin".into()
                            } else {
                                "standard".into()
                            };
                        }
                        "current" => users[idx].current = value == "1",
                        "kind" => users[idx].kind = value.to_string(),
                        "picture" => users[idx].picture = value.to_string(),
                        _ => {}
                    }
                } else if let Ok(idx) = rest.parse::<usize>() {
                    while users.len() <= idx {
                        users.push(empty_user());
                    }
                    users[idx].name = value.to_string();
                }
            }
            other if let Some(rest) = other.strip_prefix("group.") => {
                if let Some((index, field)) = rest.split_once('.') {
                    let idx: usize = index.parse().unwrap_or(0);
                    while groups.len() <= idx {
                        groups.push(LocalGroup {
                            name: String::new(),
                            gid: -1,
                        });
                    }
                    if field == "gid" {
                        groups[idx].gid = value.parse().unwrap_or(-1);
                    }
                } else if let Ok(idx) = rest.parse::<usize>() {
                    while groups.len() <= idx {
                        groups.push(LocalGroup {
                            name: String::new(),
                            gid: -1,
                        });
                    }
                    groups[idx].name = value.to_string();
                }
            }
            _ => {}
        }
    }
    users.retain(|user| !user.name.is_empty());
    users.sort_by(|a, b| a.name.cmp(&b.name));
    groups.retain(|group| !group.name.is_empty());
    status.users = users;
    status.groups = groups;
    status
}

fn dscl_users() -> Vec<LocalUser> {
    let names = output("/usr/bin/dscl", &[".", "-list", "/Users"]).unwrap_or_default();
    let mut users = Vec::new();
    for name in names.lines().map(str::trim).filter(|name| !name.is_empty()) {
        if name.starts_with('_') {
            continue;
        }
        let uid_text = output(
            "/usr/bin/dscl",
            &[".", "-read", &format!("/Users/{name}"), "UniqueID"],
        )
        .unwrap_or_default();
        let unique_id = uid_text
            .split_whitespace()
            .last()
            .and_then(|value| value.parse().ok())
            .unwrap_or(-1);
        if unique_id < 500 {
            continue;
        }
        let full = output(
            "/usr/bin/dscl",
            &[".", "-read", &format!("/Users/{name}"), "RealName"],
        )
        .unwrap_or_default();
        let full_name = full
            .strip_prefix("RealName:")
            .unwrap_or(&full)
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or(name)
            .to_string();
        let admin = output(
            "/usr/sbin/dseditgroup",
            &["-o", "checkmember", "-m", name, "admin"],
        )
        .unwrap_or_default()
        .contains("yes");
        users.push(LocalUser {
            name: name.to_owned(),
            full_name,
            unique_id,
            admin,
            current: false,
            kind: if admin {
                "admin".into()
            } else {
                "standard".into()
            },
            picture: String::new(),
        });
    }
    users.sort_by(|a, b| a.name.cmp(&b.name));
    users
}

fn empty_user() -> LocalUser {
    LocalUser {
        name: String::new(),
        full_name: String::new(),
        unique_id: -1,
        admin: false,
        current: false,
        kind: "standard".into(),
        picture: String::new(),
    }
}

fn helper_output(args: &[&str]) -> Result<String> {
    let helper = helper_path()?;
    let output = Command::new(&helper).args(args).output()?;
    if !output.status.success() {
        return Err(Error::Database(helper_error(&output)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(super) fn run_helper(args: &[&str]) -> Result<()> {
    let helper = helper_path()?;
    let path = helper
        .to_str()
        .ok_or(Error::Unsupported("ss2-usermgmt path"))?;
    // Mutating ADM* calls need writeconfig. sudo -n unlocks that path.
    if privileged::run(path, args).is_ok() {
        return Ok(());
    }
    let output = Command::new(&helper).args(args).output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::Database(helper_error(&output)))
}

fn helper_error(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        format!("ss2-usermgmt failed with {}", output.status)
    } else {
        stderr
    }
}

fn helper_path() -> Result<PathBuf> {
    crate::user_store::sidecar_helper(
        "SS2_USERMGMT_HELPER",
        option_env!("SS2_USERMGMT_HELPER"),
        "ss2-usermgmt",
    )
    .ok_or_else(|| {
        Error::Database("ss2-usermgmt helper missing (rebuild system-settings-core)".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_helper_status() {
        let status = parse_status(
            "guest=0\nautomatic-login=off\nfilevault=1\nuser.0=8amps\nuser.0.full-name=8amps\nuser.0.uid=503\nuser.0.admin=1\nuser.0.current=1\nuser.0.kind=admin\nuser-count=1\n",
        );
        assert!(!status.guest);
        assert_eq!(status.automatic_login, "off");
        assert!(status.filevault);
        assert_eq!(status.users.len(), 1);
        assert_eq!(status.users[0].name, "8amps");
        assert!(status.users[0].admin);
        assert!(status.users[0].current);
    }
}
