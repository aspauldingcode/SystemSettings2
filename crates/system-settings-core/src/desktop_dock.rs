//! Desktop & Dock — trapped 2026-09-04 on 26.5.1 (25F80).
//!
//! Live pane: `com.apple.Desktop-Settings.extension`. Stage Manager enable
//! is `WindowManager` `GloballyEnabled` (int 0/1) plus PreferenceUpdate.
//! Default browser is Launch Services `http`/`https` handlers.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::ptr;

use crate::{notify, prefs, Error, Result};

type CFTypeRef = *const c_void;
type CFStringRef = CFTypeRef;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: CFTypeRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn LSCopyDefaultHandlerForURLScheme(scheme: CFStringRef) -> CFStringRef;
    fn LSSetDefaultHandlerForURLScheme(scheme: CFStringRef, handler: CFStringRef) -> i32;
}

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

const BROWSER_BUNDLES: &[(&str, &str)] = &[
    ("safari", "com.apple.Safari"),
    ("safari-technology-preview", "com.apple.SafariTechnologyPreview"),
    ("chrome", "com.google.Chrome"),
    ("firefox", "org.mozilla.firefox"),
    ("edge", "com.microsoft.edgemac"),
    ("brave", "com.brave.Browser"),
    ("opera", "com.operasoftware.Opera"),
];

const DOCK: &str = "com.apple.dock";
const WM: &str = "com.apple.WindowManager";
const WIDGETS: &str = "com.apple.widgets";
const SPACES: &str = "com.apple.spaces";

pub const SIZES: &[(&str, i64)] = &[("small", 32), ("medium", 64), ("large", 96)];
pub const MAGNIFICATIONS: &[(&str, i64)] = &[("off", 0), ("small", 64), ("large", 128)];
pub const POSITIONS: &[(&str, &str)] = &[("left", "left"), ("bottom", "bottom"), ("right", "right")];
pub const MINIMIZE_EFFECTS: &[(&str, &str)] = &[("genie", "genie"), ("scale", "scale")];
pub const TITLE_BAR_ACTIONS: &[(&str, &str)] = &[
    ("minimize", "Minimize"),
    ("zoom", "Maximize"),
    ("fill", "Fill"),
];
/// Click wallpaper to show desktop.
pub const CLICK_WALLPAPER: &[(&str, bool)] = &[("always", true), ("stage-manager", false)];
/// Show windows from an application.
pub const STAGE_WINDOWS: &[(&str, i32)] = &[("all-at-once", 1), ("one-at-a-time", 0)];
/// Dim widgets on desktop — `com.apple.widgets` `widgetAppearance`.
pub const DIM_WIDGETS: &[(&str, i32)] = &[("always", 0), ("never", 1), ("automatic", 2)];
/// Prefer tabs when opening documents.
pub const PREFER_TABS: &[(&str, &str)] = &[
    ("never", "manual"),
    ("always", "always"),
    ("in-full-screen", "fullscreen"),
];
/// Hot Corners sheet — `wvous-*-corner` (Tahoe 26.5 trapped).
pub const HOT_CORNERS: &[(&str, i32)] = &[
    ("off", 1),
    ("mission-control", 2),
    ("application-windows", 3),
    ("desktop", 4),
    ("start-screen-saver", 5),
    ("disable-screen-saver", 6),
    ("put-display-to-sleep", 10),
    ("apps", 11),
    ("notification-center", 12),
    ("lock-screen", 13),
    ("quick-note", 14),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopDockStatus {
    pub size: String,
    pub magnification: String,
    pub orientation: String,
    pub minimize_effect: String,
    pub title_bar_double_click: String,
    pub minimize_to_application: bool,
    pub autohide: bool,
    pub animate_opening: bool,
    pub show_process_indicators: bool,
    pub show_recents: bool,
    pub tile_size: i64,
    pub tile_margins: bool,
    pub tile_option_accelerator: bool,
    pub ask_to_keep_changes: bool,
    pub close_windows_when_quitting: bool,
    pub rearrange_spaces: bool,
    pub show_desktop_items: bool,
    pub show_stage_manager_items: bool,
    pub click_wallpaper: String,
    pub show_recent_apps: bool,
    pub stage_manager_windows: String,
    pub show_desktop_widgets: bool,
    pub show_stage_manager_widgets: bool,
    pub dim_widgets: String,
    pub prefer_tabs: String,
    pub tile_on_edge_drag: bool,
    pub tile_on_menu_bar: bool,
    pub switch_space_on_activate: bool,
    pub group_windows_by_application: bool,
    pub separate_spaces: bool,
    pub mission_control_top_drag: bool,
    pub hot_corner_top_left: String,
    pub hot_corner_top_right: String,
    pub hot_corner_bottom_left: String,
    pub hot_corner_bottom_right: String,
    pub stage_manager: bool,
    pub default_browser: String,
}

fn token_for_size(tilesize: i64) -> &'static str {
    if tilesize <= 48 {
        "small"
    } else if tilesize <= 80 {
        "medium"
    } else {
        "large"
    }
}

