//! Displays — brightness, Night Shift, True Tone, auto-brightness, resolution.
//!
//! Brightness is DisplayServices SPI (same as Settings / WindowServer).
//! Night Shift / True Tone are CoreBrightness `CBBlueLightClient` /
//! `CBTrueToneClient`. Auto-brightness is ByHost `com.apple.BezelServices`
//! `dAuto`. Resolution is `CGDisplaySetDisplayMode` (HiDPI modes included).

use std::ffi::CStr;
use std::io::Cursor;
use std::os::raw::c_void;
use std::ptr;
use std::sync::OnceLock;

use crate::prefs;
use crate::{Error, Result};

pub const BRIGHTNESS: &[(&str, f32)] = &[("dim", 0.25), ("medium", 0.55), ("bright", 0.85)];
pub const NIGHT_SHIFT: &[&str] = &["off", "sunset-to-sunrise", "scheduled"];
/// Point-size tokens for this host's Color LCD (HiDPI preferred on apply).
pub const RESOLUTIONS: &[&str] = &[
    "1280x800",
    "1440x900",
    "1650x1050",
    "1680x1050",
    "2048x1280",
    "2560x1600",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayStatus {
    pub name: String,
    pub resolution: String,
    pub main: bool,
    pub automatically_adjust_brightness: bool,
    pub brightness: String,
    pub night_shift: String,
    pub true_tone: bool,
    pub chipset: Option<String>,
}

type GetBright = unsafe extern "C" fn(u32, *mut f32) -> i32;
type SetBright = unsafe extern "C" fn(u32, f32) -> i32;
type CanBright = unsafe extern "C" fn(u32) -> u8;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGDisplayShowDuplicateLowResolutionModes: *const c_void;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayCopyAllDisplayModes(display: u32, options: *const c_void) -> *const c_void;
    fn CGDisplayCopyDisplayMode(display: u32) -> *const c_void;
    fn CGDisplayModeGetWidth(mode: *const c_void) -> usize;
    fn CGDisplayModeGetHeight(mode: *const c_void) -> usize;
    fn CGDisplayModeGetPixelWidth(mode: *const c_void) -> usize;
    fn CGDisplayModeRetain(mode: *const c_void) -> *const c_void;
    fn CGDisplayModeRelease(mode: *const c_void);
    fn CGBeginDisplayConfiguration(config: *mut *mut c_void) -> i32;
    fn CGConfigureDisplayWithDisplayMode(
        config: *mut c_void,
        display: u32,
        mode: *const c_void,
        options: *const c_void,
    ) -> i32;
    fn CGCompleteDisplayConfiguration(config: *mut c_void, option: u32) -> i32;
    fn CGCancelDisplayConfiguration(config: *mut c_void) -> i32;
}

#[repr(C)]
struct CFDictionaryCallBacks {
    version: isize,
    retain: *const c_void,
    release: *const c_void,
    copy_description: *const c_void,
    equal: *const c_void,
    hash: *const c_void,
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: CFDictionaryCallBacks;
    static kCFTypeDictionaryValueCallBacks: CFDictionaryCallBacks;
    fn CFDictionaryCreateMutable(
        allocator: *const c_void,
        capacity: isize,
        key_callbacks: *const CFDictionaryCallBacks,
        value_callbacks: *const CFDictionaryCallBacks,
    ) -> *mut c_void;
    fn CFDictionarySetValue(dictionary: *mut c_void, key: *const c_void, value: *const c_void);
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
    fn CFRelease(cf: *const c_void);
}

