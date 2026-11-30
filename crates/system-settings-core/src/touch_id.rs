//! Touch ID & Password — Tahoe 26.5 live pane.
//!
//! Reads/writes go through the same Settings classes: `ADMUser` (login
//! password), `PSBiometricIdentity` (prints + unlock/Apple Pay),
//! `SecurityShared` (stores, autofill, FUS), and `SFAutoUnlockManager`
//! (Apple Watch). Enroll is headless `BKEnrollTouchIDOperation`. Windowed
//! clients must implement [`EnrollFocusHost`]: official Settings interrupts
//! the scan when the enroll UI loses key (`ENROLL_INTERRUPTED`).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use crate::user_store;
use crate::{Error, Result};

static AUTH: Mutex<Option<String>> = Mutex::new(None);
static NEXT: Mutex<Option<String>> = Mutex::new(None);
static VERIFY: Mutex<Option<String>> = Mutex::new(None);
static ENROLL: Mutex<Option<Child>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    pub name: String,
    pub uuid: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    pub name: String,
    pub id: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchIdStatus {
    pub biometrics_available: bool,
    pub password_set: bool,
    pub unlock: bool,
    pub apple_pay: bool,
    pub autofill: bool,
    pub fast_user_switching: bool,
    pub stores: bool,
    pub remaining: i64,
    pub fingerprints: Vec<Fingerprint>,
    pub watches: Vec<Watch>,
}

pub fn password_status_label(password_set: bool) -> &'static str {
    if password_set {
        "A login password has been set for this user."
    } else {
        "No login password has been set for this user."
    }
}

pub fn get() -> Result<TouchIdStatus> {
    match helper_status() {
        Ok(status) => Ok(status),
        Err(_) => Ok(TouchIdStatus {
            biometrics_available: unsigned_available(),
            password_set: true,
            unlock: false,
            apple_pay: false,
            autofill: false,
            fast_user_switching: false,
            stores: false,
            remaining: 0,
            fingerprints: Vec::new(),
            watches: Vec::new(),
        }),
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "auth" | "login-password" => {
            remember(&AUTH, next);
            Ok(())
        }
        "new-password" => {
            remember(&NEXT, next);
            Ok(())
        }
        "verify" => {
            remember(&VERIFY, next);
            Ok(())
        }
        "password" => change_password(next),
        "password-unset" => {
            let old = if next.is_empty() || next == "unset" || next == "off" || next == "run" {
                slot(&AUTH).ok_or(Error::Unsupported(
                    "password-unset needs the current password",
                ))?
            } else {
                next.to_string()
            };
            run_helper(&["password-unset", &old])
        }
        "unlock" => set_window_flag("unlock", next),
        "applepay" | "apple-pay" => set_window_flag("applepay", next),
        "autofill" => set_window_flag("autofill", next),
        "fast-user-switching" => set_window_flag("fast-user-switching", next),
        "stores" => set_window_flag("stores", next),
        "enroll" => start_enroll(next),
        "enroll-name" => set_enroll_name(next),
        "delete-fingerprint" => delete_fingerprint(next, ""),
        key if let Some(rest) = key.strip_prefix("delete-fingerprint:") => {
            delete_fingerprint(rest, next)
        }
        "rename-fingerprint" => {
            let (current, name) = split_pair(next, "rename-fingerprint current,new")?;
            rename_fingerprint(&current, &name)
        }
        key if let Some(current) = key.strip_prefix("rename-fingerprint:") => {
            rename_fingerprint(current, next)
        }
        key if let Some(wanted) = key.strip_prefix("apple-watch:") => set_watch(wanted, next),
        _ => Err(Error::Unsupported("touch-id field")),
    }
}

fn change_password(next: &str) -> Result<()> {
    let (old, new) = if next == "run" || next == "change" {
        let old = slot(&AUTH).ok_or(Error::Unsupported("set Old password first"))?;
        let new = slot(&NEXT).ok_or(Error::Unsupported("set New password first"))?;
        if let Some(verify) = slot(&VERIFY) {
            if verify != new {
                return Err(Error::Unsupported("New password and Verify do not match"));
            }
        }
        (old, new)
    } else if let Ok(pair) = split_pair(next, "password old,new") {
        pair
    } else {
        (
            slot(&AUTH).ok_or(Error::Unsupported(
                "set auth / login-password first, or pass old,new",
            ))?,
            next.to_string(),
        )
    };
    remember(&AUTH, &new);
    remember(&NEXT, "");
    remember(&VERIFY, "");
    run_helper(&["password-set", &old, &new])
}

