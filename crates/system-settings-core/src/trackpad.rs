//! Trackpad — Tahoe 26.5 `TrackpadExtension.appex` stores Settings commits.
//!
//! Live pane (this host, MBA, Force Touch): Point & Click (incl. Quiet Click),
//! Scroll & Zoom, More Gestures. Demo clips are **chapters of one
//! `Trackpad.mov`**, not per-row GIF files. See `docs/re/trackpad.md`.
//!
//! Built-in `com.apple.AppleMultitouchTrackpad` and Bluetooth twin
//! `com.apple.driver.AppleBluetoothMultitouch.trackpad` get the same ints.
//! Global keys (`com.apple.mouse.tapBehavior`, `com.apple.trackpad.scaling`,
//! `com.apple.trackpad.forceClick`, `com.apple.swipescrolldirection`,
//! `AppleEnableSwipeNavigateWithScrolls`) live in NSGlobalDomain.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{notify, prefs, Error, Result};

const BUILTIN: &str = "com.apple.AppleMultitouchTrackpad";
const BLUETOOTH: &str = "com.apple.driver.AppleBluetoothMultitouch.trackpad";
const TAP_BEHAVIOR: &str = "com.apple.mouse.tapBehavior";
const FORCE_CLICK: &str = "com.apple.trackpad.forceClick";
const SCALING: &str = "com.apple.trackpad.scaling";
const NATURAL: &str = "com.apple.swipescrolldirection";
const SWIPE_PAGES_2F: &str = "AppleEnableSwipeNavigateWithScrolls";

const APPEX_RES: &str =
    "/System/Library/ExtensionKit/Extensions/TrackpadExtension.appex/Contents/Resources";

const DOMAIN_CHANGED: &str = "com.apple.AppleMultitouchTrackpadDomainDidChangeNotification";
const TAP_CHANGED: &str = "TapBehaviorDidChangeNotification";
const IO_CHANGED: &str = "com.apple.IOTrackpadPropertyDidChangeNotification";
const TRACKING_CHANGED: &str = "TrackingDidChangeNotification";
const FORCE_CHANGED: &str = "com.apple.ForceSuppressedDidChangeNotification";
const SCROLL_DIR_CHANGED: &str = "SwipeScrollDirectionDidChangeNotification";
const SWIPE_2F_CHANGED: &str = "AppleEnableSwipeNavigateWithScrollsDidChangeNotification";
const SWIPE_3H_CHANGED: &str = "3FHorizSwipeDidChangeNotification";
const SWIPE_4H_CHANGED: &str = "4FHorizSwipeDidChangeNotification";
const SWIPE_3V_CHANGED: &str = "3FVertSwipeDidChangeNotification";
const SWIPE_4V_CHANGED: &str = "4FVertSwipeDidChangeNotification";
const NAV_MODEL_CHANGED: &str = "com.apple.settings.trackpad.NavigationGestureModelDidChange";
const MENU_GESTURES: &str = "com.apple.AppleMenuGesturesDidChangeNotification";

/// Settings English “Tracking speed” (Slow → Fast). Unset store → `medium`.
pub const TRACKING_SPEEDS: &[&str] = &[
    "slowest",
    "slower",
    "slow",
    "medium",
    "fast",
    "faster",
    "fastest",
];
const TRACKING_STORE: &[(&str, f32)] = &[
    ("slowest", 0.0),
    ("slower", 0.3125),
    ("slow", 0.5),
    ("medium", 0.6875),
    ("fast", 1.0),
    ("faster", 1.6875),
    ("fastest", 3.0),
];

/// Settings English “Click”.
pub const CLICK_WEIGHTS: &[&str] = &["light", "medium", "firm"];
const CLICK_STORE: &[(&str, i32)] = &[("light", 0), ("medium", 1), ("firm", 2)];

/// Settings English “Look up & data detectors”.
pub const LOOK_UP: &[&str] = &[
    "off",
    "force-click-with-one-finger",
    "tap-with-three-fingers",
];

