//! Lock Screen — screensaver idle, IOPM display-off, screen-lock delay.
//!
//! Live Tahoe 26.5.1 (25F80) pane: `LockScreen.appex`. Inject dump + AX
//! (`artifacts/view-dumps/lock-screen-1788572547-swiftui.txt`,
//! `popup-For_1_hour-1788572600-swiftui.txt`). Writes of require-password
//! go through `sysadminctl -screenLock` and need the login password —
//! we do not pass it.

use std::process::Command;

use crate::user_store::bool_key;
use crate::{wallpaper, Error, Result};

/// Settings English “Turn display off … when inactive” / “Start Screen Saver when inactive”.
pub const INACTIVITY_DELAYS: &[&str] = &[
    "1-minute",
    "2-minutes",
    "3-minutes",
    "5-minutes",
    "10-minutes",
    "20-minutes",
    "30-minutes",
    "1-hour",
    "1-hour-30-minutes",
    "2-hours",
    "2-hours-30-minutes",
    "3-hours",
    "never",
];

/// Minutes in `pmset` / PowerManagement `Display Sleep Timer`. Live menu
/// titles are `For {token}` (`Never` = 0).
const DISPLAY_OFF_MINUTES: &[(&str, u64)] = &[
    ("1-minute", 1),
    ("2-minutes", 2),
    ("3-minutes", 3),
    ("5-minutes", 5),
    ("10-minutes", 10),
    ("20-minutes", 20),
    ("30-minutes", 30),
    ("1-hour", 60),
    ("1-hour-30-minutes", 90),
    ("2-hours", 120),
    ("2-hours-30-minutes", 150),
    ("3-hours", 180),
    ("never", 0),
];

/// Seconds in ByHost `com.apple.screensaver` `idleTime`. Same duration
/// tokens as display-off (`After {token}` on the pane).
const SAVER_IDLE_SECONDS: &[(&str, i32)] = &[
    ("1-minute", 60),
    ("2-minutes", 120),
    ("3-minutes", 180),
    ("5-minutes", 300),
    ("10-minutes", 600),
    ("20-minutes", 1200),
    ("30-minutes", 1800),
    ("1-hour", 3600),
    ("1-hour-30-minutes", 5400),
    ("2-hours", 7200),
    ("2-hours-30-minutes", 9000),
    ("3-hours", 10800),
    ("never", 0),
];

/// `sysadminctl -screenLock` tokens. Write needs `-password` — apply is gated.
pub const PASSWORD_DELAYS: &[&str] = &[
    "off",
    "immediate",
    "5-seconds",
    "1-minute",
    "5-minutes",
    "15-minutes",
    "1-hour",
    "4-hours",
    "8-hours",
];

const PASSWORD_DELAY_STORE: &[(&str, &str)] = &[
    ("off", "off"),
    ("immediate", "immediate"),
    ("5-seconds", "5"),
    ("1-minute", "60"),
    ("5-minutes", "300"),
    ("15-minutes", "900"),
    ("1-hour", "3600"),
    ("4-hours", "14400"),
    ("8-hours", "28800"),
];

/// Login window user list vs name and password.
pub const LOGIN_WINDOW: &[(&str, i32)] = &[("list-of-users", 0), ("name-and-password", 1)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockScreenStatus {
    pub guest_enabled: bool,
    pub require_password: String,
    pub start_screen_saver: String,
    pub display_off_on_battery: String,
    pub display_off_on_power_adapter: String,
    pub password_hint: String,
    pub lock_message: String,
    pub login_window: String,
    pub show_sleep: bool,
    pub show_restart: bool,
    pub show_shut_down: bool,
}

fn token_from_store(table: &[(&str, u64)], value: u64, fallback: &str) -> String {
    table
        .iter()
        .find(|(_, stored)| *stored == value)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| fallback.to_string())
}

fn token_from_seconds(table: &[(&str, i32)], value: i32, fallback: &str) -> String {
    table
        .iter()
        .find(|(_, stored)| *stored == value)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| fallback.to_string())
}

fn minutes_from_token(token: &str) -> Result<u64> {
    DISPLAY_OFF_MINUTES
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, minutes)| *minutes)
        .ok_or(Error::Unsupported("lock-screen delay token"))
}

fn seconds_from_token(token: &str) -> Result<i32> {
    SAVER_IDLE_SECONDS
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, seconds)| *seconds)
        .ok_or(Error::Unsupported("lock-screen delay token"))
}

fn screen_lock_status() -> String {
    let output = Command::new("/usr/sbin/sysadminctl")
        .args(["-screenLock", "status"])
        .output()
        .ok();
    let text = output
        .map(|out| String::from_utf8_lossy(&out.stderr).into_owned())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if text.contains("off") {
        return "off".into();
    }
    if text.contains("immediate") {
        return "immediate".into();
    }
    let digits: String = text
        .split_whitespace()
        .rev()
        .find(|word| word.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or("")
        .to_string();
    PASSWORD_DELAY_STORE
        .iter()
        .find(|(_, stored)| *stored == digits)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| {
            if digits.is_empty() {
                "immediate".into()
            } else {
                format!("{digits}-seconds")
            }
        })
}