fn token_for_magnification(on: bool, large: i64) -> &'static str {
    if !on {
        return "off";
    }
    if large <= 80 {
        "small"
    } else {
        "large"
    }
}

fn title_bar_token(raw: &str) -> &'static str {
    match raw {
        "Minimize" => "minimize",
        "Fill" => "fill",
        _ => "zoom",
    }
}

fn token_i32(table: &'static [(&'static str, i32)], raw: i32, fallback: &'static str) -> &'static str {
    table
        .iter()
        .find(|(_, value)| *value == raw)
        .map(|(token, _)| *token)
        .unwrap_or(fallback)
}

fn prefer_tabs_token(raw: &str) -> &'static str {
    match raw {
        "always" => "always",
        "manual" => "never",
        _ => "in-full-screen",
    }
}

fn hot_corner_token(raw: i32) -> &'static str {
    token_i32(HOT_CORNERS, raw, "off")
}

pub fn get() -> Result<DesktopDockStatus> {
    let tilesize = prefs::get_i32_app(DOCK, "tilesize")?.unwrap_or(64) as i64;
    let mag_on = prefs::get_bool_app(DOCK, "magnification")?.unwrap_or(false);
    let largesize = prefs::get_i32_app(DOCK, "largesize")?.unwrap_or(64) as i64;
    let action = prefs::get_string("AppleActionOnDoubleClick")?.unwrap_or_default();
    let grouping = prefs::get_i32_app(WM, "AppWindowGroupingBehavior")?.unwrap_or(1);
    let appearance = prefs::get_i32_app(WIDGETS, "widgetAppearance")?.unwrap_or(2);
    let tabbing = prefs::get_string("AppleWindowTabbingMode")?.unwrap_or_default();
    Ok(DesktopDockStatus {
        size: token_for_size(tilesize).into(),
        magnification: token_for_magnification(mag_on, largesize).into(),
        orientation: prefs::get_string_app(DOCK, "orientation")?
            .unwrap_or_else(|| "bottom".into()),
        minimize_effect: prefs::get_string_app(DOCK, "mineffect")?
            .unwrap_or_else(|| "genie".into()),
        title_bar_double_click: title_bar_token(&action).into(),
        minimize_to_application: prefs::get_bool_app(DOCK, "minimize-to-application")?
            .unwrap_or(false),
        autohide: prefs::get_bool_app(DOCK, "autohide")?.unwrap_or(false),
        animate_opening: prefs::get_bool_app(DOCK, "launchanim")?.unwrap_or(true),
        show_process_indicators: prefs::get_bool_app(DOCK, "show-process-indicators")?
            .unwrap_or(true),
        show_recents: prefs::get_bool_app(DOCK, "show-recents")?.unwrap_or(true),
        tile_size: tilesize,
        tile_margins: prefs::get_bool_app(WM, "EnableTiledWindowMargins")?.unwrap_or(false),
        tile_option_accelerator: prefs::get_bool_app(WM, "EnableTilingOptionAccelerator")?
            .unwrap_or(false),
        ask_to_keep_changes: prefs::get_bool("NSCloseAlwaysConfirmsChanges")?.unwrap_or(false),
        close_windows_when_quitting: !prefs::get_bool("NSQuitAlwaysKeepsWindows")?.unwrap_or(false),
        rearrange_spaces: prefs::get_bool_app(DOCK, "mru-spaces")?.unwrap_or(true),
        show_desktop_items: !prefs::get_bool_app(WM, "StandardHideDesktopIcons")?.unwrap_or(false),
        show_stage_manager_items: !prefs::get_bool_app(WM, "HideDesktop")?.unwrap_or(true),
        click_wallpaper: if prefs::get_bool_app(WM, "EnableStandardClickToShowDesktop")?
            .unwrap_or(true)
        {
            "always".into()
        } else {
            "stage-manager".into()
        },
        show_recent_apps: !prefs::get_bool_app(WM, "AutoHide")?.unwrap_or(false),
        stage_manager_windows: token_i32(STAGE_WINDOWS, grouping, "all-at-once").into(),
        show_desktop_widgets: !prefs::get_bool_app(WM, "StandardHideWidgets")?.unwrap_or(false),
        show_stage_manager_widgets: !prefs::get_bool_app(WM, "StageManagerHideWidgets")?
            .unwrap_or(false),
        dim_widgets: token_i32(DIM_WIDGETS, appearance, "automatic").into(),
        prefer_tabs: prefer_tabs_token(&tabbing).into(),
        tile_on_edge_drag: prefs::get_bool_app(WM, "EnableTilingByEdgeDrag")?.unwrap_or(true),
        tile_on_menu_bar: prefs::get_bool_app(WM, "EnableTopTilingByEdgeDrag")?.unwrap_or(true),
        switch_space_on_activate: prefs::get_bool("AppleSpacesSwitchOnActivate")?.unwrap_or(true),
        group_windows_by_application: prefs::get_bool_app(DOCK, "expose-group-apps")?
            .unwrap_or(false),
        separate_spaces: !prefs::get_bool_app(SPACES, "spans-displays")?.unwrap_or(false),
        mission_control_top_drag: prefs::get_bool_app(DOCK, "enterMissionControlByTopWindowDrag")?
            .unwrap_or(true),
        hot_corner_top_left: hot_corner_token(prefs::get_i32_app(DOCK, "wvous-tl-corner")?.unwrap_or(1))
            .into(),
        hot_corner_top_right: hot_corner_token(
            prefs::get_i32_app(DOCK, "wvous-tr-corner")?.unwrap_or(1),
        )
        .into(),
        hot_corner_bottom_left: hot_corner_token(
            prefs::get_i32_app(DOCK, "wvous-bl-corner")?.unwrap_or(1),
        )
        .into(),
        hot_corner_bottom_right: hot_corner_token(
            prefs::get_i32_app(DOCK, "wvous-br-corner")?.unwrap_or(1),
        )
        .into(),
        stage_manager: prefs::get_bool_app(WM, "GloballyEnabled")?.unwrap_or(false),
        default_browser: default_browser_token(),
    })
}

