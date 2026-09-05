//! AirDrop & Continuity — sharingd / SFAirDrop mode, Handoff ByHost flags,
//! iPhone Widgets (`com.apple.chronod`), and AirPlay Receiver GET
//! (see `docs/re/airdrop-handoff.md`).

use std::ffi::CStr;
use std::os::raw::c_void;
use std::sync::OnceLock;

use crate::user_store::{self, home_plist, string_key};
use crate::{notify, prefs, Error, Result};

const SHARINGD: &str = "com.apple.sharingd";
const KEY: &str = "DiscoverableMode";
const USERACTIVITY: &str = "com.apple.coreservices.useractivityd";
const ADVERTISE: &str = "ActivityAdvertisingAllowed";
const RECEIVE: &str = "ActivityReceivingAllowed";
const CHRONOD: &str = "com.apple.chronod";
const REMOTE_WIDGETS: &str = "remoteWidgetsEnabled";
const AIRPLAY_SECURITY: &str = "com.apple.airplay.security";
const RECEIVER_DISABLED: &str = "ReceiverDisabled";

/// Settings English AirDrop receiver mode. Tahoe popup shows "No One" for `off`.
pub const DISCOVERABLE: &[(&str, &str)] = &[
    ("off", "Off"),
    ("contacts-only", "Contacts Only"),
    ("everyone", "Everyone"),
];

/// `SFAirDropDiscoveryController.discoverableMode` store ordinals.
pub const DISCOVERABLE_MODE: &[(&str, isize)] =
    &[("off", 0), ("contacts-only", 1), ("everyone", 2)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirDropStatus {
    pub discoverable_mode: String,
    pub handoff: bool,
    pub iphone_widgets: bool,
    pub airplay_receiver: bool,
}

fn token_for(store: &str) -> String {
    DISCOVERABLE
        .iter()
        .find(|(_, english)| english.eq_ignore_ascii_case(store) || *english == store)
        .or_else(|| DISCOVERABLE.iter().find(|(token, _)| *token == store))
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| store.to_ascii_lowercase().replace(' ', "-"))
}

fn token_for_mode(mode: isize) -> String {
    DISCOVERABLE_MODE
        .iter()
        .find(|(_, value)| *value == mode)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| "off".into())
}

fn handoff_enabled() -> bool {
    let advertise = prefs::get_bool_app_current_host(USERACTIVITY, ADVERTISE)
        .ok()
        .flatten();
    let receive = prefs::get_bool_app_current_host(USERACTIVITY, RECEIVE)
        .ok()
        .flatten();
    advertise.unwrap_or(true) && receive.unwrap_or(true)
}

fn widgets_enabled() -> bool {
    prefs::get_bool_app(CHRONOD, REMOTE_WIDGETS)
        .ok()
        .flatten()
        .unwrap_or(true)
}

fn airplay_receiver_enabled() -> bool {
    !prefs::get_bool_app(AIRPLAY_SECURITY, RECEIVER_DISABLED)
        .ok()
        .flatten()
        .unwrap_or(false)
}

pub fn get() -> Result<AirDropStatus> {
    let discoverable_mode = discoverable_mode()
        .map(token_for_mode)
        .unwrap_or_else(|| {
            let store = prefs::get_string_app(SHARINGD, KEY)
                .ok()
                .flatten()
                .unwrap_or_else(|| string_key(&home_plist(SHARINGD).unwrap_or_default(), KEY, "Off"));
            token_for(&store)
        });
    Ok(AirDropStatus {
        discoverable_mode,
        handoff: handoff_enabled(),
        iphone_widgets: widgets_enabled(),
        airplay_receiver: airplay_receiver_enabled(),
    })
}

fn store_for(token: &str) -> Result<&'static str> {
    DISCOVERABLE
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, english)| *english)
        .ok_or(Error::Unsupported("off|contacts-only|everyone"))
}

fn mode_for(token: &str) -> Result<isize> {
    DISCOVERABLE_MODE
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("off|contacts-only|everyone"))
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_handoff(on: bool) -> Result<()> {
    prefs::set_bool_app_current_host(USERACTIVITY, ADVERTISE, on)?;
    prefs::set_bool_app_current_host(USERACTIVITY, RECEIVE, on)?;
    let _ = notify::post("com.apple.coreservices.useractivityd");
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "discoverable" => {
            let mode = mode_for(next)?;
            if !set_discoverable_mode(mode) || discoverable_mode() != Some(mode) {
                return Err(Error::Unsupported(
                    "AirDrop mode requires System Settings / sharingd",
                ));
            }
            prefs::set_string_app(SHARINGD, KEY, store_for(next)?)?;
            user_store::invalidate_home_plist(SHARINGD);
            let _ = notify::post("com.apple.sharingd.DiscoverableModeChanged");
            Ok(())
        }
        "handoff" => set_handoff(parse_on_off(next)?),
        "iphone-widgets" => Err(Error::Unsupported(
            "iPhone Widgets writes need Chrono RemoteDeviceService",
        )),
        "airplay-receiver" | "airplay-for" | "require-password" => Err(Error::Unsupported(
            "AirPlay Receiver writes need administrator authorization",
        )),
        _ => Err(Error::Unsupported("airdrop field")),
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

fn load_sharing() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| unsafe {
        let path = CStr::from_bytes_with_nul_unchecked(
            b"/System/Library/PrivateFrameworks/Sharing.framework/Sharing\0",
        );
        let _ = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
    });
}

fn with_discovery_controller<T>(f: impl FnOnce(ObjcId, ObjcId) -> Option<T>) -> Option<T> {
    load_sharing();
    unsafe {
        let cls = objc_getClass(b"SFAirDropDiscoveryController\0".as_ptr() as *const i8);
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
        let out = f(cls, obj);
        let rel: unsafe extern "C" fn(ObjcId, Sel) = std::mem::transmute(objc_msgSend as *const ());
        rel(obj, sel_registerName(b"release\0".as_ptr() as *const i8));
        out
    }
}

fn discoverable_mode() -> Option<isize> {
    with_discovery_controller(|cls, obj| unsafe {
        let getter = sel_registerName(b"discoverableMode\0".as_ptr() as *const i8);
        if class_getInstanceMethod(cls, getter).is_null() {
            return None;
        }
        let get: unsafe extern "C" fn(ObjcId, Sel) -> isize =
            std::mem::transmute(objc_msgSend as *const ());
        Some(get(obj, getter))
    })
}

fn set_discoverable_mode(mode: isize) -> bool {
    with_discovery_controller(|cls, obj| unsafe {
        let setter = sel_registerName(b"setDiscoverableMode:\0".as_ptr() as *const i8);
        if class_getInstanceMethod(cls, setter).is_null() {
            return Some(false);
        }
        let set: unsafe extern "C" fn(ObjcId, Sel, isize) =
            std::mem::transmute(objc_msgSend as *const ());
        set(obj, setter, mode);
        Some(true)
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discoverable_mode_tokens() {
        assert_eq!(DISCOVERABLE_MODE, &[("off", 0), ("contacts-only", 1), ("everyone", 2)]);
        assert_eq!(token_for_mode(0), "off");
        assert_eq!(token_for_mode(1), "contacts-only");
        assert_eq!(token_for_mode(2), "everyone");
        assert_eq!(mode_for("off").unwrap(), 0);
        assert_eq!(mode_for("contacts-only").unwrap(), 1);
        assert_eq!(mode_for("everyone").unwrap(), 2);
        assert!(mode_for("3").is_err());
    }
}