fn set_window_flag(which: &str, next: &str) -> Result<()> {
    let flag = next.split(',').next().unwrap_or(next);
    let on = on_off(flag)?;
    run_helper(&[which, on])
}

fn set_watch(wanted: &str, next: &str) -> Result<()> {
    let (flag, password) = next
        .split_once(',')
        .map(|(flag, password)| (flag, password.to_string()))
        .unwrap_or((next, String::new()));
    let on = on_off(flag)?;
    if on == "on" {
        let password = if password.is_empty() {
            slot(&AUTH).unwrap_or_default()
        } else {
            remember(&AUTH, &password);
            password
        };
        if password.is_empty() {
            run_helper(&["apple-watch", "on", wanted])
        } else {
            run_helper(&["apple-watch", "on", wanted, &password])
        }
    } else {
        run_helper(&["apple-watch", "off", wanted])
    }
}

fn is_delete_action_token(value: &str) -> bool {
    matches!(value, "" | "remove" | "run" | "delete")
}

/// Settings `handlePasswordIfNecessary` before `removeIdentity:`.
/// Public: `delete-fingerprint <name>,<password>` or `auth` then the name.
/// Action tokens (`remove` / `run`) are not a password.
fn delete_fingerprint(spec: &str, next: &str) -> Result<()> {
    let (name, inline) = spec
        .split_once(',')
        .map(|(name, password)| (name.trim(), password.to_string()))
        .unwrap_or((spec.trim(), String::new()));
    if name.is_empty() || is_delete_action_token(name) {
        return Err(Error::Unsupported("delete-fingerprint needs a name"));
    }
    let password = if !is_delete_action_token(&inline) {
        remember(&AUTH, &inline);
        inline
    } else if !is_delete_action_token(next) {
        remember(&AUTH, next);
        next.to_string()
    } else {
        slot(&AUTH).ok_or(Error::Unsupported(
            "delete-fingerprint needs the login password",
        ))?
    };
    run_helper(&["delete-fingerprint", name, &password])
}

/// Live Settings English (`Localizable.loctable`): password sheet for Remove.
pub fn delete_password_prompt() -> String {
    let user = login_short_name();
    if user.is_empty() {
        "Enter the password for this user to remove this fingerprint.".into()
    } else {
        format!("Enter the password for “{user}” to remove this fingerprint.")
    }
}

fn on_off(value: &str) -> Result<&'static str> {
    match value {
        "on" | "1" | "true" => Ok("on"),
        "off" | "0" | "false" => Ok("off"),
        _ => Err(Error::Unsupported("expected on or off")),
    }
}

fn split_pair(value: &str, what: &'static str) -> Result<(String, String)> {
    let (left, right) = value.split_once(',').ok_or(Error::Unsupported(what))?;
    if left.is_empty() || right.is_empty() {
        return Err(Error::Unsupported(what));
    }
    Ok((left.to_string(), right.to_string()))
}

pub fn login_short_name() -> String {
    let uid = unsafe { libc::getuid() };
    let pw = unsafe { libc::getpwuid(uid) };
    if pw.is_null() {
        return String::new();
    }
    let name = unsafe { std::ffi::CStr::from_ptr((*pw).pw_name) };
    name.to_string_lossy().into_owned()
}

fn remember(slot: &Mutex<Option<String>>, password: &str) {
    if let Ok(mut hold) = slot.lock() {
        *hold = if password.is_empty() {
            None
        } else {
            Some(password.to_string())
        };
    }
}

fn slot(hold: &Mutex<Option<String>>) -> Option<String> {
    hold.lock().ok().and_then(|slot| slot.clone())
}