/// Settings English “Secondary click”.
pub const SECONDARY_CLICK: &[&str] = &[
    "click-with-two-fingers",
    "click-in-bottom-left-corner",
    "click-in-bottom-right-corner",
];

/// Settings English “Swipe between pages”.
pub const SWIPE_PAGES: &[&str] = &[
    "off",
    "scroll-left-or-right-with-two-fingers",
    "swipe-with-three-fingers",
    "swipe-with-two-or-three-fingers",
];

/// Settings English “Swipe between full-screen applications”.
pub const SWIPE_FULL_SCREEN: &[&str] = &[
    "off",
    "swipe-left-or-right-with-three-fingers",
    "swipe-left-or-right-with-four-fingers",
];

/// Settings English “Mission Control”.
pub const MISSION_CONTROL: &[&str] = &[
    "off",
    "swipe-up-with-three-fingers",
    "swipe-up-with-four-fingers",
];

/// Settings English “App Exposé”.
pub const APP_EXPOSE: &[&str] = &[
    "off",
    "swipe-down-with-three-fingers",
    "swipe-down-with-four-fingers",
];

/// One `Trackpad.mov` chapter title → field / token. Settings plays the
/// matching chapter in `GesturesVideoView` when that option is selected.
pub const DEMO_CHAPTERS: &[(&str, &str, &str)] = &[
    ("tap-to-click", "*", "TapToClick"),
    ("quiet-click", "*", "TapToClick"),
    ("look-up", "force-click-with-one-finger", "LookUp_DataDetector-1F"),
    ("look-up", "tap-with-three-fingers", "LookUp_DataDetector-3F"),
    ("look-up", "off", "LookUp_DataDetector-1F"),
    ("secondary-click", "click-with-two-fingers", "SecondaryClick-2F"),
    (
        "secondary-click",
        "click-in-bottom-left-corner",
        "SecondaryClick-1F-L",
    ),
    (
        "secondary-click",
        "click-in-bottom-right-corner",
        "SecondaryClick-1F-R",
    ),
    ("natural-scrolling", "on", "Scroll-Natural"),
    ("natural-scrolling", "off", "Scroll"),
    ("zoom-in-or-out", "*", "ZoomIn_Out"),
    ("smart-zoom", "*", "SmartZoom"),
    ("rotate", "*", "Rotate"),
    (
        "swipe-between-pages",
        "scroll-left-or-right-with-two-fingers",
        "SwipeBetweenPages-2F",
    ),
    (
        "swipe-between-pages",
        "swipe-with-three-fingers",
        "SwipeBetweenPages-3F",
    ),
    (
        "swipe-between-pages",
        "swipe-with-two-or-three-fingers",
        "SwipeBetweenPages-2F",
    ),
    ("swipe-between-pages", "off", "SwipeBetweenPages-2F"),
    (
        "swipe-between-full-screen-applications",
        "swipe-left-or-right-with-three-fingers",
        "SwipeBetweenFullScreen-3F",
    ),
    (
        "swipe-between-full-screen-applications",
        "swipe-left-or-right-with-four-fingers",
        "SwipeBetweenFullScreen-4F",
    ),
    (
        "swipe-between-full-screen-applications",
        "off",
        "SwipeBetweenFullScreen-4F",
    ),
    ("notification-center", "*", "NotificationCenter"),
    (
        "mission-control",
        "swipe-up-with-three-fingers",
        "MissionControl-3F",
    ),
    (
        "mission-control",
        "swipe-up-with-four-fingers",
        "MissionControl-4F",
    ),
    ("mission-control", "off", "MissionControl-4F"),
    ("app-expose", "swipe-down-with-three-fingers", "Exposé-3F"),
    ("app-expose", "swipe-down-with-four-fingers", "Exposé-4F"),
    ("app-expose", "off", "Exposé-4F"),
    ("launchpad", "*", "Launchpad"),
    ("show-desktop", "*", "ShowDesktop"),
    ("tracking-speed", "*", "TapToClick"),
    ("click", "*", "TapToClick"),
    ("force-click", "*", "LookUp_DataDetector-1F"),
    ("three-finger-drag", "*", "TapToClick"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackpadStatus {
    pub tracking_speed: String,
    pub click: String,
    pub force_click: bool,
    pub look_up: String,
    pub secondary_click: String,
    pub tap_to_click: bool,
    pub quiet_click: bool,
    pub three_finger_drag: bool,
    pub natural_scrolling: bool,
    pub zoom_in_or_out: bool,
    pub smart_zoom: bool,
    pub rotate: bool,
    pub swipe_between_pages: String,
    pub swipe_between_full_screen_applications: String,
    pub notification_center: bool,
    pub mission_control: String,
    pub app_expose: String,
    pub launchpad: bool,
    pub show_desktop: bool,
}

/// Rasterized chapter frames for the Slint proto (JPEG stills from `Trackpad.mov`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GestureDemo {
    pub chapter: String,
    pub movie: PathBuf,
    pub frames: Vec<PathBuf>,
}

fn int_app(app: &str, key: &str) -> Option<i32> {
    prefs::get_i32_app(app, key).ok().flatten()
}

fn flag(key: &str, default: bool) -> bool {
    prefs::get_bool_app(BUILTIN, key)
        .ok()
        .flatten()
        .or_else(|| int_app(BUILTIN, key).map(|n| n != 0))
        .unwrap_or(default)
}

fn gesture_on(key: &str, on_value: i32, default: bool) -> bool {
    int_app(BUILTIN, key)
        .map(|n| n == on_value || (on_value == 2 && n != 0))
        .unwrap_or(default)
}

fn write_int(key: &str, value: i32) -> Result<()> {
    prefs::set_i32_app(BUILTIN, key, value)?;
    prefs::set_i32_app(BLUETOOTH, key, value)
}

fn announce(extra: &[&str]) -> Result<()> {
    notify::post(DOMAIN_CHANGED)?;
    notify::post(IO_CHANGED)?;
    for name in extra {
        notify::post(name)?;
    }
    Ok(())
}

fn nearest_f32(store: &[(&str, f32)], value: f32, fallback: &str) -> String {
    store
        .iter()
        .min_by(|(_, a), (_, b)| {
            (a - value)
                .abs()
                .partial_cmp(&(b - value).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| fallback.to_string())
}

fn token_f32(store: &[(&str, f32)], token: &str) -> Result<f32> {
    store
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, n)| *n)
        .ok_or(Error::Unsupported("trackpad tracking-speed token"))
}

fn token_i32(store: &[(&str, i32)], token: &str) -> Result<i32> {
    store
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, n)| *n)
        .ok_or(Error::Unsupported("trackpad token"))
}

