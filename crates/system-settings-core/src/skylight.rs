//! SkyLight private SPI. Prefs persist; these make Appearance chrome apply now.
//! Symbols from `/System/Library/PrivateFrameworks/SkyLight.framework` (DSC).

use std::ffi::CStr;
use std::os::raw::c_void;
use std::ptr;
use std::sync::OnceLock;

const PATH: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";

type SetBool = unsafe extern "C" fn(u8);
type GetBool = unsafe extern "C" fn() -> u8;

#[allow(dead_code)]
struct Api {
    set_legacy: Option<SetBool>,
    get_legacy: Option<GetBool>,
    set_auto: Option<SetBool>,
    #[allow(dead_code)]
    get_auto: Option<GetBool>,
    /// Address of `kSLSCoordinatedIconAppearanceConfigurationChangeNotificationName`.
    icon_note: *const c_void,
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
    let fn_bool = |name: &CStr| {
        let p = sym(name);
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute::<*mut c_void, SetBool>(p))
        }
    };
    let fn_get = |name: &CStr| {
        let p = sym(name);
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute::<*mut c_void, GetBool>(p))
        }
    };
    Api {
        set_legacy: fn_bool(c"SLSSetAppearanceThemeLegacy"),
        get_legacy: fn_get(c"SLSGetAppearanceThemeLegacy"),
        set_auto: fn_bool(c"SLSSetAppearanceThemeSwitchesAutomatically"),
        get_auto: fn_get(c"SLSGetAppearanceThemeSwitchesAutomatically"),
        icon_note: sym(c"kSLSCoordinatedIconAppearanceConfigurationChangeNotificationName"),
    }
}

#[allow(dead_code)]
pub fn appearance_is_dark() -> Option<bool> {
    api().get_legacy.map(|f| unsafe { f() != 0 })
}

#[allow(dead_code)]
pub fn appearance_switches_automatically() -> Option<bool> {
    api().get_auto.map(|f| unsafe { f() != 0 })
}

/// Live Light / Dark / Auto. Call after the matching `NSGlobalDomain` write.
pub fn apply_theme(dark: bool, auto: bool) {
    let a = api();
    if let Some(f) = a.set_auto {
        unsafe { f(u8::from(auto)) }
    }
    if !auto {
        if let Some(f) = a.set_legacy {
            unsafe { f(u8::from(dark)) }
        }
    }
}

/// CFString for coordinated icon-appearance changes, if SkyLight exported it.
pub fn icon_change_cfstring() -> Option<*const c_void> {
    let loc = api().icon_note;
    if loc.is_null() {
        return None;
    }
    // `const CFStringRef kName` — dlsym is &kName.
    let cf = unsafe { *(loc as *const *const c_void) };
    if cf.is_null() {
        Some(loc)
    } else {
        Some(cf)
    }
}