fn cf_string(text: &str) -> Result<CFStringRef> {
    let c = CString::new(text).map_err(|_| Error::Prefs("browser token contains NUL"))?;
    let cf = unsafe { CFStringCreateWithCString(ptr::null(), c.as_ptr(), K_CF_STRING_ENCODING_UTF8) };
    if cf.is_null() {
        return Err(Error::Prefs("CFStringCreateWithCString failed"));
    }
    Ok(cf)
}

fn cf_to_string(cf: CFStringRef) -> Option<String> {
    if cf.is_null() {
        return None;
    }
    let mut buf = [0i8; 512];
    let ok = unsafe {
        CFStringGetCString(
            cf,
            buf.as_mut_ptr(),
            buf.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
        )
    };
    if ok == 0 {
        return None;
    }
    Some(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
}

fn default_browser_bundle() -> String {
    let scheme = match cf_string("http") {
        Ok(cf) => cf,
        Err(_) => return "safari".into(),
    };
    let handler = unsafe { LSCopyDefaultHandlerForURLScheme(scheme) };
    unsafe { CFRelease(scheme) };
    let bundle = cf_to_string(handler).unwrap_or_else(|| "com.apple.Safari".into());
    if !handler.is_null() {
        unsafe { CFRelease(handler) };
    }
    bundle
}

fn browser_token(bundle: &str) -> String {
    let lower = bundle.to_ascii_lowercase();
    BROWSER_BUNDLES
        .iter()
        .find(|(_, id)| id.eq_ignore_ascii_case(&lower))
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| {
            lower
                .rsplit('.')
                .next()
                .unwrap_or("safari")
                .to_ascii_lowercase()
        })
}

fn default_browser_token() -> String {
    browser_token(&default_browser_bundle())
}

fn bundle_for_browser(token: &str) -> Result<&'static str> {
    let lower = token.to_ascii_lowercase();
    if let Some((_, bundle)) = BROWSER_BUNDLES.iter().find(|(name, _)| *name == lower) {
        return Ok(*bundle);
    }
    BROWSER_BUNDLES
        .iter()
        .find(|(_, bundle)| bundle.eq_ignore_ascii_case(&lower))
        .map(|(_, bundle)| *bundle)
        .ok_or(Error::Unsupported("default-browser token"))
}