fn set_on(next: &str) -> Result<bool> {
    match next {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("trackpad expects on/off")),
    }
}

fn tracking_speed() -> String {
    match prefs::get_f32(SCALING).ok().flatten() {
        Some(v) => nearest_f32(TRACKING_STORE, v, "medium"),
        None => "medium".into(),
    }
}

fn click_weight() -> String {
    match int_app(BUILTIN, "FirstClickThreshold").unwrap_or(1) {
        0 => "light",
        2 => "firm",
        _ => "medium",
    }
    .into()
}

fn force_click() -> bool {
    let suppressed = flag("ForceSuppressed", false);
    let global = prefs::get_bool(FORCE_CLICK).ok().flatten().unwrap_or(true);
    !suppressed && global
}

fn look_up() -> String {
    if int_app(BUILTIN, "TrackpadThreeFingerTapGesture").unwrap_or(0) == 2 {
        "tap-with-three-fingers".into()
    } else if force_click() {
        "force-click-with-one-finger".into()
    } else {
        "off".into()
    }
}

fn secondary_click() -> String {
    let corner = int_app(BUILTIN, "TrackpadCornerSecondaryClick").unwrap_or(0);
    let right = flag("TrackpadRightClick", true);
    match (right, corner) {
        (_, 1) => "click-in-bottom-left-corner",
        (_, 2) => "click-in-bottom-right-corner",
        (false, _) => "click-in-bottom-left-corner",
        _ => "click-with-two-fingers",
    }
    .into()
}

