//! Minimal pure-Rust Objective-C runtime bridge for CoreWLAN scan results.
//!
//! This deliberately uses `dlopen`/`dlsym` instead of compiling Objective-C
//! or adding an Objective-C wrapper dependency.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::ptr;

use crate::wifi::AvailableNetwork;

type Id = *mut c_void;
type Sel = *mut c_void;
type GetClass = unsafe extern "C" fn(*const c_char) -> Id;
type RegisterSel = unsafe extern "C" fn(*const c_char) -> Sel;
type MsgId = unsafe extern "C" fn(Id, Sel) -> Id;
type MsgIdId = unsafe extern "C" fn(Id, Sel, Id) -> Id;
type MsgIdIdPtr = unsafe extern "C" fn(Id, Sel, Id, *mut Id) -> Id;
type MsgIdBytes = unsafe extern "C" fn(Id, Sel, *const c_void, usize) -> Id;
type MsgAssociate = unsafe extern "C" fn(Id, Sel, Id, Id, Id, Id, *mut Id) -> u8;
type MsgInteger = unsafe extern "C" fn(Id, Sel) -> isize;
type MsgBoolInteger = unsafe extern "C" fn(Id, Sel, isize) -> u8;
type MsgBoolSel = unsafe extern "C" fn(Id, Sel, Sel) -> u8;
type MsgBytes = unsafe extern "C" fn(Id, Sel) -> *const u8;
type MsgCString = unsafe extern "C" fn(Id, Sel) -> *const c_char;
type PoolPush = unsafe extern "C" fn() -> Id;
type PoolPop = unsafe extern "C" fn(Id);
type FindWifiPassword = unsafe extern "C" fn(i32, Id, *mut Id) -> i32;
type SetEapUsernamePassword = unsafe extern "C" fn(i32, Id, Id, Id) -> i32;

struct Runtime {
    get_class: GetClass,
    register_sel: RegisterSel,
    msg_id: MsgId,
    msg_id_id: MsgIdId,
    msg_id_id_ptr: MsgIdIdPtr,
    msg_associate: MsgAssociate,
    msg_id_bytes: MsgIdBytes,
    msg_integer: MsgInteger,
    msg_bool_integer: MsgBoolInteger,
    msg_bool_sel: MsgBoolSel,
    msg_bytes: MsgBytes,
    msg_c_string: MsgCString,
    pool_push: PoolPush,
    pool_pop: PoolPop,
    find_wifi_password: FindWifiPassword,
    set_eap_username_password: SetEapUsernamePassword,
}

unsafe fn symbol<T: Copy>(handle: Id, name: &CStr) -> Option<T> {
    let value = libc::dlsym(handle, name.as_ptr());
    (!value.is_null()).then(|| unsafe { std::mem::transmute_copy::<Id, T>(&value) })
}

unsafe fn runtime() -> Option<Runtime> {
    let objc = unsafe { libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY) };
    if objc.is_null() {
        return None;
    }
    let corewlan = unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/CoreWLAN.framework/CoreWLAN".as_ptr(),
            libc::RTLD_LAZY,
        )
    };
    if corewlan.is_null() {
        return None;
    }
    let msg_send = unsafe { libc::dlsym(objc, c"objc_msgSend".as_ptr()) };
    if msg_send.is_null() {
        return None;
    }
    Some(Runtime {
        get_class: unsafe { symbol(objc, c"objc_getClass")? },
        register_sel: unsafe { symbol(objc, c"sel_registerName")? },
        msg_id: unsafe { std::mem::transmute::<Id, MsgId>(msg_send) },
        msg_id_id: unsafe { std::mem::transmute::<Id, MsgIdId>(msg_send) },
        msg_id_id_ptr: unsafe { std::mem::transmute::<Id, MsgIdIdPtr>(msg_send) },
        msg_associate: unsafe { std::mem::transmute::<Id, MsgAssociate>(msg_send) },
        msg_id_bytes: unsafe { std::mem::transmute::<Id, MsgIdBytes>(msg_send) },
        msg_integer: unsafe { std::mem::transmute::<Id, MsgInteger>(msg_send) },
        msg_bool_integer: unsafe { std::mem::transmute::<Id, MsgBoolInteger>(msg_send) },
        msg_bool_sel: unsafe { std::mem::transmute::<Id, MsgBoolSel>(msg_send) },
        msg_bytes: unsafe { std::mem::transmute::<Id, MsgBytes>(msg_send) },
        msg_c_string: unsafe { std::mem::transmute::<Id, MsgCString>(msg_send) },
        pool_push: unsafe { symbol(objc, c"objc_autoreleasePoolPush")? },
        pool_pop: unsafe { symbol(objc, c"objc_autoreleasePoolPop")? },
        find_wifi_password: unsafe { symbol(corewlan, c"CWKeychainFindWiFiPassword")? },
        set_eap_username_password: unsafe {
            symbol(corewlan, c"CWKeychainSetWiFiEAPUsernameAndPassword")?
        },
    })
}

