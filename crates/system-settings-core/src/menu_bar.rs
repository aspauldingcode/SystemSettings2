//! Menu Bar / Control Center — Tahoe 26.5.1 (25F80).
//!
//! Module visibility is `com.apple.controlcenter` `NSStatusItem VisibleCC *`
//! plus the integer module key Settings writes (`always` 18 / `when-active` 8
//! / `never` 0). Hide-menu-bar is `_HIHideMenuBar` +
//! `AppleMenuBarVisibleInFullscreen`. Clock options live in
//! `com.apple.menuextra.clock`.

use crate::prefs;
use crate::user_store::{home_plist, invalidate_home_plist};
use crate::{Error, Result};

const CC: &str = "com.apple.controlcenter";
const CLOCK: &str = "com.apple.menuextra.clock";

/// Control Center modules that also appear in the Menu Bar pane.
pub const MODULES: &[(&str, &str, &str)] = &[
    ("wifi-visible", "WiFi", "NSStatusItem VisibleCC WiFi"),
    ("bluetooth-visible", "Bluetooth", "NSStatusItem VisibleCC Bluetooth"),
    ("airdrop-visible", "AirDrop", "NSStatusItem VisibleCC AirDrop"),
    ("focus-visible", "FocusModes", "NSStatusItem VisibleCC FocusModes"),
    ("stage-manager-visible", "StageManager", "NSStatusItem VisibleCC StageManager"),
    ("screen-mirroring-visible", "ScreenMirroring", "NSStatusItem VisibleCC ScreenMirroring"),
    ("display-visible", "Display", "NSStatusItem VisibleCC Display"),
    ("sound-visible", "Sound", "NSStatusItem VisibleCC Sound"),
    ("now-playing-visible", "NowPlaying", "NSStatusItem VisibleCC NowPlaying"),
    ("battery-visible", "Battery", "NSStatusItem VisibleCC Battery"),
    ("clock-visible", "Clock", "NSStatusItem VisibleCC Clock"),
];

/// Show in Menu Bar.
pub const VISIBILITY: &[(&str, i32)] = &[("never", 0), ("when-active", 8), ("always", 18)];

/// Automatically hide and show the menu bar.
pub const HIDE_MENU_BAR: &[&str] = &["never", "desktop-only", "fullscreen-only", "always"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBarStatus {
    pub hide_menu_bar: String,
    pub clock_show_am_pm: bool,
    pub clock_show_date: bool,
    pub clock_show_day: bool,
    pub wifi_visible: String,
    pub bluetooth_visible: String,
    pub airdrop_visible: String,
    pub focus_visible: String,
    pub stage_manager_visible: String,
    pub screen_mirroring_visible: String,
    pub display_visible: String,
    pub sound_visible: String,
    pub now_playing_visible: String,
    pub battery_visible: String,
    pub clock_visible: String,
}

fn visibility_token(module: &str, visible_key: &str, cc: &plist::Dictionary) -> String {
    if let Some(raw) = prefs::get_i32_app(CC, module).ok().flatten() {
        return VISIBILITY
            .iter()
            .find(|(_, value)| *value == raw)
            .map(|(token, _)| (*token).to_string())
            .unwrap_or_else(|| if raw == 0 { "never".into() } else { "always".into() });
    }
    let shown = cc
        .get(visible_key)
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false);
    if shown { "always".into() } else { "never".into() }
}

fn hide_menu_bar_token() -> String {
    let hide = prefs::get_bool("_HIHideMenuBar").ok().flatten().unwrap_or(false);
    let fullscreen = prefs::get_bool("AppleMenuBarVisibleInFullscreen")
        .ok()
        .flatten()
        .unwrap_or(true);
    match (hide, fullscreen) {
        (false, true) => "never".into(),
        (true, true) => "desktop-only".into(),
        (false, false) => "fullscreen-only".into(),
        (true, false) => "always".into(),
    }
}