fn swipe_pages() -> String {
    let two = prefs::get_bool(SWIPE_PAGES_2F).ok().flatten().unwrap_or(true);
    let three = int_app(BUILTIN, "TrackpadThreeFingerHorizSwipeGesture").unwrap_or(2);
    match (two, three) {
        (true, 1) => "swipe-with-two-or-three-fingers",
        (false, 1) => "swipe-with-three-fingers",
        (true, _) => "scroll-left-or-right-with-two-fingers",
        (false, _) => "off",
    }
    .into()
}

fn swipe_full_screen() -> String {
    let three = int_app(BUILTIN, "TrackpadThreeFingerHorizSwipeGesture").unwrap_or(2);
    let four = int_app(BUILTIN, "TrackpadFourFingerHorizSwipeGesture").unwrap_or(2);
    if three == 2 && four != 2 {
        "swipe-left-or-right-with-three-fingers".into()
    } else if four == 2 {
        "swipe-left-or-right-with-four-fingers".into()
    } else {
        "off".into()
    }
}

fn vert_swipe(three_token: &str, four_token: &str) -> String {
    let three = int_app(BUILTIN, "TrackpadThreeFingerVertSwipeGesture").unwrap_or(2);
    let four = int_app(BUILTIN, "TrackpadFourFingerVertSwipeGesture").unwrap_or(2);
    if three == 2 && four != 2 {
        three_token.into()
    } else if four == 2 {
        four_token.into()
    } else {
        "off".into()
    }
}

pub fn get() -> Result<TrackpadStatus> {
    let tap = int_app(BUILTIN, "Clicking").is_some_and(|n| n != 0)
        || prefs::get_i32(TAP_BEHAVIOR)?.is_some_and(|n| n != 0);
    Ok(TrackpadStatus {
        tracking_speed: tracking_speed(),
        click: click_weight(),
        force_click: force_click(),
        look_up: look_up(),
        secondary_click: secondary_click(),
        tap_to_click: tap,
        quiet_click: int_app(BUILTIN, "ActuationStrength") == Some(0),
        three_finger_drag: flag("TrackpadThreeFingerDrag", false),
        natural_scrolling: prefs::get_bool(NATURAL)?.unwrap_or(true),
        zoom_in_or_out: flag("TrackpadPinch", true),
        smart_zoom: flag("TrackpadTwoFingerDoubleTapGesture", true),
        rotate: flag("TrackpadRotate", true),
        swipe_between_pages: swipe_pages(),
        swipe_between_full_screen_applications: swipe_full_screen(),
        notification_center: gesture_on("TrackpadTwoFingerFromRightEdgeSwipeGesture", 3, true),
        mission_control: vert_swipe(
            "swipe-up-with-three-fingers",
            "swipe-up-with-four-fingers",
        ),
        app_expose: vert_swipe(
            "swipe-down-with-three-fingers",
            "swipe-down-with-four-fingers",
        ),
        launchpad: gesture_on("TrackpadFiveFingerPinchGesture", 2, true),
        show_desktop: gesture_on("TrackpadFourFingerPinchGesture", 2, true),
    })
}

fn set_look_up(token: &str) -> Result<()> {
    match token {
        "off" => write_int("TrackpadThreeFingerTapGesture", 0),
        "force-click-with-one-finger" => {
            write_int("TrackpadThreeFingerTapGesture", 0)?;
            write_int("ForceSuppressed", 0)?;
            write_int("ActuateDetents", 1)?;
            prefs::set_bool(FORCE_CLICK, true)
        }
        "tap-with-three-fingers" => write_int("TrackpadThreeFingerTapGesture", 2),
        _ => Err(Error::Unsupported("look-up token")),
    }
}