unsafe fn selector(runtime: &Runtime, name: &str) -> Option<Sel> {
    let name = CString::new(name).ok()?;
    Some(unsafe { (runtime.register_sel)(name.as_ptr()) })
}

unsafe fn send_id(runtime: &Runtime, object: Id, name: &str) -> Option<Id> {
    if object.is_null() {
        return None;
    }
    let value = unsafe { (runtime.msg_id)(object, selector(runtime, name)?) };
    (!value.is_null()).then_some(value)
}

unsafe fn send_integer(runtime: &Runtime, object: Id, name: &str) -> Option<isize> {
    if object.is_null() {
        return None;
    }
    Some(unsafe { (runtime.msg_integer)(object, selector(runtime, name)?) })
}

unsafe fn ns_string(runtime: &Runtime, object: Id) -> Option<String> {
    let bytes = unsafe { (runtime.msg_c_string)(object, selector(runtime, "UTF8String")?) };
    (!bytes.is_null()).then(|| {
        unsafe { CStr::from_ptr(bytes) }
            .to_string_lossy()
            .into_owned()
    })
}

unsafe fn ns_string_object(runtime: &Runtime, value: &str) -> Option<Id> {
    let class_name = CString::new("NSString").ok()?;
    let class = (runtime.get_class)(class_name.as_ptr());
    let bytes = CString::new(value).ok()?;
    let object = unsafe {
        (runtime.msg_id_id)(
            class,
            selector(runtime, "stringWithUTF8String:")?,
            bytes.as_ptr().cast::<c_void>().cast_mut(),
        )
    };
    (!object.is_null()).then_some(object)
}

unsafe fn responds_to(runtime: &Runtime, object: Id, name: &str) -> bool {
    let Some(responds) = (unsafe { selector(runtime, "respondsToSelector:") }) else {
        return false;
    };
    let Some(target) = (unsafe { selector(runtime, name) }) else {
        return false;
    };
    unsafe { (runtime.msg_bool_sel)(object, responds, target) != 0 }
}

unsafe fn information_element_data(runtime: &Runtime, network: Id) -> Option<Vec<u8>> {
    let data = unsafe { send_id(runtime, network, "informationElementData") }?;
    let length = usize::try_from(unsafe { send_integer(runtime, data, "length") }?).ok()?;
    if length == 0 {
        return Some(Vec::new());
    }
    let bytes_sel = unsafe { selector(runtime, "bytes") }?;
    let bytes = unsafe { (runtime.msg_bytes)(data, bytes_sel) };
    if bytes.is_null() {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(bytes, length) }.to_vec())
}

unsafe fn is_personal_hotspot(runtime: &Runtime, network: Id) -> bool {
    if unsafe { responds_to(runtime, network, "isPersonalHotspot") }
        && unsafe { send_integer(runtime, network, "isPersonalHotspot") }.unwrap_or(0) != 0
    {
        return true;
    }
    information_element_data(runtime, network)
        .is_some_and(|data| crate::wifi::apple_personal_hotspot_ie(&data))
}