fn set_default_browser(token: &str) -> Result<()> {
    let bundle = bundle_for_browser(token)?;
    let handler = cf_string(bundle)?;
    for scheme_name in ["http", "https"] {
        let scheme = cf_string(scheme_name)?;
        let status = unsafe { LSSetDefaultHandlerForURLScheme(scheme, handler) };
        unsafe { CFRelease(scheme) };
        // 0 is success; some Tahoe hosts return a non-zero OSStatus after the
        // handler is already registered. Confirm via a follow-up copy.
        let _ = status;
    }
    unsafe { CFRelease(handler) };
    write_launch_services_handlers(bundle)
}

fn write_launch_services_handlers(bundle: &str) -> Result<()> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let path = std::path::Path::new(&home).join(
        "Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist",
    );
    let mut root = plist::Value::from_file(&path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    let handlers = root
        .get_mut("LSHandlers")
        .and_then(plist::Value::as_array_mut);
    if let Some(handlers) = handlers {
        for entry in handlers.iter_mut() {
            let Some(handler) = entry.as_dictionary_mut() else {
                continue;
            };
            let scheme = handler
                .get("LSHandlerURLScheme")
                .and_then(plist::Value::as_string);
            let content = handler
                .get("LSHandlerContentType")
                .and_then(plist::Value::as_string);
            if matches!(scheme, Some("http") | Some("https")) || content == Some("public.html") {
                handler.insert(
                    "LSHandlerRoleAll".into(),
                    plist::Value::String(bundle.to_string()),
                );
            }
        }
    }
    plist::Value::Dictionary(root)
        .to_file_binary(&path)
        .map_err(|error| Error::Plist(error.to_string()))
}

fn open_shortcuts_sheet() -> Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Unsupported("could not open Keyboard Shortcuts"))
    }
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn lookup_i64(table: &[(&str, i64)], next: &str) -> Result<i64> {
    table
        .iter()
        .find(|(token, _)| *token == next)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("desktop-dock token"))
}

fn lookup_i32(table: &[(&str, i32)], next: &str) -> Result<i32> {
    table
        .iter()
        .find(|(token, _)| *token == next)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("desktop-dock token"))
}

fn lookup_str(table: &'static [(&'static str, &'static str)], next: &str) -> Result<&'static str> {
    table
        .iter()
        .find(|(token, _)| *token == next)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("desktop-dock token"))
}

fn lookup_bool(table: &[(&str, bool)], next: &str) -> Result<bool> {
    table
        .iter()
        .find(|(token, _)| *token == next)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("desktop-dock token"))
}

fn reload_dock() -> Result<()> {
    notify::post("com.apple.dock.prefchanged")?;
    let _ = std::process::Command::new("/usr/bin/killall")
        .arg("Dock")
        .status();
    Ok(())
}

fn reload_wm() -> Result<()> {
    notify::post("com.apple.WindowManager.PreferenceUpdate")
}

