//! C ABI for other languages / dendritic `dlopen`.
//! Wallpaper symbols match macos-wallpaper-daemon-rse `wallpaperkit.h`.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::ptr;
use std::sync::Mutex;

use crate::appearance::{self, Theme};
use crate::catalog;
use crate::sip;
use crate::wallpaper;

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

/// Same store System Settings commits. `page`/`key` match `ss2 set` / catalog.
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
    if let Some(item) = catalog::find(&page, &key) {
        if item.access == catalog::Access::Get {
            set_err(format!("{page}/{key} is GET"));
            return 1;
        }
    } else if !catalog::known_section(&page) {
        set_err("unknown ss2_apply page");
        return 1;
    }
    match catalog::apply(&page, &key, &value) {
        Ok(()) => ok(),
        Err(e) => {
            set_err(e);
            1
        }
    }
}

fn write_cstring(out: *mut c_char, out_len: usize, body: &str) -> c_int {
    if out.is_null() || out_len == 0 {
        set_err("null ss2_get buffer");
        return 1;
    }
    let cstr = match CString::new(body) {
        Ok(value) => value,
        Err(_) => {
            set_err("get value has NUL");
            return 1;
        }
    };
    let bytes = cstr.as_bytes_with_nul();
    if bytes.len() > out_len {
        set_err("ss2_get buffer too small");
        return 1;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out.cast::<u8>(), bytes.len());
    }
    ok()
}

/// Same tokens as `ss2 get <page> [key]`. `key` may be null for every pair.
#[no_mangle]
pub extern "C" fn ss2_get(
    page: *const c_char,
    key: *const c_char,
    out: *mut c_char,
    out_len: usize,
) -> c_int {
    if page.is_null() {
        set_err("null ss2_get page");
        return 1;
    }
    let page = unsafe { CStr::from_ptr(page) }.to_string_lossy();
    let key = if key.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(key) }.to_string_lossy().into_owned())
    };
    let body = if let Some(key) = key.as_deref() {
        match catalog::get_field(&page, key) {
            Ok(value) => format!("{key}={value}"),
            Err(e) => {
                set_err(e);
                return 1;
            }
        }
    } else {
        match catalog::get_pairs(&page) {
            Ok(pairs) => pairs
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
            Err(e) => {
                set_err(e);
                return 1;
            }
        }
    };
    write_cstring(out, out_len, &body)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn cstr(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    #[test]
    fn apply_unknown_page_errors() {
        let page = cstr("not-a-pane");
        let key = cstr("x");
        let value = cstr("y");
        assert_ne!(
            ss2_apply(page.as_ptr(), key.as_ptr(), value.as_ptr()),
            0
        );
    }

    #[test]
    fn apply_get_only_discoverable_errors() {
        let page = cstr("airdrop-handoff");
        let key = cstr("discoverable");
        let value = cstr("everyone");
        assert_ne!(
            ss2_apply(page.as_ptr(), key.as_ptr(), value.as_ptr()),
            0
        );
    }

    #[test]
    fn apply_and_get_menu_bar_clock_date() {
        let page = cstr("menu-bar");
        let key = cstr("clock-show-date");
        let on = cstr("on");
        let off = cstr("off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), on.as_ptr()), 0);
        let mut buf = [0i8; 64];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(got, "clock-show-date=on");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), off.as_ptr()), 0);
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let restored = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(restored, "clock-show-date=off");
    }

    #[test]
    fn apply_and_get_handoff_restores_on() {
        let page = cstr("airdrop-handoff");
        let key = cstr("handoff");
        let on = cstr("on");
        let off = cstr("off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), off.as_ptr()), 0);
        let mut buf = [0i8; 32];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(got, "handoff=off");
        assert_eq!(ss2_apply(page.as_ptr(), key.as_ptr(), on.as_ptr()), 0);
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let restored = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert_eq!(restored, "handoff=on");
    }

    #[test]
    fn get_siri_and_sound_tokens() {
        let page = cstr("siri");
        let key = cstr("dictation-enabled");
        let mut buf = [0i8; 64];
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let got = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            got == "dictation-enabled=on" || got == "dictation-enabled=off",
            "{got}"
        );
        let page = cstr("sound");
        let key = cstr("output-muted");
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let muted = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            muted == "output-muted=on" || muted == "output-muted=off",
            "{muted}"
        );
        let page = cstr("keyboard");
        let key = cstr("fn-state");
        assert_eq!(
            ss2_get(page.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len()),
            0
        );
        let fn_state = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy();
        assert!(
            fn_state == "fn-state=on" || fn_state == "fn-state=off",
            "{fn_state}"
        );
    }
}