unsafe fn supports(runtime: &Runtime, network: Id, selector_name: &str, value: isize) -> bool {
    let Some(selector) = (unsafe { selector(runtime, selector_name) }) else {
        return false;
    };
    unsafe { (runtime.msg_bool_integer)(network, selector, value) != 0 }
}

unsafe fn network_security(runtime: &Runtime, network: Id) -> String {
    let modes = [
        (13, "WPA2/WPA3 Personal"),
        (12, "WPA3 Enterprise"),
        (11, "WPA3 Personal"),
        (9, "WPA2 Enterprise"),
        (8, "WPA/WPA2 Enterprise"),
        (4, "WPA2 Personal"),
        (3, "WPA/WPA2 Personal"),
        (2, "WPA Personal"),
        (7, "WPA Enterprise"),
        (6, "Dynamic WEP"),
        (1, "WEP"),
        (15, "OWE Transition"),
        (14, "OWE"),
        (0, "None"),
    ];
    modes
        .into_iter()
        .find(|(mode, _)| unsafe { supports(runtime, network, "supportsSecurity:", *mode) })
        .map(|(_, label)| label)
        .unwrap_or("Unknown")
        .to_owned()
}

unsafe fn network_phy_mode(runtime: &Runtime, network: Id) -> String {
    let labels = [
        (1, "a"),
        (2, "b"),
        (3, "g"),
        (4, "n"),
        (5, "ac"),
        (6, "ax"),
        (7, "be"),
    ];
    let modes = labels
        .into_iter()
        .filter(|(mode, _)| unsafe { supports(runtime, network, "supportsPHYMode:", *mode) })
        .map(|(_, label)| label)
        .collect::<Vec<_>>();
    (!modes.is_empty())
        .then(|| format!("802.11{}", modes.join("/")))
        .unwrap_or_default()
}

unsafe fn network_channel(runtime: &Runtime, network: Id) -> String {
    let Some(channel) = (unsafe { send_id(runtime, network, "wlanChannel") }) else {
        return String::new();
    };
    let number = unsafe { send_integer(runtime, channel, "channelNumber") }.unwrap_or_default();
    let band = match unsafe { send_integer(runtime, channel, "channelBand") }.unwrap_or_default() {
        1 => "2GHz",
        2 => "5GHz",
        3 => "6GHz",
        _ => "",
    };
    let width = match unsafe { send_integer(runtime, channel, "channelWidth") }.unwrap_or_default()
    {
        1 => "20MHz",
        2 => "40MHz",
        3 => "80MHz",
        4 => "160MHz",
        _ => "",
    };
    match (band.is_empty(), width.is_empty()) {
        (false, false) => format!("{number} ({band}, {width})"),
        (false, true) => format!("{number} ({band})"),
        _ => number.to_string(),
    }
}

/// Calls CoreWLAN's synchronous scan API.
///
/// `None` means CoreWLAN was unavailable or denied the scan (normally because
/// the caller lacks Location authorization). An empty vector is a valid scan.
pub fn scan() -> Option<Vec<AvailableNetwork>> {
    unsafe {
        let runtime = runtime()?;
        let pool = (runtime.pool_push)();
        let result = (|| {
            let class_name = CString::new("CWWiFiClient").ok()?;
            let class = (runtime.get_class)(class_name.as_ptr());
            let client = send_id(&runtime, class, "sharedWiFiClient")?;
            let interface = send_id(&runtime, client, "interface")?;
            let mut error = ptr::null_mut();
            let networks = (runtime.msg_id_id_ptr)(
                interface,
                selector(&runtime, "scanForNetworksWithName:error:")?,
                ptr::null_mut(),
                &mut error,
            );
            if networks.is_null() {
                return None;
            }
            let enumerator = send_id(&runtime, networks, "objectEnumerator")?;
            let mut found = Vec::new();
            loop {
                let Some(network) = send_id(&runtime, enumerator, "nextObject") else {
                    break;
                };
                let ssid = send_id(&runtime, network, "ssid")
                    .and_then(|value| ns_string(&runtime, value))
                    .unwrap_or_default();
                if ssid.is_empty() {
                    continue;
                }
                found.push(AvailableNetwork {
                    ssid,
                    channel: network_channel(&runtime, network),
                    phy_mode: network_phy_mode(&runtime, network),
                    security: network_security(&runtime, network),
                    signal_strength_dbm: send_integer(&runtime, network, "rssiValue")
                        .and_then(|value| i64::try_from(value).ok()),
                    noise_dbm: send_integer(&runtime, network, "noiseMeasurement")
                        .and_then(|value| i64::try_from(value).ok()),
                    personal_hotspot: is_personal_hotspot(&runtime, network),
                });
            }
            Some(found)
        })();
        (runtime.pool_pop)(pool);
        result
    }
}