fn pmset_custom() -> String {
    Command::new("/usr/bin/pmset")
        .args(["-g", "custom"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

fn displaysleep_minutes(custom: &str, heading: &str) -> u64 {
    let mut in_section = false;
    for line in custom.lines() {
        let trimmed = line.trim();
        if trimmed.ends_with(':') {
            in_section = trimmed == heading;
            continue;
        }
        if in_section {
            if let Some(rest) = trimmed.strip_prefix("displaysleep") {
                return rest.trim().parse().unwrap_or(0);
            }
        }
    }
    0
}

fn privileged_pmset(args: &[&str]) -> Result<()> {
    crate::privileged::run("/usr/bin/pmset", args)
}

fn loginwindow_int(login: &plist::Dictionary, key: &str, default: i64) -> i64 {
    login
        .get(key)
        .and_then(plist::Value::as_signed_integer)
        .unwrap_or(default)
}

fn password_hint() -> String {
    let user = std::env::var("USER").unwrap_or_default();
    Command::new("/usr/bin/dscl")
        .args([".", "-read", &format!("/Users/{user}"), "hint"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
        .lines()
        .last()
        .map(|line| line.rsplit_once(':').map(|(_, rest)| rest.trim()).unwrap_or(line.trim()))
        .filter(|text| !text.is_empty() && *text != "hint")
        .unwrap_or("—")
        .to_string()
}

pub fn get() -> Result<LockScreenStatus> {
    let login = plist::Value::from_file("/Library/Preferences/com.apple.loginwindow.plist")
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    let custom = pmset_custom();
    let idle = wallpaper::screen_saver_idle_seconds().unwrap_or(0);
    let show_fullname = loginwindow_int(&login, "SHOWFULLNAME", 0);
    Ok(LockScreenStatus {
        guest_enabled: bool_key(&login, "GuestEnabled", false),
        require_password: screen_lock_status(),
        start_screen_saver: token_from_seconds(SAVER_IDLE_SECONDS, idle, "never"),
        display_off_on_battery: token_from_store(
            DISPLAY_OFF_MINUTES,
            displaysleep_minutes(&custom, "Battery Power:"),
            "never",
        ),
        display_off_on_power_adapter: token_from_store(
            DISPLAY_OFF_MINUTES,
            displaysleep_minutes(&custom, "AC Power:"),
            "never",
        ),
        password_hint: password_hint(),
        lock_message: login
            .get("LoginwindowText")
            .and_then(plist::Value::as_string)
            .filter(|text| !text.is_empty())
            .unwrap_or("—")
            .to_string(),
        login_window: if show_fullname == 0 {
            "list-of-users".into()
        } else {
            "name-and-password".into()
        },
        show_sleep: !bool_key(&login, "SleepDisabled", false),
        show_restart: !bool_key(&login, "RestartDisabledWhileLoggedIn", false)
            && !bool_key(&login, "RestartDisabled", false),
        show_shut_down: !bool_key(&login, "ShutDownDisabledWhileLoggedIn", false)
            && !bool_key(&login, "ShutDownDisabled", false)
            && !bool_key(&login, "PowerOffDisabledWhileLoggedIn", false),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "clock-font" | "clock-weight" | "clock-large" => wallpaper::apply_field(key, next),
        "start-screen-saver" => {
            wallpaper::set_screen_saver_idle_seconds(seconds_from_token(next)?)
        }
        "display-off-on-battery" => {
            privileged_pmset(&["-b", "displaysleep", &minutes_from_token(next)?.to_string()])
        }
        "display-off-on-power-adapter" => {
            privileged_pmset(&["-c", "displaysleep", &minutes_from_token(next)?.to_string()])
        }
        "require-password" => {
            if !PASSWORD_DELAYS.contains(&next) {
                return Err(Error::Unsupported("lock-screen require-password token"));
            }
            Err(Error::Unsupported(
                "require-password write needs sysadminctl -password (not stored)",
            ))
        }
        "password-hint" => Err(Error::Unsupported(
            "password-hint write needs the login password via dscl",
        )),
        "lock-message" => crate::privileged::run(
            "/usr/bin/defaults",
            &[
                "write",
                "/Library/Preferences/com.apple.loginwindow",
                "LoginwindowText",
                "-string",
                next,
            ],
        ),
        "login-window" => {
            let value = LOGIN_WINDOW
                .iter()
                .find(|(token, _)| *token == next)
                .map(|(_, value)| value.to_string())
                .ok_or(Error::Unsupported("login-window token"))?;
            crate::privileged::run(
                "/usr/bin/defaults",
                &[
                    "write",
                    "/Library/Preferences/com.apple.loginwindow",
                    "SHOWFULLNAME",
                    "-int",
                    &value,
                ],
            )
        }
        "show-sleep" => crate::privileged::run(
            "/usr/bin/defaults",
            &[
                "write",
                "/Library/Preferences/com.apple.loginwindow",
                "SleepDisabled",
                "-bool",
                if next == "on" { "false" } else { "true" },
            ],
        ),
        "show-restart" => crate::privileged::run(
            "/usr/bin/defaults",
            &[
                "write",
                "/Library/Preferences/com.apple.loginwindow",
                "RestartDisabledWhileLoggedIn",
                "-bool",
                if next == "on" { "false" } else { "true" },
            ],
        ),
        "show-shut-down" => crate::privileged::run(
            "/usr/bin/defaults",
            &[
                "write",
                "/Library/Preferences/com.apple.loginwindow",
                "PowerOffDisabledWhileLoggedIn",
                "-bool",
                if next == "on" { "false" } else { "true" },
            ],
        ),
        _ => Err(Error::Unsupported("lock-screen field")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_off_menu_maps_live_for_1_hour() {
        assert_eq!(minutes_from_token("1-hour").unwrap(), 60);
        assert_eq!(minutes_from_token("never").unwrap(), 0);
        assert_eq!(
            token_from_store(DISPLAY_OFF_MINUTES, 60, "never"),
            "1-hour"
        );
    }

    #[test]
    fn saver_idle_maps_host_20_minutes() {
        assert_eq!(seconds_from_token("20-minutes").unwrap(), 1200);
        assert_eq!(
            token_from_seconds(SAVER_IDLE_SECONDS, 1200, "never"),
            "20-minutes"
        );
    }
}