fn set_secondary(token: &str) -> Result<()> {
    match token {
        "click-with-two-fingers" => {
            write_int("TrackpadRightClick", 1)?;
            write_int("TrackpadCornerSecondaryClick", 0)
        }
        "click-in-bottom-left-corner" => {
            write_int("TrackpadRightClick", 0)?;
            write_int("TrackpadCornerSecondaryClick", 1)
        }
        "click-in-bottom-right-corner" => {
            write_int("TrackpadRightClick", 0)?;
            write_int("TrackpadCornerSecondaryClick", 2)
        }
        _ => Err(Error::Unsupported("secondary-click token")),
    }
}

fn set_swipe_pages(token: &str) -> Result<()> {
    match token {
        "off" => {
            prefs::set_bool(SWIPE_PAGES_2F, false)?;
            if int_app(BUILTIN, "TrackpadThreeFingerHorizSwipeGesture") == Some(1) {
                write_int("TrackpadThreeFingerHorizSwipeGesture", 0)?;
            }
        }
        "scroll-left-or-right-with-two-fingers" => {
            prefs::set_bool(SWIPE_PAGES_2F, true)?;
            if int_app(BUILTIN, "TrackpadThreeFingerHorizSwipeGesture") == Some(1) {
                write_int("TrackpadThreeFingerHorizSwipeGesture", 0)?;
            }
        }
        "swipe-with-three-fingers" => {
            prefs::set_bool(SWIPE_PAGES_2F, false)?;
            write_int("TrackpadThreeFingerHorizSwipeGesture", 1)?;
        }
        "swipe-with-two-or-three-fingers" => {
            prefs::set_bool(SWIPE_PAGES_2F, true)?;
            write_int("TrackpadThreeFingerHorizSwipeGesture", 1)?;
        }
        _ => return Err(Error::Unsupported("swipe-between-pages token")),
    }
    Ok(())
}

fn set_swipe_full_screen(token: &str) -> Result<()> {
    let pages = int_app(BUILTIN, "TrackpadThreeFingerHorizSwipeGesture").unwrap_or(2);
    match token {
        "off" => {
            write_int("TrackpadFourFingerHorizSwipeGesture", 0)?;
            if pages == 2 {
                write_int("TrackpadThreeFingerHorizSwipeGesture", 0)?;
            }
        }
        "swipe-left-or-right-with-three-fingers" => {
            write_int("TrackpadThreeFingerHorizSwipeGesture", 2)?;
            write_int("TrackpadFourFingerHorizSwipeGesture", 0)?;
        }
        "swipe-left-or-right-with-four-fingers" => {
            write_int("TrackpadFourFingerHorizSwipeGesture", 2)?;
            if pages == 2 {
                write_int("TrackpadThreeFingerHorizSwipeGesture", 0)?;
            }
        }
        _ => return Err(Error::Unsupported("swipe-between-full-screen token")),
    }
    Ok(())
}

