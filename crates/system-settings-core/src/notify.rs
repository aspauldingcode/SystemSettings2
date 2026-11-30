use std::ffi::CString;
use std::os::raw::{c_char, c_void};
use std::ptr;

use crate::skylight;
use crate::{Error, Result};

type CFStringRef = *const c_void;
type CFNotificationCenterRef = *const c_void;
type CFNotificationName = CFStringRef;
type CFOptionFlags = usize;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
/// `kCFNotificationDeliverImmediately | kCFNotificationPostToAllSessions`
const POST_NOW_ALL_SESSIONS: CFOptionFlags = 1 | 2;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFNotificationCenterGetDarwinNotifyCenter() -> CFNotificationCenterRef;
    fn CFNotificationCenterGetDistributedCenter() -> CFNotificationCenterRef;
    fn CFNotificationCenterPostNotification(
        center: CFNotificationCenterRef,
        name: CFNotificationName,
        object: *const c_void,
        user_info: *const c_void,
        deliver_immediately: u8,
    );
    fn CFNotificationCenterPostNotificationWithOptions(
        center: CFNotificationCenterRef,
        name: CFNotificationName,
        object: *const c_void,
        user_info: *const c_void,
        options: CFOptionFlags,
    );
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFRelease(cf: *const c_void);
}

extern "C" {
    fn notify_post(name: *const c_char) -> i32;
}

fn with_name(name: &str, mut f: impl FnMut(CFStringRef)) -> Result<()> {
    let c = CString::new(name).map_err(|_| Error::Prefs("notify name contains NUL"))?;
    unsafe {
        let cf = CFStringCreateWithCString(ptr::null(), c.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        if cf.is_null() {
            return Err(Error::Prefs("CFString for notify failed"));
        }
        f(cf);
        CFRelease(cf);
    }
    Ok(())
}

fn post_cf(name: CFStringRef) {
    unsafe {
        CFNotificationCenterPostNotificationWithOptions(
            CFNotificationCenterGetDistributedCenter(),
            name,
            ptr::null(),
            ptr::null(),
            POST_NOW_ALL_SESSIONS,
        );
        CFNotificationCenterPostNotification(
            CFNotificationCenterGetDarwinNotifyCenter(),
            name,
            ptr::null(),
            ptr::null(),
            1,
        );
    }
}

/// Prefs listeners: notify(3) + distributed + Darwin CF centers.
pub fn post(name: &str) -> Result<()> {
    if let Ok(c) = CString::new(name) {
        unsafe {
            notify_post(c.as_ptr());
        }
    }
    with_name(name, post_cf)
}

pub fn post_icon_appearance() -> Result<()> {
    post(APPLE_COLOR)?;
    if let Some(cf) = skylight::icon_change_cfstring() {
        post_cf(cf);
    }
    Ok(())
}

pub const APPLE_INTERFACE_THEME: &str = "AppleInterfaceThemeChangedNotification";
pub const APPLE_COLOR: &str = "AppleColorPreferencesChangedNotification";
/// AppKit `NSColorSetUserAccentColor` posts this (not the ColorPreferences name).
pub const APPLE_AQUA_VARIANT: &str = "AppleAquaColorVariantChanged";
pub const NS_SYSTEM_COLOR: &str = "NSSystemColorPreferencesChangedNotification";
pub const APPLE_SCROLL_BARS: &str = "AppleShowScrollBarsSettingChanged";
pub const APPLE_SIDEBAR: &str = "AppleSideBarDefaultIconSizeChanged";
pub const APPLE_DESKTOP_TINT: &str = "AppleReduceDesktopTintingChanged";
pub const WALLPAPER: &str = "com.apple.wallpaper";
pub const SCREENSAVER: &str = "com.apple.screensaver";
pub const SOUND_SETTINGS: &str = "com.apple.sound.settingsChangedNotification";
pub const SOUND_OUTPUT_DEVICE: &str = "com.apple.sound.outputDeviceChanged";
pub const SOUND_INPUT_DEVICE: &str = "com.apple.sound.inputDeviceChanged";
pub const SOUND_OUTPUT_VOLUME: &str = "com.apple.sound.outputVolumeChanged";
pub const SOUND_ALERT_VOLUME: &str = "com.apple.sound.alertVolumeChanged";
pub const SOUND_MUTE: &str = "com.apple.sound.muteChanged";