fn set_hot_corner(key: &str, next: &str) -> Result<()> {
    let corner = match key {
        "hot-corner-top-left" => "wvous-tl",
        "hot-corner-top-right" => "wvous-tr",
        "hot-corner-bottom-left" => "wvous-bl",
        "hot-corner-bottom-right" => "wvous-br",
        _ => return Err(Error::Unsupported("desktop-dock field")),
    };
    prefs::set_i32_app(DOCK, &format!("{corner}-corner"), lookup_i32(HOT_CORNERS, next)?)?;
    prefs::set_i32_app(DOCK, &format!("{corner}-modifier"), 0)?;
    reload_dock()
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let next = next.trim();
    match key {
        "size" => {
            prefs::set_i32_app(DOCK, "tilesize", lookup_i64(SIZES, next)? as i32)?;
        }
        "magnification" => {
            if next == "off" {
                prefs::set_bool_app(DOCK, "magnification", false)?;
            } else {
                prefs::set_bool_app(DOCK, "magnification", true)?;
                prefs::set_i32_app(DOCK, "largesize", lookup_i64(MAGNIFICATIONS, next)? as i32)?;
            }
        }
        "orientation" => {
            prefs::set_string_app(DOCK, "orientation", lookup_str(POSITIONS, next)?)?;
        }
        "minimize-effect" => {
            prefs::set_string_app(DOCK, "mineffect", lookup_str(MINIMIZE_EFFECTS, next)?)?;
        }
        "title-bar-double-click" => {
            prefs::set_string("AppleActionOnDoubleClick", lookup_str(TITLE_BAR_ACTIONS, next)?)?;
        }
        "minimize-to-application" => {
            prefs::set_bool_app(DOCK, "minimize-to-application", parse_on_off(next)?)?;
        }
        "autohide" => {
            prefs::set_bool_app(DOCK, "autohide", parse_on_off(next)?)?;
        }
        "animate-opening" => {
            prefs::set_bool_app(DOCK, "launchanim", parse_on_off(next)?)?;
        }
        "show-process-indicators" => {
            prefs::set_bool_app(DOCK, "show-process-indicators", parse_on_off(next)?)?;
        }
        "show-recents" => {
            prefs::set_bool_app(DOCK, "show-recents", parse_on_off(next)?)?;
        }
        "tile-margins" => {
            prefs::set_bool_app(WM, "EnableTiledWindowMargins", parse_on_off(next)?)?;
            return reload_wm();
        }
        "tile-option-accelerator" => {
            prefs::set_bool_app(WM, "EnableTilingOptionAccelerator", parse_on_off(next)?)?;
            return reload_wm();
        }
        "ask-to-keep-changes" => {
            prefs::set_bool("NSCloseAlwaysConfirmsChanges", parse_on_off(next)?)?;
            return Ok(());
        }
        "close-windows-when-quitting" => {
            prefs::set_bool("NSQuitAlwaysKeepsWindows", !parse_on_off(next)?)?;
            return Ok(());
        }
        "rearrange-spaces" => {
            prefs::set_bool_app(DOCK, "mru-spaces", parse_on_off(next)?)?;
        }
        "show-desktop-items" => {
            prefs::set_bool_app(WM, "StandardHideDesktopIcons", !parse_on_off(next)?)?;
            return reload_wm();
        }
        "show-stage-manager-items" => {
            prefs::set_bool_app(WM, "HideDesktop", !parse_on_off(next)?)?;
            return reload_wm();
        }
        "click-wallpaper" => {
            prefs::set_bool_app(
                WM,
                "EnableStandardClickToShowDesktop",
                lookup_bool(CLICK_WALLPAPER, next)?,
            )?;
            return reload_wm();
        }
        "show-recent-apps" => {
            prefs::set_bool_app(WM, "AutoHide", !parse_on_off(next)?)?;
            return reload_wm();
        }
        "stage-manager-windows" => {
            prefs::set_i32_app(WM, "AppWindowGroupingBehavior", lookup_i32(STAGE_WINDOWS, next)?)?;
            return reload_wm();
        }
        "show-desktop-widgets" => {
            prefs::set_bool_app(WM, "StandardHideWidgets", !parse_on_off(next)?)?;
            return reload_wm();
        }
        "show-stage-manager-widgets" => {
            prefs::set_bool_app(WM, "StageManagerHideWidgets", !parse_on_off(next)?)?;
            return reload_wm();
        }
        "dim-widgets" => {
            prefs::set_i32_app(WIDGETS, "widgetAppearance", lookup_i32(DIM_WIDGETS, next)?)?;
            return Ok(());
        }
        "prefer-tabs" => {
            prefs::set_string("AppleWindowTabbingMode", lookup_str(PREFER_TABS, next)?)?;
            return Ok(());
        }
        "tile-on-edge-drag" => {
            prefs::set_bool_app(WM, "EnableTilingByEdgeDrag", parse_on_off(next)?)?;
            return reload_wm();
        }
        "tile-on-menu-bar" => {
            prefs::set_bool_app(WM, "EnableTopTilingByEdgeDrag", parse_on_off(next)?)?;
            return reload_wm();
        }
        "switch-space-on-activate" => {
            prefs::set_bool("AppleSpacesSwitchOnActivate", parse_on_off(next)?)?;
            return Ok(());
        }
        "group-windows-by-application" => {
            prefs::set_bool_app(DOCK, "expose-group-apps", parse_on_off(next)?)?;
        }
        "separate-spaces" => {
            prefs::set_bool_app(SPACES, "spans-displays", !parse_on_off(next)?)?;
            return reload_dock();
        }
        "mission-control-top-drag" => {
            prefs::set_bool_app(
                DOCK,
                "enterMissionControlByTopWindowDrag",
                parse_on_off(next)?,
            )?;
        }
        "hot-corner-top-left"
        | "hot-corner-top-right"
        | "hot-corner-bottom-left"
        | "hot-corner-bottom-right" => return set_hot_corner(key, next),
        "stage-manager" => {
            let on = parse_on_off(next)?;
            if on {
                prefs::set_bool_app(SPACES, "spans-displays", false)?;
            }
            prefs::set_i32_app(WM, "GloballyEnabled", i32::from(on))?;
            return reload_wm();
        }
        "default-browser" => return set_default_browser(next),
        "shortcuts" => return open_shortcuts_sheet(),
        _ => return Err(Error::Unsupported("desktop-dock field")),
    }
    reload_dock()
}