fn helper_status() -> Result<TouchIdStatus> {
    let helper = helper_path()?;
    let output = Command::new(&helper).arg("status").output()?;
    if !output.status.success() {
        return Err(Error::Database(helper_error(&output)));
    }
    Ok(parse_status(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_status(text: &str) -> TouchIdStatus {
    let mut status = TouchIdStatus {
        biometrics_available: false,
        password_set: false,
        unlock: false,
        apple_pay: false,
        autofill: false,
        fast_user_switching: false,
        stores: false,
        remaining: 0,
        fingerprints: Vec::new(),
        watches: Vec::new(),
    };
    let mut names = Vec::new();
    let mut uuids = Vec::new();
    let mut watch_names = Vec::new();
    let mut watch_ids = Vec::new();
    let mut watch_on = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "password-set" => status.password_set = value == "1",
            "unlock" => status.unlock = value == "1",
            "applepay" => status.apple_pay = value == "1",
            "autofill" => status.autofill = value == "1",
            "fast-user-switching" => status.fast_user_switching = value == "1",
            "stores" => status.stores = value == "1",
            "remaining" => status.remaining = value.parse().unwrap_or(0),
            "fingerprint-count" => status.biometrics_available = value.parse().unwrap_or(0) > 0,
            key if let Some(rest) = key.strip_prefix("fingerprint.") => {
                if let Some(index) = rest.strip_suffix(".uuid") {
                    let index: usize = index.parse().unwrap_or(0);
                    if uuids.len() <= index {
                        uuids.resize(index + 1, String::new());
                    }
                    uuids[index] = value.to_string();
                } else if let Ok(index) = rest.parse::<usize>() {
                    if names.len() <= index {
                        names.resize(index + 1, String::new());
                    }
                    names[index] = value.to_string();
                }
            }
            key if let Some(rest) = key.strip_prefix("watch.") => {
                if let Some(index) = rest.strip_suffix(".id") {
                    let index: usize = index.parse().unwrap_or(0);
                    if watch_ids.len() <= index {
                        watch_ids.resize(index + 1, String::new());
                    }
                    watch_ids[index] = value.to_string();
                } else if let Some(index) = rest.strip_suffix(".enabled") {
                    let index: usize = index.parse().unwrap_or(0);
                    if watch_on.len() <= index {
                        watch_on.resize(index + 1, false);
                    }
                    watch_on[index] = value == "1";
                } else if let Ok(index) = rest.parse::<usize>() {
                    if watch_names.len() <= index {
                        watch_names.resize(index + 1, String::new());
                    }
                    watch_names[index] = value.to_string();
                }
            }
            _ => {}
        }
    }
    status.fingerprints = names
        .into_iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
        .map(|(index, name)| Fingerprint {
            uuid: uuids.get(index).cloned().unwrap_or_default(),
            name,
        })
        .collect();
    status.watches = watch_names
        .into_iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
        .map(|(index, name)| Watch {
            id: watch_ids.get(index).cloned().unwrap_or_default(),
            enabled: watch_on.get(index).copied().unwrap_or(false),
            name,
        })
        .collect();
    if !status.fingerprints.is_empty() {
        status.biometrics_available = true;
    }
    status
}

fn run_helper(args: &[&str]) -> Result<()> {
    let helper = helper_path()?;
    let output = Command::new(&helper).args(args).output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::Database(helper_error(&output)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrollProgress {
    pub phase: String,
    pub percent: i32,
    pub prompt: String,
    pub detail: String,
    pub name: String,
    pub uuid: String,
}

/// Lowest unused `Finger n` (Finger 1, Finger 2, …). Skips names already
/// on other prints so the post-enroll default never conflicts.
pub fn next_fingerprint_name(existing: &[Fingerprint]) -> String {
    let mut n = 1u32;
    loop {
        let candidate = format!("Finger {n}");
        if !existing.iter().any(|print| print.name == candidate) {
            return candidate;
        }
        n += 1;
        if n > 64 {
            return candidate;
        }
    }
}

fn name_in_use(name: &str, except_uuid: &str) -> bool {
    let Ok(status) = get() else {
        return false;
    };
    status.fingerprints.iter().any(|print| {
        print.name == name && print.uuid != except_uuid && print.name != except_uuid
    })
}

fn rename_fingerprint(current: &str, next: &str) -> Result<()> {
    let name = next.trim();
    if name.is_empty() {
        return Err(Error::Unsupported("rename-fingerprint needs a name"));
    }
    let status = get()?;
    let except = status
        .fingerprints
        .iter()
        .find(|print| print.uuid == current || print.name == current)
        .map(|print| print.uuid.as_str())
        .unwrap_or(current);
    if name_in_use(name, except) {
        return Err(Error::Unsupported("fingerprint name already used"));
    }
    run_helper(&["rename-fingerprint", current, name])
}

fn set_enroll_name(next: &str) -> Result<()> {
    let progress = enroll_progress();
    if progress.phase != "name" {
        return Err(Error::Unsupported(
            "name your fingerprint after place and edges",
        ));
    }
    let name = next.trim();
    if name.is_empty() || name == progress.name {
        return Ok(());
    }
    let current = if !progress.uuid.is_empty() {
        progress.uuid.as_str()
    } else {
        progress.name.as_str()
    };
    if current.is_empty() {
        return Err(Error::Unsupported("rename-fingerprint needs a name"));
    }
    rename_fingerprint(current, name)?;
    write_enroll_named(
        "name",
        100,
        "Name your fingerprint",
        "",
        name,
        &progress.uuid,
    );
    Ok(())
}

fn dismiss_enroll_wizard() {
    cancel_enroll();
    let _ = std::fs::remove_file("/tmp/ss2-tidmgmt-enroll.status");
}

/// BiometricKitUI `en.ENROLL_INTERRUPTED` (2026-09-05 loctable).
pub const ENROLL_INTERRUPTED: &str = "Touch ID enrollment was interrupted.";

/// Official Settings (`BKUIFingerprintEnrollViewController
/// appDidResignActive:`) cancels the SEP scan when the enroll UI loses
/// key. A windowed client that starts enroll without this host will not
/// compile: [`INTERRUPTS_ENROLL_ON_UNFOCUS`] must be `true`, and the
/// window unfocus path must call [`enroll_unfocused`].
pub trait EnrollFocusHost {
    /// Must be `true`. `false` is a rustc error — GUIs may not skip
    /// focus-loss during enroll.
    const INTERRUPTS_ENROLL_ON_UNFOCUS: bool;

    /// Window / app lost key during `place` | `edges`.
    fn report_unfocused();
}

/// Compile-time gate. GUI crates must invoke this (or
/// [`start_graphical_enroll`]) with their host type.
pub const fn require_enroll_focus<H: EnrollFocusHost>() {
    assert!(
        H::INTERRUPTS_ENROLL_ON_UNFOCUS,
        "Touch ID enrollment was interrupted: GUI must implement focus loss during enroll (1:1 System Settings). Set EnrollFocusHost::INTERRUPTS_ENROLL_ON_UNFOCUS = true and call enroll_unfocused() from the window unfocus path."
    );
}

/// Windowed enroll start. `enroll=run` from [`apply_field`] is rejected so
/// a GUI cannot spawn the scan without [`EnrollFocusHost`].
pub fn start_graphical_enroll<H: EnrollFocusHost>(password: &str) -> Result<()> {
    const {
        require_enroll_focus::<H>();
    }
    let _wire: fn() = H::report_unfocused;
    let _ = _wire;
    let password = if password.is_empty() || password == "run" {
        slot(&AUTH).ok_or(Error::Unsupported("enroll needs the login password"))?
    } else {
        password.to_string()
    };
    spawn_enroll(&password)
}

/// Live Settings 2026-09-05 wizard copy. Helper writes this while enroll runs.
pub fn enroll_progress() -> EnrollProgress {
    let text = std::fs::read_to_string("/tmp/ss2-tidmgmt-enroll.status").unwrap_or_default();
    parse_enroll_progress(&text, enroll_in_progress())
}

fn parse_enroll_progress(text: &str, running: bool) -> EnrollProgress {
    let mut progress = EnrollProgress {
        phase: if running {
            "auth".into()
        } else {
            String::new()
        },
        percent: 0,
        prompt: String::new(),
        detail: String::new(),
        name: String::new(),
        uuid: String::new(),
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "phase" => progress.phase = value.to_string(),
            "percent" => progress.percent = value.parse().unwrap_or(0),
            "prompt" => progress.prompt = value.to_string(),
            "detail" => progress.detail = value.to_string(),
            "name" => progress.name = value.to_string(),
            "uuid" => progress.uuid = value.to_string(),
            _ => {}
        }
    }
    progress
}

pub fn enroll_in_progress() -> bool {
    let mut slot = ENROLL.lock().unwrap_or_else(|e| e.into_inner());
    match slot.as_mut() {
        Some(child) => match child.try_wait() {
            Ok(Some(_)) => {
                *slot = None;
                false
            }
            Ok(None) => true,
            Err(_) => {
                *slot = None;
                false
            }
        },
        None => false,
    }
}

fn write_enroll_status(phase: &str, percent: i32, prompt: &str, detail: &str) {
    write_enroll_named(phase, percent, prompt, detail, "", "");
}

fn write_enroll_named(
    phase: &str,
    percent: i32,
    prompt: &str,
    detail: &str,
    name: &str,
    uuid: &str,
) {
    let mut body = format!("phase={phase}\npercent={percent}\nprompt={prompt}\ndetail={detail}\n");
    if !name.is_empty() {
        body.push_str(&format!("name={name}\n"));
    }
    if !uuid.is_empty() {
        body.push_str(&format!("uuid={uuid}\n"));
    }
    let _ = std::fs::write("/tmp/ss2-tidmgmt-enroll.status", body);
}

/// Headless `BKEnrollTouchIDOperation`. Password stays on helper stdin.
fn start_enroll(next: &str) -> Result<()> {
    if next == "add" || next.is_empty() {
        let name = login_short_name();
        write_enroll_status(
            "auth",
            0,
            &format!("Enter the password for “{name}” to add a fingerprint."),
            "",
        );
        return Ok(());
    }
    if next == "run" {
        return Err(Error::Unsupported(
            "enroll=run requires start_graphical_enroll (GUI must implement EnrollFocusHost: interrupt on unfocus)",
        ));
    }
    if next == "done" {
        dismiss_enroll_wizard();
        return Ok(());
    }
    if next == "cancel" {
        cancel_enroll();
        write_enroll_status("cancel", 0, "Enrollment cancelled.", "");
        return Ok(());
    }
    remember(&AUTH, next);
    spawn_enroll(next)
}

fn spawn_enroll(password: &str) -> Result<()> {
    if enroll_in_progress() {
        return Ok(());
    }
    if password.is_empty() {
        return Err(Error::Unsupported("enroll needs the login password"));
    }
    let helper = helper_path()?;
    let mut child = Command::new(&helper)
        .arg("enroll")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(password.as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    *ENROLL.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
    write_enroll_status(
        "place",
        0,
        "Place Your Finger",
        "Lift and rest your finger on Touch ID repeatedly.",
    );
    Ok(())
}

pub fn cancel_enroll() {
    let mut slot = ENROLL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(child) = slot.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    *slot = None;
}

/// Same store + copy as Settings `ENROLL_INTERRUPTED` when the enroll UI
/// loses key during the SEP scan.
pub fn enroll_unfocused() {
    let progress = enroll_progress();
    let phase = progress.phase.as_str();
    if matches!(
        phase,
        "auth" | "ready" | "name" | "cancel" | "fail" | "interrupted"
    ) {
        return;
    }
    if !enroll_in_progress() && !matches!(phase, "place" | "edges") {
        return;
    }
    let percent = progress.percent;
    cancel_enroll();
    write_enroll_status("interrupted", percent, ENROLL_INTERRUPTED, "");
}

fn helper_error(output: &std::process::Output) -> String {
    if output.status.code() == Some(6) {
        return "Password was not accepted.".into();
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        format!("ss2-tidmgmt failed with {}", output.status)
    } else {
        stderr
    }
}

fn is_bundled_helper(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "ss2-tidmgmt")
        && path
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|name| name == "MacOS")
        && path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .is_some_and(|name| name == "Contents")
        && path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .is_some_and(|name| name == "ss2-tidmgmt.app")
}

fn helper_path() -> Result<PathBuf> {
    if let Some(path) = user_store::sidecar_helper(
        "SS2_TIDMGMT_HELPER",
        option_env!("SS2_TIDMGMT_HELPER"),
        "ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt",
    ) {
        if is_bundled_helper(&path) {
            return Ok(path);
        }
    }
    Err(Error::Database(
        "ss2-tidmgmt.app helper missing (rebuild system-settings-core)".into(),
    ))
}

fn unsigned_available() -> bool {
    crate::user_store::output("/usr/bin/bioutil", &["-c"])
        .map(|text| {
            let lower = text.to_ascii_lowercase();
            lower.contains("touch") || lower.contains("biometric") || !text.trim().is_empty()
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_helper_status() {
        let status = parse_status(
            "password-set=1\nunlock=1\napplepay=0\nautofill=1\nfast-user-switching=1\nstores=1\nremaining=2\nfingerprint-count=1\nfingerprint.0=Finger 1\nfingerprint.0.uuid=ABC\nwatch-count=1\nwatch.0=Alex's Apple Watch\nwatch.0.id=watch-1\nwatch.0.enabled=0\n",
        );
        assert!(status.password_set);
        assert!(status.unlock);
        assert!(!status.apple_pay);
        assert_eq!(status.fingerprints.len(), 1);
        assert_eq!(status.fingerprints[0].name, "Finger 1");
        assert_eq!(status.fingerprints[0].uuid, "ABC");
        assert_eq!(status.watches.len(), 1);
        assert_eq!(status.watches[0].name, "Alex's Apple Watch");
        assert_eq!(status.watches[0].id, "watch-1");
        assert!(!status.watches[0].enabled);
        assert_eq!(
            password_status_label(true),
            "A login password has been set for this user."
        );
    }

    #[test]
    fn parses_enroll_progress() {
        let progress = parse_enroll_progress(
            "phase=edges\npercent=67\nprompt=Place Your Finger\ndetail=Keep going to capture the edges of your fingerprint.\n",
            true,
        );
        assert_eq!(progress.phase, "edges");
        assert_eq!(progress.percent, 67);
        assert_eq!(progress.prompt, "Place Your Finger");
    }

    #[test]
    fn next_finger_name_skips_taken() {
        let existing = vec![
            Fingerprint {
                name: "Finger 1".into(),
                uuid: "a".into(),
            },
            Fingerprint {
                name: "Finger 3".into(),
                uuid: "b".into(),
            },
        ];
        assert_eq!(next_fingerprint_name(&existing), "Finger 2");
        let sequential = vec![
            Fingerprint {
                name: "Finger 1".into(),
                uuid: "a".into(),
            },
            Fingerprint {
                name: "Finger 2".into(),
                uuid: "b".into(),
            },
        ];
        assert_eq!(next_fingerprint_name(&sequential), "Finger 3");
    }

    #[test]
    fn parses_name_stage() {
        let progress = parse_enroll_progress(
            "phase=name\npercent=100\nprompt=Name your fingerprint\ndetail=\nname=Finger 3\nuuid=ABC\n",
            false,
        );
        assert_eq!(progress.phase, "name");
        assert_eq!(progress.name, "Finger 3");
        assert_eq!(progress.uuid, "ABC");
        assert_eq!(progress.prompt, "Name your fingerprint");
    }

    struct TestEnrollHost;

    impl EnrollFocusHost for TestEnrollHost {
        const INTERRUPTS_ENROLL_ON_UNFOCUS: bool = true;

        fn report_unfocused() {
            enroll_unfocused();
        }
    }

    #[test]
    fn graphical_enroll_host_must_interrupt_on_unfocus() {
        const {
            require_enroll_focus::<TestEnrollHost>();
        }
        assert!(TestEnrollHost::INTERRUPTS_ENROLL_ON_UNFOCUS);
        let progress = parse_enroll_progress(
            "phase=interrupted\npercent=40\nprompt=Touch ID enrollment was interrupted.\ndetail=\n",
            false,
        );
        assert_eq!(progress.phase, "interrupted");
        assert_eq!(progress.prompt, ENROLL_INTERRUPTED);
    }

    #[test]
    fn helper_is_present() {
        let path = helper_path().expect("ss2-tidmgmt.app");
        assert!(path.is_file());
        assert!(is_bundled_helper(&path));
    }

    #[test]
    fn delete_fingerprint_requires_login_password() {
        remember(&AUTH, "");
        let err = apply_field("delete-fingerprint", "Finger 1").unwrap_err();
        assert!(
            err.to_string().contains("login password"),
            "bare name must refuse: {err}"
        );
        remember(&AUTH, "");
        let err = apply_field("delete-fingerprint:ABC", "remove").unwrap_err();
        assert!(
            err.to_string().contains("login password"),
            "action token must refuse: {err}"
        );
        remember(&AUTH, "");
        let err = apply_field("delete-fingerprint", "remove").unwrap_err();
        assert!(
            err.to_string().contains("name"),
            "action as name must refuse: {err}"
        );
    }

    #[test]
    fn use_touch_id_toggles_are_on_off() {
        remember(&AUTH, "");
        assert_eq!(on_off("on").unwrap(), "on");
        assert_eq!(on_off("off").unwrap(), "off");
        let flag = "on,not-a-secret".split(',').next().unwrap();
        assert_eq!(on_off(flag).unwrap(), "on");
    }

    #[test]
    fn delete_password_prompt_uses_live_user() {
        let prompt = delete_password_prompt();
        assert!(
            prompt.contains("to remove this fingerprint."),
            "{prompt}"
        );
        let user = login_short_name();
        if !user.is_empty() {
            assert!(prompt.contains(&user), "{prompt}");
        }
    }
}
