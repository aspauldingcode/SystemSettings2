//! C ABI for other languages / dendritic `dlopen`.
//! Wallpaper symbols match macos-wallpaper-daemon-rse `wallpaperkit.h`.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::ptr;
use std::sync::Mutex;

use crate::appearance::{self, Theme};
use crate::battery;
use crate::bluetooth;
use crate::network;
use crate::sip;
use crate::vpn;
use crate::wallpaper;
use crate::wifi;

static LAST_ERROR: Mutex<Option<CString>> = Mutex::new(None);

fn set_err(msg: impl std::fmt::Display) {
    if let Ok(mut g) = LAST_ERROR.lock() {
        *g = CString::new(msg.to_string()).ok();
    }
}

fn ok() -> c_int {
    if let Ok(mut g) = LAST_ERROR.lock() {
        *g = None;
    }
    0
}

#[no_mangle]
pub extern "C" fn ss2_last_error() -> *const c_char {
    match LAST_ERROR.lock() {
        Ok(g) => g.as_ref().map(|s| s.as_ptr()).unwrap_or(ptr::null()),
        Err(_) => ptr::null(),
    }
}

#[no_mangle]
pub extern "C" fn wallpaperkit_last_error() -> *const c_char {
    ss2_last_error()
}

#[no_mangle]
pub extern "C" fn ss2_sip_is_disabled() -> c_int {
    i32::from(sip::sip_status().disabled)
}

#[no_mangle]
pub extern "C" fn ss2_appearance_set_theme(theme: *const c_char) -> c_int {
    if theme.is_null() {
        set_err("null theme");
        return 1;
    }
    let s = unsafe { CStr::from_ptr(theme) }.to_string_lossy();
    let t = match s.as_ref() {
        "dark" => Theme::Dark,
        "auto" => Theme::Auto,
        "light" => Theme::Light,
        _ => {
            set_err("theme must be light|dark|auto");
            return 1;
        }
    };
    match appearance::set_theme(t) {
        Ok(()) => ok(),
        Err(e) => {
            set_err(e);
            1
        }
    }
}

/// Same store System Settings commits. `page` is `appearance` or `wallpaper`.
#[no_mangle]
pub extern "C" fn ss2_apply(
    page: *const c_char,
    key: *const c_char,
    value: *const c_char,
) -> c_int {
    if page.is_null() || key.is_null() || value.is_null() {
        set_err("null ss2_apply arg");
        return 1;
    }
    let page = unsafe { CStr::from_ptr(page) }.to_string_lossy();
    let key = unsafe { CStr::from_ptr(key) }.to_string_lossy();
    let value = unsafe { CStr::from_ptr(value) }.to_string_lossy();
    let r = match page.as_ref() {
        "appearance" => appearance::apply_field(&key, &value),
        "wallpaper" => wallpaper::apply_field(&key, &value),
        "wifi" => wifi::apply_field(&key, &value),
        "battery" => battery::apply_field(&key, &value),
        "bluetooth" => bluetooth::apply_field(&key, &value),
        "network" => network::apply_field(&key, &value),
        "vpn" => vpn::apply_field(&key, &value),
        "desktop-dock" => crate::desktop_dock::apply_field(&key, &value),
        "keyboard" => crate::keyboard::apply_field(&key, &value),
        "mouse" => crate::mouse::apply_field(&key, &value),
        "trackpad" => crate::trackpad::apply_field(&key, &value),
        "accessibility" => crate::accessibility::apply_field(&key, &value),
        "spotlight" => crate::spotlight::apply_field(&key, &value),
        "privacy" => crate::privacy::apply_field(&key, &value),
        "notifications" => crate::notifications::apply_field(&key, &value),
        "sound" => crate::sound::apply_field(&key, &value),
        "focus" => crate::focus::apply_field(&key, &value),
        _ => {
            set_err("unknown ss2_apply page");
            return 1;
        }
    };
    match r {
        Ok(()) => ok(),
        Err(e) => {
            set_err(e);
            1
        }
    }
}

/// `scale`: fill|crop|fit|stretch|center. `also_idle` non-zero copies into Idle.
#[no_mangle]
pub extern "C" fn wallpaperkit_apply_all_spaces(
    path: *const c_char,
    scale: *const c_char,
    also_idle: c_int,
) -> c_int {
    if path.is_null() {
        set_err("null path");
        return 1;
    }
    let path = unsafe { CStr::from_ptr(path) }
        .to_string_lossy()
        .into_owned();
    let scale = if scale.is_null() {
        "crop".to_string()
    } else {
        unsafe { CStr::from_ptr(scale) }
            .to_string_lossy()
            .into_owned()
    };
    match wallpaper::apply_all_spaces(Path::new(&path), &scale, also_idle != 0) {
        Ok(()) => ok(),
        Err(e) => {
            set_err(e);
            1
        }
    }
}

#[no_mangle]
pub extern "C" fn ss2_wallpaper_apply_all_spaces(
    path: *const c_char,
    scale: *const c_char,
    also_idle: c_int,
) -> c_int {
    wallpaperkit_apply_all_spaces(path, scale, also_idle)
}