/// Reads the System keychain Wi-Fi password through CoreWLAN.
///
/// The numeric domain (`1`) and three-argument ABI were confirmed at the
/// Wi-Fi extension's live call site. CoreWLAN still enforces the caller's
/// authorization and entitlement policy.
pub fn wifi_password(ssid: &str) -> Option<String> {
    unsafe {
        let runtime = runtime()?;
        let pool = (runtime.pool_push)();
        let result = (|| {
            let class_name = CString::new("NSData").ok()?;
            let class = (runtime.get_class)(class_name.as_ptr());
            let data = (runtime.msg_id_bytes)(
                class,
                selector(&runtime, "dataWithBytes:length:")?,
                ssid.as_ptr().cast(),
                ssid.len(),
            );
            if data.is_null() {
                return None;
            }
            let mut password = ptr::null_mut();
            let status = (runtime.find_wifi_password)(1, data, &mut password);
            if status != 0 || password.is_null() {
                return None;
            }
            ns_string(&runtime, password)
        })();
        (runtime.pool_pop)(pool);
        result
    }
}

/// Associates to an 802.1X network through CoreWLAN's public
/// `associateToEnterpriseNetwork:identity:username:password:error:` entry.
///
/// Identity/certificate association is the same selector with a non-null
/// `SecIdentityRef`; the username/password path is what Other Network's
/// WPA2/WPA3 Enterprise sheet commits when no certificate is selected.
pub fn associate_enterprise(ssid: &str, username: &str, password: &str) -> bool {
    if ssid.is_empty() || username.is_empty() {
        return false;
    }
    unsafe {
        let runtime = match runtime() {
            Some(runtime) => runtime,
            None => return false,
        };
        let pool = (runtime.pool_push)();
        let ok = (|| {
            let class_name = CString::new("CWWiFiClient").ok()?;
            let class = (runtime.get_class)(class_name.as_ptr());
            let client = send_id(&runtime, class, "sharedWiFiClient")?;
            let interface = send_id(&runtime, client, "interface")?;
            let name = ns_string_object(&runtime, ssid)?;
            let mut error = ptr::null_mut();
            let networks = (runtime.msg_id_id_ptr)(
                interface,
                selector(&runtime, "scanForNetworksWithName:error:")?,
                name,
                &mut error,
            );
            if networks.is_null() {
                return None;
            }
            let enumerator = send_id(&runtime, networks, "objectEnumerator")?;
            let network = send_id(&runtime, enumerator, "nextObject")?;
            let user = ns_string_object(&runtime, username)?;
            let secret = ns_string_object(&runtime, password)?;
            let ssid_data = (runtime.msg_id_bytes)(
                (runtime.get_class)(c"NSData".as_ptr()),
                selector(&runtime, "dataWithBytes:length:")?,
                ssid.as_ptr().cast(),
                ssid.len(),
            );
            if !ssid_data.is_null() {
                let _ = (runtime.set_eap_username_password)(1, ssid_data, user, secret);
            }
            let associate = selector(
                &runtime,
                "associateToEnterpriseNetwork:identity:username:password:error:",
            )?;
            error = ptr::null_mut();
            let status = (runtime.msg_associate)(
                interface,
                associate,
                network,
                ptr::null_mut(),
                user,
                secret,
                &mut error,
            );
            Some(status != 0)
        })();
        (runtime.pool_pop)(pool);
        ok.unwrap_or(false)
    }
}