fn hidpi_mode_options() -> *mut c_void {
    unsafe {
        let dictionary = CFDictionaryCreateMutable(
            ptr::null(),
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        if !dictionary.is_null() {
            CFDictionarySetValue(
                dictionary,
                kCGDisplayShowDuplicateLowResolutionModes,
                kCFBooleanTrue,
            );
        }
        dictionary
    }
}

fn parse_resolution_token(raw: &str) -> Option<(usize, usize)> {
    let compact: String = raw
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .take_while(|ch| *ch != '@' && *ch != '(')
        .collect();
    let (width, height) = compact.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn current_resolution_token() -> Option<String> {
    unsafe {
        let mode = CGDisplayCopyDisplayMode(CGMainDisplayID());
        if mode.is_null() {
            return None;
        }
        let token = format!(
            "{}x{}",
            CGDisplayModeGetWidth(mode),
            CGDisplayModeGetHeight(mode)
        );
        CGDisplayModeRelease(mode);
        Some(token)
    }
}

fn set_resolution_token(token: &str) -> Result<()> {
    let (width, height) =
        parse_resolution_token(token).ok_or(Error::Unsupported("resolution WxH token"))?;
    unsafe {
        let display = CGMainDisplayID();
        let options = hidpi_mode_options();
        let modes = CGDisplayCopyAllDisplayModes(display, options);
        if !options.is_null() {
            CFRelease(options);
        }
        if modes.is_null() {
            return Err(Error::Unsupported("CGDisplayCopyAllDisplayModes failed"));
        }
        let count = CFArrayGetCount(modes);
        let mut best: *const c_void = ptr::null();
        let mut best_pixels = 0usize;
        for index in 0..count {
            let mode = CFArrayGetValueAtIndex(modes, index);
            if mode.is_null() {
                continue;
            }
            if CGDisplayModeGetWidth(mode) != width || CGDisplayModeGetHeight(mode) != height {
                continue;
            }
            let pixels = CGDisplayModeGetPixelWidth(mode);
            if best.is_null() || pixels > best_pixels {
                best = mode;
                best_pixels = pixels;
            }
        }
        if best.is_null() {
            CFRelease(modes);
            return Err(Error::Unsupported("resolution mode not available"));
        }
        let retained = CGDisplayModeRetain(best);
        CFRelease(modes);
        let mut config = ptr::null_mut();
        let begin = CGBeginDisplayConfiguration(&mut config);
        if begin != 0 || config.is_null() {
            CGDisplayModeRelease(retained);
            return Err(Error::Unsupported("CGBeginDisplayConfiguration failed"));
        }
        let configured = CGConfigureDisplayWithDisplayMode(config, display, retained, ptr::null());
        // kCGConfigurePermanently — process-local SetDisplayMode reverts on exit.
        let status = if configured == 0 {
            CGCompleteDisplayConfiguration(config, 1)
        } else {
            CGCancelDisplayConfiguration(config);
            configured
        };
        CGDisplayModeRelease(retained);
        if status != 0 {
            return Err(Error::Unsupported("CGCompleteDisplayConfiguration failed"));
        }
    }
    let now = current_resolution_token().unwrap_or_default();
    if parse_resolution_token(&now) != Some((width, height)) {
        return Err(Error::Unsupported("resolution did not stick"));
    }
    Ok(())
}

struct DisplayApi {
    get_brightness: Option<GetBright>,
    set_brightness: Option<SetBright>,
    can_change: Option<CanBright>,
}

unsafe impl Send for DisplayApi {}
unsafe impl Sync for DisplayApi {}

fn display_api() -> &'static DisplayApi {
    static API: OnceLock<DisplayApi> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let path = CStr::from_bytes_with_nul_unchecked(
            b"/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices\0",
        );
        let handle = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
        let load = |name: &[u8]| -> *mut c_void {
            if handle.is_null() {
                return ptr::null_mut();
            }
            libc::dlsym(handle, name.as_ptr() as *const _)
        };
        let as_get = |p: *mut c_void| {
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, GetBright>(p))
            }
        };
        let as_set = |p: *mut c_void| {
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, SetBright>(p))
            }
        };
        let as_can = |p: *mut c_void| {
            if p.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, CanBright>(p))
            }
        };
        DisplayApi {
            get_brightness: as_get(load(b"DisplayServicesGetBrightness\0")),
            set_brightness: as_set(load(b"DisplayServicesSetBrightness\0")),
            can_change: as_can(load(b"DisplayServicesCanChangeBrightness\0")),
        }
    })
}

fn brightness_value() -> Option<f32> {
    let api = display_api();
    let display = unsafe { CGMainDisplayID() };
    if let Some(can) = api.can_change {
        if unsafe { can(display) } == 0 {
            return None;
        }
    }
    let get = api.get_brightness?;
    let mut value = 0.0f32;
    let status = unsafe { get(display, &mut value) };
    (status == 0).then_some(value)
}

fn set_brightness_value(value: f32) -> Result<()> {
    let set = display_api()
        .set_brightness
        .ok_or(Error::Unsupported("DisplayServicesSetBrightness missing"))?;
    let status = unsafe { set(CGMainDisplayID(), value.clamp(0.0, 1.0)) };
    if status == 0 {
        Ok(())
    } else {
        Err(Error::Unsupported("DisplayServicesSetBrightness failed"))
    }
}