fn clock_flag(key: &str, default: bool) -> bool {
    prefs::get_bool_app(CLOCK, key)
        .ok()
        .flatten()
        .unwrap_or(default)
}

pub fn get() -> Result<MenuBarStatus> {
    let cc = home_plist(CC).unwrap_or_default();
    Ok(MenuBarStatus {
        hide_menu_bar: hide_menu_bar_token(),
        clock_show_am_pm: clock_flag("ShowAMPM", true),
        clock_show_date: clock_flag("ShowDate", false),
        clock_show_day: clock_flag("ShowDayOfWeek", true),
        wifi_visible: visibility_token("WiFi", "NSStatusItem VisibleCC WiFi", &cc),
        bluetooth_visible: visibility_token("Bluetooth", "NSStatusItem VisibleCC Bluetooth", &cc),
        airdrop_visible: visibility_token("AirDrop", "NSStatusItem VisibleCC AirDrop", &cc),
        focus_visible: visibility_token("FocusModes", "NSStatusItem VisibleCC FocusModes", &cc),
        stage_manager_visible: visibility_token(
            "StageManager",
            "NSStatusItem VisibleCC StageManager",
            &cc,
        ),
        screen_mirroring_visible: visibility_token(
            "ScreenMirroring",
            "NSStatusItem VisibleCC ScreenMirroring",
            &cc,
        ),
        display_visible: visibility_token("Display", "NSStatusItem VisibleCC Display", &cc),
        sound_visible: visibility_token("Sound", "NSStatusItem VisibleCC Sound", &cc),
        now_playing_visible: visibility_token("NowPlaying", "NSStatusItem VisibleCC NowPlaying", &cc),
        battery_visible: visibility_token("Battery", "NSStatusItem VisibleCC Battery", &cc),
        clock_visible: visibility_token("Clock", "NSStatusItem VisibleCC Clock", &cc),
    })
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_hide_menu_bar(next: &str) -> Result<()> {
    let (hide, fullscreen) = match next {
        "never" => (false, true),
        "desktop-only" => (true, true),
        "fullscreen-only" => (false, false),
        "always" => (true, false),
        _ => return Err(Error::Unsupported("hide-menu-bar token")),
    };
    prefs::set_bool("_HIHideMenuBar", hide)?;
    prefs::set_bool("AppleMenuBarVisibleInFullscreen", fullscreen)
}

fn set_module(key: &str, next: &str) -> Result<()> {
    let (module, visible_key) = MODULES
        .iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, module, visible)| (*module, *visible))
        .ok_or(Error::Unsupported("menu-bar field"))?;
    let level = if matches!(next, "on") {
        18
    } else if matches!(next, "off") {
        0
    } else {
        VISIBILITY
            .iter()
            .find(|(token, _)| *token == next)
            .map(|(_, value)| *value)
            .ok_or(Error::Unsupported("menu-bar visibility token"))?
    };
    prefs::set_i32_app(CC, module, level)?;
    prefs::set_bool_app(CC, visible_key, level != 0)?;
    invalidate_home_plist(CC);
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "hide-menu-bar" => set_hide_menu_bar(next),
        "clock-show-am-pm" => {
            prefs::set_bool_app(CLOCK, "ShowAMPM", parse_on_off(next)?)?;
            invalidate_home_plist(CLOCK);
            Ok(())
        }
        "clock-show-date" => {
            prefs::set_bool_app(CLOCK, "ShowDate", parse_on_off(next)?)?;
            invalidate_home_plist(CLOCK);
            Ok(())
        }
        "clock-show-day" => {
            prefs::set_bool_app(CLOCK, "ShowDayOfWeek", parse_on_off(next)?)?;
            invalidate_home_plist(CLOCK);
            Ok(())
        }
        key if MODULES.iter().any(|(name, _, _)| *name == key) => set_module(key, next),
        _ => Err(Error::Unsupported("menu-bar field")),
    }
}