fn set_vert(token: &str, three: &str, four: &str) -> Result<()> {
    match token {
        "off" => {
            write_int("TrackpadThreeFingerVertSwipeGesture", 0)?;
            write_int("TrackpadFourFingerVertSwipeGesture", 0)
        }
        t if t == three => {
            write_int("TrackpadThreeFingerVertSwipeGesture", 2)?;
            write_int("TrackpadFourFingerVertSwipeGesture", 0)
        }
        t if t == four => {
            write_int("TrackpadFourFingerVertSwipeGesture", 2)?;
            write_int("TrackpadThreeFingerVertSwipeGesture", 0)
        }
        _ => Err(Error::Unsupported("trackpad vertical-swipe token")),
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "tracking-speed" => {
            prefs::set_f32(SCALING, token_f32(TRACKING_STORE, next)?)?;
            announce(&[TRACKING_CHANGED])
        }
        "click" => {
            let n = token_i32(CLICK_STORE, next)?;
            write_int("FirstClickThreshold", n)?;
            write_int("SecondClickThreshold", n)?;
            announce(&[])
        }
        "force-click" => {
            let on = set_on(next)?;
            write_int("ForceSuppressed", i32::from(!on))?;
            write_int("ActuateDetents", i32::from(on))?;
            prefs::set_bool(FORCE_CLICK, on)?;
            announce(&[FORCE_CHANGED])
        }
        "look-up" => {
            set_look_up(next)?;
            announce(&[FORCE_CHANGED])
        }
        "secondary-click" => {
            set_secondary(next)?;
            announce(&[])
        }
        "tap-to-click" => {
            let bit = i32::from(set_on(next)?);
            write_int("Clicking", bit)?;
            prefs::set_i32(TAP_BEHAVIOR, bit)?;
            announce(&[TAP_CHANGED])
        }
        "quiet-click" => {
            // Live trap: Quiet Click on writes ActuationStrength=0 (was unset).
            write_int("ActuationStrength", if set_on(next)? { 0 } else { 1 })?;
            announce(&[])
        }
        "three-finger-drag" => {
            write_int("TrackpadThreeFingerDrag", i32::from(set_on(next)?))?;
            announce(&[])
        }
        "natural-scrolling" => {
            prefs::set_bool(NATURAL, set_on(next)?)?;
            announce(&[SCROLL_DIR_CHANGED])
        }
        "zoom-in-or-out" | "pinch" => {
            write_int("TrackpadPinch", i32::from(set_on(next)?))?;
            announce(&[])
        }
        "smart-zoom" => {
            write_int(
                "TrackpadTwoFingerDoubleTapGesture",
                i32::from(set_on(next)?),
            )?;
            announce(&[])
        }
        "rotate" => {
            write_int("TrackpadRotate", i32::from(set_on(next)?))?;
            announce(&[])
        }
        "swipe-between-pages" => {
            set_swipe_pages(next)?;
            announce(&[SWIPE_2F_CHANGED, SWIPE_3H_CHANGED, NAV_MODEL_CHANGED])
        }
        "swipe-between-full-screen-applications" => {
            set_swipe_full_screen(next)?;
            announce(&[SWIPE_3H_CHANGED, SWIPE_4H_CHANGED, NAV_MODEL_CHANGED])
        }
        "notification-center" => {
            write_int(
                "TrackpadTwoFingerFromRightEdgeSwipeGesture",
                if set_on(next)? { 3 } else { 0 },
            )?;
            announce(&[])
        }
        "mission-control" => {
            set_vert(
                next,
                "swipe-up-with-three-fingers",
                "swipe-up-with-four-fingers",
            )?;
            announce(&[SWIPE_3V_CHANGED, SWIPE_4V_CHANGED, MENU_GESTURES])
        }
        "app-expose" => {
            set_vert(
                next,
                "swipe-down-with-three-fingers",
                "swipe-down-with-four-fingers",
            )?;
            announce(&[SWIPE_3V_CHANGED, SWIPE_4V_CHANGED, MENU_GESTURES])
        }
        "launchpad" => {
            write_int(
                "TrackpadFiveFingerPinchGesture",
                if set_on(next)? { 2 } else { 0 },
            )?;
            announce(&[MENU_GESTURES])
        }
        "show-desktop" => {
            write_int(
                "TrackpadFourFingerPinchGesture",
                if set_on(next)? { 2 } else { 0 },
            )?;
            announce(&[MENU_GESTURES])
        }
        _ => Err(Error::Unsupported("trackpad field")),
    }
}

fn cache_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
        .join("Library/Caches/ss2-trackpad")
}

fn movie_path() -> PathBuf {
    let dark = prefs::get_string("AppleInterfaceStyle")
        .ok()
        .flatten()
        .as_deref()
        == Some("Dark");
    PathBuf::from(APPEX_RES).join(if dark {
        "Trackpad-dark.mov"
    } else {
        "Trackpad.mov"
    })
}

fn naturalize(chapter: &str, natural: bool) -> String {
    if !natural {
        return chapter.into();
    }
    match chapter {
        "Scroll" => "Scroll-Natural".into(),
        "SwipeBetweenPages-2F" => "SwipeBetweenPages-2F-Natural".into(),
        "SwipeBetweenFullScreen-3F" => "SwipeBetweenFullScreen-3F-Natural".into(),
        "SwipeBetweenFullScreen-4F" => "SwipeBetweenFullScreen-4F-Natural".into(),
        other => other.into(),
    }
}