fn brightness_token(value: f32) -> String {
    format!("{}", (value.clamp(0.0, 1.0) * 100.0).round() as i32)
}

fn parse_brightness(raw: &str) -> Result<f32> {
    if let Some((_, value)) = BRIGHTNESS.iter().find(|(token, _)| *token == raw) {
        return Ok(*value);
    }
    let number: f32 = raw
        .parse()
        .map_err(|_| Error::Unsupported("brightness 0-100"))?;
    if !number.is_finite() {
        return Err(Error::Unsupported("brightness 0-100"));
    }
    Ok((number / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod brightness_percent_tests {
    use super::parse_brightness;

    #[test]
    fn numeric_brightness_is_always_a_public_percentage() {
        for (input, expected) in [("0", 0.0), ("1", 0.01), ("50", 0.5), ("100", 1.0)] {
            let actual = parse_brightness(input).expect("valid percent");
            assert!((actual - expected).abs() < f32::EPSILON, "{input} -> {actual}");
        }
        for (input, expected) in [("dim", 0.25), ("medium", 0.55), ("bright", 0.85)] {
            let actual = parse_brightness(input).expect("valid named brightness");
            assert!((actual - expected).abs() < f32::EPSILON, "{input} -> {actual}");
        }
        assert!(parse_brightness("NaN").is_err());
        assert!(parse_brightness("inf").is_err());
    }
}

type ObjcId = *mut c_void;
type Sel = *mut c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const i8) -> ObjcId;
    fn sel_registerName(name: *const i8) -> Sel;
    fn class_getInstanceMethod(cls: ObjcId, name: Sel) -> *mut c_void;
    fn objc_msgSend();
}

fn load_core_brightness() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| unsafe {
        let path = CStr::from_bytes_with_nul_unchecked(
            b"/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness\0",
        );
        let _ = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
    });
}

fn objc_bool_named(class: &[u8], getter: &[u8], setter: &[u8], next: Option<bool>) -> Option<bool> {
    load_core_brightness();
    unsafe {
        let cls = objc_getClass(class.as_ptr() as *const i8);
        if cls.is_null() {
            return None;
        }
        let alloc: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
            std::mem::transmute(objc_msgSend as *const ());
        let init: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
            std::mem::transmute(objc_msgSend as *const ());
        let obj = init(
            alloc(cls, sel_registerName(b"alloc\0".as_ptr() as *const i8)),
            sel_registerName(b"init\0".as_ptr() as *const i8),
        );
        if obj.is_null() {
            return None;
        }
        let getter_sel = sel_registerName(getter.as_ptr() as *const i8);
        let setter_sel = sel_registerName(setter.as_ptr() as *const i8);
        if class_getInstanceMethod(cls, getter_sel).is_null() {
            let rel: unsafe extern "C" fn(ObjcId, Sel) =
                std::mem::transmute(objc_msgSend as *const ());
            rel(obj, sel_registerName(b"release\0".as_ptr() as *const i8));
            return None;
        }
        if let Some(on) = next {
            if class_getInstanceMethod(cls, setter_sel).is_null() {
                let rel: unsafe extern "C" fn(ObjcId, Sel) =
                    std::mem::transmute(objc_msgSend as *const ());
                rel(obj, sel_registerName(b"release\0".as_ptr() as *const i8));
                return None;
            }
            let set: unsafe extern "C" fn(ObjcId, Sel, u8) =
                std::mem::transmute(objc_msgSend as *const ());
            set(obj, setter_sel, u8::from(on));
        }
        let get: unsafe extern "C" fn(ObjcId, Sel) -> u8 =
            std::mem::transmute(objc_msgSend as *const ());
        let value = get(obj, getter_sel) != 0;
        let rel: unsafe extern "C" fn(ObjcId, Sel) = std::mem::transmute(objc_msgSend as *const ());
        rel(obj, sel_registerName(b"release\0".as_ptr() as *const i8));
        Some(value)
    }
}

fn night_shift_enabled() -> bool {
    objc_bool_named(
        b"CBBlueLightClient\0",
        b"isEnabled\0",
        b"setEnabled:\0",
        None,
    )
    .unwrap_or(false)
}

