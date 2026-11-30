//! AppKit user-accent SPI. Prefs persist; `NSColorSetUserAccentColor` updates
//! `globalCachedAccentColor` and posts `AppleAquaColorVariantChanged` so chrome
//! flips now — same path as Appearance.appex `AccentColorModel`.

use std::ffi::CStr;
use std::os::raw::c_void;
use std::ptr;
use std::sync::OnceLock;

const PATH: &CStr = c"/System/Library/Frameworks/AppKit.framework/AppKit";

/// `void NSColorSetUserAccentColor(NSUserAccentColor, BOOL notify)`
type SetAccent = unsafe extern "C" fn(i64, u8);
type GetFlag = unsafe extern "C" fn() -> u8;

struct Api {
    set: Option<SetAccent>,
    hardware: Option<GetFlag>,
}

unsafe impl Send for Api {}
unsafe impl Sync for Api {}

fn api() -> &'static Api {
    static API: OnceLock<Api> = OnceLock::new();
    API.get_or_init(|| unsafe { load() })
}

unsafe fn load() -> Api {
    let handle = libc::dlopen(PATH.as_ptr(), libc::RTLD_LAZY);
    let sym = |name: &CStr| -> *mut c_void {
        if handle.is_null() {
            return ptr::null_mut();
        }
        libc::dlsym(handle, name.as_ptr())
    };
    Api {
        set: {
            let p = sym(c"NSColorSetUserAccentColor");
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, SetAccent>(p))
            }
        },
        hardware: {
            let p = sym(c"NSUserAccentHasHardwareColor");
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, GetFlag>(p))
            }
        },
    }
}

/// AppKit `NSUserAccentColor` for Multicolor: `-2` with hardware accent, else `-3`.
pub fn multicolor_key() -> i64 {
    match api().hardware {
        Some(f) if unsafe { f() } != 0 => -2,
        _ => -3,
    }
}

/// Write accent + Aqua and flush AppKit's process cache. `notify` = YES.
pub fn set_user_accent(key: i64) {
    if let Some(f) = api().set {
        unsafe { f(key, 1) }
    }
}