/// Chapter title Settings would play for this public field + token.
pub fn demo_chapter(key: &str, value: &str) -> Option<&'static str> {
    DEMO_CHAPTERS
        .iter()
        .find(|(k, v, _)| *k == key && (*v == value || *v == "*"))
        .map(|(_, _, chapter)| *chapter)
}

fn extract_chapter(movie: &Path, chapter: &str, dest: &Path) -> bool {
    let helper = crate::user_store::sidecar_helper(
        "SS2_TRACKPAD_DEMO",
        option_env!("SS2_TRACKPAD_DEMO"),
        "ss2-trackpad-demo",
    )
    .or_else(|| {
        [
            PathBuf::from("target/debug/ss2-trackpad-demo"),
            PathBuf::from("target/release/ss2-trackpad-demo"),
        ]
        .into_iter()
        .find(|p| p.exists())
    });
    let Some(helper) = helper else {
        return false;
    };
    Command::new(helper)
        .arg(movie)
        .arg(chapter)
        .arg(dest)
        .arg("8")
        .status()
        .ok()
        .is_some_and(|s| s.success())
}

/// JPEG frames for the selected option’s tutorial chapter (cached under
/// `~/Library/Caches/ss2-trackpad/<chapter>/`).
pub fn demo_for(key: &str, value: &str) -> Option<GestureDemo> {
    let base = demo_chapter(key, value)?;
    let natural = prefs::get_bool(NATURAL).ok().flatten().unwrap_or(true);
    let chapter = naturalize(base, natural);
    let dest = cache_dir().join(&chapter);
    let mut frames: Vec<PathBuf> = (0..8)
        .map(|i| dest.join(format!("{i:02}.jpg")))
        .filter(|p| p.is_file())
        .collect();
    if frames.is_empty() {
        let movie = movie_path();
        if movie.is_file() {
            let _ = extract_chapter(&movie, &chapter, &dest);
            frames = (0..8)
                .map(|i| dest.join(format!("{i:02}.jpg")))
                .filter(|p| p.is_file())
                .collect();
        }
    }
    if frames.is_empty() {
        return None;
    }
    Some(GestureDemo {
        chapter,
        movie: movie_path(),
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_tokens_are_kebab() {
        for token in TRACKING_SPEEDS
            .iter()
            .chain(CLICK_WEIGHTS)
            .chain(LOOK_UP)
            .chain(SECONDARY_CLICK)
            .chain(SWIPE_PAGES)
            .chain(SWIPE_FULL_SCREEN)
            .chain(MISSION_CONTROL)
            .chain(APP_EXPOSE)
        {
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{token}"
            );
        }
    }

    #[test]
    fn demo_maps_selected_option() {
        assert_eq!(
            demo_chapter("tap-to-click", "on"),
            Some("TapToClick")
        );
        assert_eq!(
            demo_chapter("look-up", "tap-with-three-fingers"),
            Some("LookUp_DataDetector-3F")
        );
        assert_eq!(
            demo_chapter("secondary-click", "click-in-bottom-left-corner"),
            Some("SecondaryClick-1F-L")
        );
        assert_eq!(
            demo_chapter("natural-scrolling", "on"),
            Some("Scroll-Natural")
        );
        assert_eq!(
            demo_chapter("app-expose", "swipe-down-with-three-fingers"),
            Some("Exposé-3F")
        );
    }

    #[test]
    fn live_host_point_and_click() {
        let pad = get().expect("trackpad");
        assert_eq!(pad.tracking_speed, "medium");
        assert_eq!(pad.click, "medium");
        assert!(pad.force_click);
        assert_eq!(pad.look_up, "force-click-with-one-finger");
        assert_eq!(pad.secondary_click, "click-with-two-fingers");
        assert!(!pad.tap_to_click);
        assert!(!pad.quiet_click);
        assert!(!pad.three_finger_drag);
        assert!(pad.natural_scrolling);
        assert!(pad.zoom_in_or_out);
        assert!(pad.rotate);
        assert!(pad.smart_zoom);
    }
}