fn set_night_shift(on: bool) -> Result<()> {
    objc_bool_named(
        b"CBBlueLightClient\0",
        b"isEnabled\0",
        b"setEnabled:\0",
        Some(on),
    )
    .map(|_| ())
    .ok_or(Error::Unsupported("CBBlueLightClient missing"))
}

fn true_tone_enabled() -> bool {
    objc_bool_named(
        b"CBTrueToneClient\0",
        b"isEnabled\0",
        b"setEnabled:\0",
        None,
    )
    .or_else(|| {
        objc_bool_named(
            b"CBTrueToneClient\0",
            b"enabled\0",
            b"setEnabled:\0",
            None,
        )
    })
    .unwrap_or(false)
}

fn set_true_tone(on: bool) -> Result<()> {
    objc_bool_named(
        b"CBTrueToneClient\0",
        b"isEnabled\0",
        b"setEnabled:\0",
        Some(on),
    )
    .or_else(|| {
        objc_bool_named(
            b"CBTrueToneClient\0",
            b"enabled\0",
            b"setEnabled:\0",
            Some(on),
        )
    })
    .map(|_| ())
    .ok_or(Error::Unsupported("CBTrueToneClient missing"))
}

fn auto_brightness() -> bool {
    prefs::get_bool_app_current_host("com.apple.BezelServices", "dAuto")
        .ok()
        .flatten()
        .unwrap_or(true)
}

fn profiler_display() -> Result<(String, String, bool, Option<String>, bool)> {
    let stdout = crate::user_store::system_profiler_xml("SPDisplaysDataType")
        .ok_or(Error::Unsupported("system_profiler Displays failed"))?;
    let root = plist::Value::from_reader(Cursor::new(stdout))
        .map_err(|_| Error::Unsupported("invalid Displays profiler plist"))?;
    let items = root
        .as_array()
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("_items"))
        .and_then(plist::Value::as_array)
        .ok_or(Error::Unsupported("no display items"))?;
    let gpu = items
        .first()
        .and_then(plist::Value::as_dictionary)
        .ok_or(Error::Unsupported("no GPU item"))?;
    let chipset = gpu
        .get("sppci_model")
        .and_then(plist::Value::as_string)
        .map(str::to_owned);
    let display = gpu
        .get("spdisplays_ndrvs")
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .ok_or(Error::Unsupported("no connected display"))?;
    Ok((
        display
            .get("_name")
            .and_then(plist::Value::as_string)
            .unwrap_or("Display")
            .to_owned(),
        display
            .get("_spdisplays_resolution")
            .and_then(plist::Value::as_string)
            .unwrap_or_default()
            .to_owned(),
        display
            .get("spdisplays_main")
            .and_then(plist::Value::as_string)
            .is_some_and(|value| value == "spdisplays_yes"),
        chipset,
        display
            .get("spdisplays_ambient_brightness")
            .and_then(plist::Value::as_string)
            .is_some_and(|value| value == "spdisplays_yes"),
    ))
}

pub fn get() -> Result<DisplayStatus> {
    let (name, profiler_resolution, main, chipset, profiler_auto) = profiler_display()?;
    Ok(DisplayStatus {
        name,
        resolution: current_resolution_token().unwrap_or_else(|| {
            parse_resolution_token(&profiler_resolution)
                .map(|(width, height)| format!("{width}x{height}"))
                .unwrap_or(profiler_resolution)
        }),
        main,
        automatically_adjust_brightness: auto_brightness() || profiler_auto,
        brightness: brightness_token(brightness_value().unwrap_or(0.55)),
        night_shift: if night_shift_enabled() {
            "sunset-to-sunrise".into()
        } else {
            "off".into()
        },
        true_tone: true_tone_enabled(),
        chipset,
    })
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "auto-brightness" => {
            prefs::set_bool_app_current_host("com.apple.BezelServices", "dAuto", parse_on_off(next)?)
        }
        "brightness" => set_brightness_value(parse_brightness(next)?),
        "night-shift" => match next {
            "off" => set_night_shift(false),
            "sunset-to-sunrise" | "scheduled" | "on" => set_night_shift(true),
            _ => Err(Error::Unsupported("night-shift token")),
        },
        "true-tone" => set_true_tone(parse_on_off(next)?),
        "resolution" => set_resolution_token(next),
        _ => Err(Error::Unsupported("display field")),
    }
}
