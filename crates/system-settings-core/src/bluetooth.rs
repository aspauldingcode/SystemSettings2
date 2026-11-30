//! Bluetooth pane — controller power, paired inventory, and preference stores.
//!
//! Live inventory comes from Apple's `SPBluetoothDataType` front end (the
//! same source Settings' device list is built from). Power writes go through
//! `IOBluetoothPreferenceSetControllerPowerState` via `dlopen`/`dlsym`.
//! See `docs/re/bluetooth.md`.

use std::io::Cursor;
use std::sync::{Mutex, OnceLock};

use crate::{Error, Result};

const BLUETOOTH_PLIST: &str = "/Library/Preferences/com.apple.Bluetooth.plist";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub name: String,
    pub address: String,
    pub connected: bool,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BluetoothStatus {
    pub power: bool,
    pub discoverable: bool,
    pub address: Option<String>,
    pub chipset: Option<String>,
    pub devices: Vec<BluetoothDevice>,
    pub serial_ports: Vec<String>,
    pub auto_seek_keyboard: bool,
    pub auto_seek_pointing: bool,
}

fn profiler_root() -> Result<plist::Dictionary> {
    let stdout = crate::user_store::system_profiler_xml("SPBluetoothDataType")
        .ok_or(Error::Unsupported("system_profiler Bluetooth failed"))?;
    let root = plist::Value::from_reader(Cursor::new(stdout))
        .map_err(|_| Error::Unsupported("invalid Bluetooth profiler plist"))?;
    root.as_array()
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("_items"))
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .cloned()
        .ok_or(Error::Unsupported(
            "system_profiler returned no Bluetooth controller",
        ))
}

fn attrib_on(value: Option<&plist::Value>) -> bool {
    value
        .and_then(plist::Value::as_string)
        .is_some_and(|text| text == "attrib_on")
}

fn collect_devices(
    value: Option<&plist::Value>,
    connected: bool,
    devices: &mut Vec<BluetoothDevice>,
) {
    let Some(plist::Value::Array(rows)) = value else {
        return;
    };
    for row in rows {
        let Some(entry) = row.as_dictionary() else {
            continue;
        };
        for (name, payload) in entry {
            let Some(payload) = payload.as_dictionary() else {
                continue;
            };
            let address = payload
                .get("device_address")
                .and_then(plist::Value::as_string)
                .unwrap_or_default()
                .to_owned();
            if address.is_empty() {
                continue;
            }
            let kind = payload
                .get("device_minorType")
                .or_else(|| payload.get("device_majorType"))
                .and_then(plist::Value::as_string)
                .unwrap_or("unknown")
                .to_owned();
            devices.push(BluetoothDevice {
                name: name.clone(),
                address,
                connected,
                kind,
            });
        }
    }
}

fn bluetooth_plist() -> Option<plist::Dictionary> {
    plist::Value::from_file(BLUETOOTH_PLIST)
        .ok()
        .and_then(|value| value.into_dictionary())
}

fn plist_bool(dictionary: Option<&plist::Dictionary>, key: &str) -> bool {
    dictionary
        .and_then(|value| value.get(key))
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false)
}

unsafe fn iobluetooth_symbol<T: Copy>(name: &std::ffi::CStr) -> Option<T> {
    let handle = libc::dlopen(
        c"/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth".as_ptr(),
        libc::RTLD_LAZY,
    );
    if handle.is_null() {
        return None;
    }
    let symbol = libc::dlsym(handle, name.as_ptr());
    (!symbol.is_null()).then(|| std::mem::transmute_copy(&symbol))
}

fn controller_power_state() -> Option<bool> {
    unsafe {
        type GetPower = unsafe extern "C" fn() -> i32;
        let get: GetPower = iobluetooth_symbol(c"IOBluetoothPreferenceGetControllerPowerState")?;
        Some(get() != 0)
    }
}

fn controller_power_set(on: bool) -> Result<()> {
    unsafe {
        type SetPower = unsafe extern "C" fn(i32);
        let set: SetPower = iobluetooth_symbol(c"IOBluetoothPreferenceSetControllerPowerState")
            .ok_or(Error::Unsupported("IOBluetooth power setter unavailable"))?;
        set(i32::from(on));
    }
    Ok(())
}

fn controller_discoverable_state() -> Option<bool> {
    unsafe {
        type GetDiscoverable = unsafe extern "C" fn() -> i32;
        let get: GetDiscoverable =
            iobluetooth_symbol(c"IOBluetoothPreferenceGetDiscoverableState")?;
        Some(get() != 0)
    }
}

fn controller_discoverable_set(on: bool) -> Result<()> {
    unsafe {
        type SetDiscoverable = unsafe extern "C" fn(i32);
        let set: SetDiscoverable =
            iobluetooth_symbol(c"IOBluetoothPreferenceSetDiscoverableState")
                .ok_or(Error::Unsupported("IOBluetooth discoverable setter unavailable"))?;
        set(i32::from(on));
    }
    Ok(())
}

pub fn get() -> Result<BluetoothStatus> {
    let root = profiler_root()?;
    let controller = root
        .get("controller_properties")
        .and_then(plist::Value::as_dictionary);
    let mut devices = Vec::new();
    collect_devices(root.get("device_connected"), true, &mut devices);
    collect_devices(root.get("device_not_connected"), false, &mut devices);
    devices.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let prefs = bluetooth_plist();
    let serial_ports = prefs
        .as_ref()
        .and_then(|value| value.get("PersistentPorts"))
        .and_then(plist::Value::as_dictionary)
        .map(|ports| {
            ports
                .values()
                .filter_map(|port| {
                    port.as_dictionary()
                        .and_then(|value| value.get("BSDName"))
                        .and_then(plist::Value::as_string)
                        .map(str::to_owned)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(BluetoothStatus {
        power: attrib_on(controller.and_then(|value| value.get("controller_state")))
            .then_some(true)
            .or_else(controller_power_state)
            .unwrap_or(false),
        discoverable: attrib_on(controller.and_then(|value| value.get("controller_discoverable")))
            || controller_discoverable_state().unwrap_or(false),
        address: controller
            .and_then(|value| value.get("controller_address"))
            .and_then(plist::Value::as_string)
            .map(str::to_owned),
        chipset: controller
            .and_then(|value| value.get("controller_chipset"))
            .and_then(plist::Value::as_string)
            .map(str::to_owned),
        devices,
        serial_ports,
        auto_seek_keyboard: plist_bool(prefs.as_ref(), "BluetoothAutoSeekKeyboard"),
        auto_seek_pointing: plist_bool(prefs.as_ref(), "BluetoothAutoSeekPointingDevice"),
    })
}

pub fn power_set(on: bool) -> Result<()> {
    controller_power_set(on)
}

fn device_connection(address: &str, open: bool) -> Result<()> {
    let address = std::ffi::CString::new(address)
        .map_err(|_| Error::Unsupported("Bluetooth address contains NUL"))?;
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        let iobluetooth = libc::dlopen(
            c"/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() || iobluetooth.is_null() {
            return Err(Error::Unsupported("IOBluetooth runtime unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgIdCStr = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *const std::ffi::c_char,
        ) -> *mut libc::c_void;
        type MsgIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgI32 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i32;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null() || register_sel.is_null() || msg_send.is_null() {
            return Err(Error::Unsupported("libobjc symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_id_cstr: MsgIdCStr = std::mem::transmute_copy(&msg_send);
        let msg_id_id: MsgIdId = std::mem::transmute_copy(&msg_send);
        let msg_i32: MsgI32 = std::mem::transmute_copy(&msg_send);
        let nsstring = get_class(c"NSString".as_ptr());
        let device_class = get_class(c"IOBluetoothDevice".as_ptr());
        if nsstring.is_null() || device_class.is_null() {
            return Err(Error::Unsupported("IOBluetoothDevice class unavailable"));
        }
        let value = msg_id_cstr(
            nsstring,
            register_sel(c"stringWithUTF8String:".as_ptr()),
            address.as_ptr(),
        );
        let device = msg_id_id(
            device_class,
            register_sel(c"deviceWithAddressString:".as_ptr()),
            value,
        );
        if device.is_null() {
            return Err(Error::Unsupported("Bluetooth device not found"));
        }
        let selector = if open {
            c"openConnection"
        } else {
            c"closeConnection"
        };
        let status = msg_i32(device, register_sel(selector.as_ptr()));
        if status != 0 {
            return Err(Error::Unsupported("Bluetooth connection action failed"));
        }
    }
    Ok(())
}

pub fn connect(address: &str) -> Result<()> {
    device_connection(address, true)
}

pub fn disconnect(address: &str) -> Result<()> {
    device_connection(address, false)
}

/// OpenRun Pro by Shokz — the host's only daily-driver accessory.
/// Forget must never target this address.
const OPENRUN_ADDRESS: &str = "C0:86:B3:6F:97:7A";

fn normalize_bt_address(address: &str) -> String {
    address.trim().to_ascii_uppercase()
}

/// Forget / unpair. Bluetooth.appex `UnpairAlertModifier` confirm logs
/// `SUCCESS: unpaired from: %s`. Settings' `CBController deleteDevice:`
/// needs an approved App ID (probe: CBError -6773). The callable store
/// from an ldid-signed client is `-[IOBluetoothDevice remove]` (IOReturn).
/// Refuses the host daily-driver accessory.
pub fn forget(address: &str) -> Result<()> {
    let normalized = normalize_bt_address(address);
    if normalized == OPENRUN_ADDRESS {
        return Err(Error::Unsupported(
            "refusing to forget OpenRun Pro by Shokz (daily-driver accessory)",
        ));
    }
    let address =
        std::ffi::CString::new(normalized).map_err(|_| Error::Unsupported("Bluetooth address"))?;
    if address.as_bytes().is_empty() {
        return Err(Error::Unsupported("Bluetooth address is empty"));
    }
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        let iobluetooth = libc::dlopen(
            c"/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() || iobluetooth.is_null() {
            return Err(Error::Unsupported("IOBluetooth runtime unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgIdCStr = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *const std::ffi::c_char,
        ) -> *mut libc::c_void;
        type MsgIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgI32 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i32;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null() || register_sel.is_null() || msg_send.is_null() {
            return Err(Error::Unsupported("libobjc symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_id_cstr: MsgIdCStr = std::mem::transmute_copy(&msg_send);
        let msg_id_id: MsgIdId = std::mem::transmute_copy(&msg_send);
        let msg_i32: MsgI32 = std::mem::transmute_copy(&msg_send);
        let nsstring = get_class(c"NSString".as_ptr());
        let device_class = get_class(c"IOBluetoothDevice".as_ptr());
        if nsstring.is_null() || device_class.is_null() {
            return Err(Error::Unsupported("IOBluetoothDevice class unavailable"));
        }
        let value = msg_id_cstr(
            nsstring,
            register_sel(c"stringWithUTF8String:".as_ptr()),
            address.as_ptr(),
        );
        let device = msg_id_id(
            device_class,
            register_sel(c"deviceWithAddressString:".as_ptr()),
            value,
        );
        if device.is_null() {
            return Err(Error::Unsupported("Bluetooth device not found"));
        }
        let status = msg_i32(device, register_sel(c"remove".as_ptr()));
        if status != 0 {
            return Err(Error::Unsupported("Bluetooth forget/remove failed"));
        }
    }
    Ok(())
}

static NEARBY: Mutex<Vec<BluetoothDevice>> = Mutex::new(Vec::new());

fn objc_nsstring(obj: *mut libc::c_void) -> String {
    if obj.is_null() {
        return String::new();
    }
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgCString =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *const std::ffi::c_char;
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_c_string: MsgCString = std::mem::transmute_copy(&msg_send);
        let bytes = msg_c_string(obj, register_sel(c"UTF8String".as_ptr()));
        if bytes.is_null() {
            String::new()
        } else {
            std::ffi::CStr::from_ptr(bytes)
                .to_string_lossy()
                .into_owned()
        }
    }
}

unsafe extern "C" fn ss2_cb_state(
    _: *mut libc::c_void,
    _: *mut libc::c_void,
    central: *mut libc::c_void,
) {
    let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
    type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
    type MsgI64 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i64;
    type MsgVoidIds = unsafe extern "C" fn(
        *mut libc::c_void,
        *mut libc::c_void,
        *mut libc::c_void,
        *mut libc::c_void,
    );
    let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
    let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
    let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
    let msg_i64: MsgI64 = std::mem::transmute_copy(&msg_send);
    let msg_void_ids: MsgVoidIds = std::mem::transmute_copy(&msg_send);
    // CBManagerStatePoweredOn = 5
    if msg_i64(central, register_sel(c"state".as_ptr())) == 5 {
        msg_void_ids(
            central,
            register_sel(c"scanForPeripheralsWithServices:options:".as_ptr()),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
}

unsafe extern "C" fn ss2_cb_discover(
    _: *mut libc::c_void,
    _: *mut libc::c_void,
    _: *mut libc::c_void,
    peripheral: *mut libc::c_void,
    _: *mut libc::c_void,
    _: *mut libc::c_void,
) {
    let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
    type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
    type MsgId = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
    let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
    let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
    let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
    let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
    let name = objc_nsstring(msg_id(peripheral, register_sel(c"name".as_ptr())));
    let identifier = msg_id(peripheral, register_sel(c"identifier".as_ptr()));
    let address = objc_nsstring(msg_id(identifier, register_sel(c"UUIDString".as_ptr())));
    if address.is_empty() {
        return;
    }
    if let Ok(mut devices) = NEARBY.lock() {
        if devices.iter().any(|device| device.address == address) {
            return;
        }
        devices.push(BluetoothDevice {
            name: if name.is_empty() {
                address.clone()
            } else {
                name
            },
            address,
            connected: false,
            kind: "nearby".into(),
        });
    }
}

unsafe extern "C" fn ss2_inq_found(
    _: *mut libc::c_void,
    _: *mut libc::c_void,
    _: *mut libc::c_void,
    device: *mut libc::c_void,
) {
    let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
    type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
    type MsgId = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
    let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
    let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
    let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
    let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
    let name = objc_nsstring(msg_id(device, register_sel(c"nameOrAddress".as_ptr())));
    let address = objc_nsstring(msg_id(device, register_sel(c"addressString".as_ptr())));
    if address.is_empty() && name.is_empty() {
        return;
    }
    if let Ok(mut devices) = NEARBY.lock() {
        if devices
            .iter()
            .any(|row| row.address == address || row.name == name)
        {
            return;
        }
        devices.push(BluetoothDevice {
            name: if name.is_empty() {
                address.clone()
            } else {
                name
            },
            address,
            connected: false,
            kind: "nearby".into(),
        });
    }
}

fn inquiry_delegate() -> Result<*mut libc::c_void> {
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type AllocPair = unsafe extern "C" fn(
            *mut libc::c_void,
            *const std::ffi::c_char,
            usize,
        ) -> *mut libc::c_void;
        type AddMethod = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
            *const std::ffi::c_char,
        ) -> u8;
        type RegisterClass = unsafe extern "C" fn(*mut libc::c_void);
        type MsgId =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let alloc_pair = libc::dlsym(objc, c"objc_allocateClassPair".as_ptr());
        let add_method = libc::dlsym(objc, c"class_addMethod".as_ptr());
        let register_class = libc::dlsym(objc, c"objc_registerClassPair".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let alloc_pair: AllocPair = std::mem::transmute_copy(&alloc_pair);
        let add_method: AddMethod = std::mem::transmute_copy(&add_method);
        let register_class: RegisterClass = std::mem::transmute_copy(&register_class);
        let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
        static READY: OnceLock<()> = OnceLock::new();
        READY.get_or_init(|| {
            if !get_class(c"SS2InquiryDelegate".as_ptr()).is_null() {
                return;
            }
            let nso = get_class(c"NSObject".as_ptr());
            if nso.is_null() {
                return;
            }
            let cls = alloc_pair(nso, c"SS2InquiryDelegate".as_ptr(), 0);
            if cls.is_null() {
                return;
            }
            let _ = add_method(
                cls,
                register_sel(c"deviceInquiryDeviceFound:device:".as_ptr()),
                ss2_inq_found as *mut libc::c_void,
                c"v@:@@".as_ptr(),
            );
            register_class(cls);
        });
        let cls = get_class(c"SS2InquiryDelegate".as_ptr());
        if cls.is_null() {
            return Err(Error::Unsupported("SS2InquiryDelegate unavailable"));
        }
        let alloc = msg_id(cls, register_sel(c"alloc".as_ptr()));
        let delegate = msg_id(alloc, register_sel(c"init".as_ptr()));
        if delegate.is_null() {
            return Err(Error::Unsupported("inquiry delegate init failed"));
        }
        Ok(delegate)
    }
}

fn cb_scan_delegate() -> Result<*mut libc::c_void> {
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() {
            return Err(Error::Unsupported("libobjc runtime unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type AllocPair = unsafe extern "C" fn(
            *mut libc::c_void,
            *const std::ffi::c_char,
            usize,
        ) -> *mut libc::c_void;
        type AddMethod = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
            *const std::ffi::c_char,
        ) -> u8;
        type RegisterClass = unsafe extern "C" fn(*mut libc::c_void);
        type MsgId =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let alloc_pair = libc::dlsym(objc, c"objc_allocateClassPair".as_ptr());
        let add_method = libc::dlsym(objc, c"class_addMethod".as_ptr());
        let register_class = libc::dlsym(objc, c"objc_registerClassPair".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null()
            || register_sel.is_null()
            || alloc_pair.is_null()
            || add_method.is_null()
            || register_class.is_null()
            || msg_send.is_null()
        {
            return Err(Error::Unsupported("libobjc class-pair symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let alloc_pair: AllocPair = std::mem::transmute_copy(&alloc_pair);
        let add_method: AddMethod = std::mem::transmute_copy(&add_method);
        let register_class: RegisterClass = std::mem::transmute_copy(&register_class);
        let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
        static READY: OnceLock<()> = OnceLock::new();
        READY.get_or_init(|| {
            if !get_class(c"SS2CbScanDelegate".as_ptr()).is_null() {
                return;
            }
            let nso = get_class(c"NSObject".as_ptr());
            if nso.is_null() {
                return;
            }
            let cls = alloc_pair(nso, c"SS2CbScanDelegate".as_ptr(), 0);
            if cls.is_null() {
                return;
            }
            let _ = add_method(
                cls,
                register_sel(c"centralManagerDidUpdateState:".as_ptr()),
                ss2_cb_state as *mut libc::c_void,
                c"v@:@".as_ptr(),
            );
            let _ = add_method(
                cls,
                register_sel(
                    c"centralManager:didDiscoverPeripheral:advertisementData:RSSI:".as_ptr(),
                ),
                ss2_cb_discover as *mut libc::c_void,
                c"v@:@@@@".as_ptr(),
            );
            register_class(cls);
        });
        let cls = get_class(c"SS2CbScanDelegate".as_ptr());
        if cls.is_null() {
            return Err(Error::Unsupported("SS2CbScanDelegate unavailable"));
        }
        let alloc = msg_id(cls, register_sel(c"alloc".as_ptr()));
        let delegate = msg_id(alloc, register_sel(c"init".as_ptr()));
        if delegate.is_null() {
            return Err(Error::Unsupported(
                "CoreBluetooth scan delegate init failed",
            ));
        }
        Ok(delegate)
    }
}

/// Classic inquiry used when CoreBluetooth is TCC-unauthorized.
/// Settings Nearby is CBInquiry plus this same IOBluetooth found-device list.
fn inquiry_nearby() -> Result<Vec<BluetoothDevice>> {
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        let iobluetooth = libc::dlopen(
            c"/System/Library/Frameworks/IOBluetooth.framework/IOBluetooth".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() || iobluetooth.is_null() {
            return Err(Error::Unsupported("IOBluetooth inquiry unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgId =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
        type MsgIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgI32 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i32;
        type MsgI64 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i64;
        type MsgIdI64 =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void, i64) -> *mut libc::c_void;
        type MsgIdF64 =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void, f64) -> *mut libc::c_void;
        type Utf8 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *const i8;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null() || register_sel.is_null() || msg_send.is_null() {
            return Err(Error::Unsupported("libobjc symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
        let msg_id_id: MsgIdId = std::mem::transmute_copy(&msg_send);
        let msg_i32: MsgI32 = std::mem::transmute_copy(&msg_send);
        let msg_i64: MsgI64 = std::mem::transmute_copy(&msg_send);
        let msg_id_i64: MsgIdI64 = std::mem::transmute_copy(&msg_send);
        let msg_id_f64: MsgIdF64 = std::mem::transmute_copy(&msg_send);
        let utf8: Utf8 = std::mem::transmute_copy(&msg_send);
        let inquiry_class = get_class(c"IOBluetoothDeviceInquiry".as_ptr());
        if inquiry_class.is_null() {
            return Err(Error::Unsupported("IOBluetoothDeviceInquiry unavailable"));
        }
        let delegate = inquiry_delegate()?;
        let inquiry = msg_id_id(
            inquiry_class,
            register_sel(c"inquiryWithDelegate:".as_ptr()),
            delegate,
        );
        if inquiry.is_null() {
            return Err(Error::Unsupported("inquiryWithDelegate failed"));
        }
        let _ = msg_id_i64(
            inquiry,
            register_sel(c"setUpdateNewDeviceNames:".as_ptr()),
            1,
        );
        let started = msg_i32(inquiry, register_sel(c"start".as_ptr()));
        if started != 0 {
            return Ok(Vec::new());
        }
        let nsdate = get_class(c"NSDate".as_ptr());
        let nsrunloop = get_class(c"NSRunLoop".as_ptr());
        let until = msg_id_f64(
            nsdate,
            register_sel(c"dateWithTimeIntervalSinceNow:".as_ptr()),
            8.0,
        );
        let loop_obj = msg_id(nsrunloop, register_sel(c"currentRunLoop".as_ptr()));
        let _ = msg_id_id(loop_obj, register_sel(c"runUntilDate:".as_ptr()), until);
        let found = msg_id(inquiry, register_sel(c"foundDevices".as_ptr()));
        let _ = msg_i32(inquiry, register_sel(c"stop".as_ptr()));
        if found.is_null() {
            return Ok(NEARBY.lock().map(|d| d.clone()).unwrap_or_default());
        }
        let count = msg_i64(found, register_sel(c"count".as_ptr()));
        let mut devices = Vec::new();
        type MsgIdAt =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void, i64) -> *mut libc::c_void;
        let msg_id_at: MsgIdAt = std::mem::transmute_copy(&msg_send);
        for index in 0..count {
            let device = msg_id_at(found, register_sel(c"objectAtIndex:".as_ptr()), index);
            if device.is_null() {
                continue;
            }
            let name_obj = msg_id(device, register_sel(c"nameOrAddress".as_ptr()));
            let addr_obj = msg_id(device, register_sel(c"addressString".as_ptr()));
            let name = if name_obj.is_null() {
                String::new()
            } else {
                let ptr = utf8(name_obj, register_sel(c"UTF8String".as_ptr()));
                if ptr.is_null() {
                    String::new()
                } else {
                    std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
                }
            };
            let address = if addr_obj.is_null() {
                String::new()
            } else {
                let ptr = utf8(addr_obj, register_sel(c"UTF8String".as_ptr()));
                if ptr.is_null() {
                    String::new()
                } else {
                    std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
                }
            };
            if name.is_empty() && address.is_empty() {
                continue;
            }
            devices.push(BluetoothDevice {
                name,
                address,
                connected: false,
                kind: "nearby".into(),
            });
        }
        Ok(devices)
    }
}

/// Nearby devices from CoreBluetooth `CBCentralManager` scan.
///
/// Bluetooth.appex drives Nearby via `controller.inquiryStateChangedHandler`
/// and `_nearbyDevices` (CBInquiry). Classic `IOBluetoothDeviceInquiry` is
/// the fallback when this process is TCC-unauthorized for CoreBluetooth.
pub fn nearby_devices() -> Result<Vec<BluetoothDevice>> {
    if let Ok(mut devices) = NEARBY.lock() {
        devices.clear();
    }
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        let corebluetooth = libc::dlopen(
            c"/System/Library/Frameworks/CoreBluetooth.framework/CoreBluetooth".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() || corebluetooth.is_null() {
            return Err(Error::Unsupported("CoreBluetooth runtime unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgId =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
        type MsgIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgIdIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgI64 = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> i64;
        type MsgIdF64 =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void, f64) -> *mut libc::c_void;
        type MsgVoid = unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void);
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null() || register_sel.is_null() || msg_send.is_null() {
            return Err(Error::Unsupported("libobjc symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
        let msg_id_id: MsgIdId = std::mem::transmute_copy(&msg_send);
        let msg_id_id_id: MsgIdIdId = std::mem::transmute_copy(&msg_send);
        let msg_i64: MsgI64 = std::mem::transmute_copy(&msg_send);
        let msg_id_f64: MsgIdF64 = std::mem::transmute_copy(&msg_send);
        let msg_void: MsgVoid = std::mem::transmute_copy(&msg_send);
        let manager_class = get_class(c"CBCentralManager".as_ptr());
        if manager_class.is_null() {
            return Err(Error::Unsupported("CBCentralManager unavailable"));
        }
        let delegate = cb_scan_delegate()?;
        let alloc = msg_id(manager_class, register_sel(c"alloc".as_ptr()));
        let manager = msg_id_id_id(
            alloc,
            register_sel(c"initWithDelegate:queue:".as_ptr()),
            delegate,
            std::ptr::null_mut(),
        );
        if manager.is_null() {
            return Err(Error::Unsupported("CBCentralManager init failed"));
        }
        let nsdate = get_class(c"NSDate".as_ptr());
        let nsrunloop = get_class(c"NSRunLoop".as_ptr());
        let until = msg_id_f64(
            nsdate,
            register_sel(c"dateWithTimeIntervalSinceNow:".as_ptr()),
            6.0,
        );
        let loop_obj = msg_id(nsrunloop, register_sel(c"currentRunLoop".as_ptr()));
        let _ = msg_id_id(loop_obj, register_sel(c"runUntilDate:".as_ptr()), until);
        let state = msg_i64(manager, register_sel(c"state".as_ptr()));
        msg_void(manager, register_sel(c"stopScan".as_ptr()));
        if state == 3 {
            // CB needs a real tccd csreq grant. Settings' Nearby also
            // enumerates Classic inquiry; use that store when TCC blocks CB.
            return inquiry_nearby();
        }
        if state == 4 {
            return Err(Error::Unsupported("CoreBluetooth powered off"));
        }
        if state != 5 {
            return Err(Error::Unsupported("CoreBluetooth not powered on"));
        }
        Ok(NEARBY
            .lock()
            .map(|devices| devices.clone())
            .unwrap_or_default())
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "power" => power_set(next == "on"),
        "discoverable" => match next {
            "on" => controller_discoverable_set(true),
            "off" => controller_discoverable_set(false),
            _ => Err(Error::Unsupported("on/off")),
        },
        "connect" => connect(next),
        "disconnect" => disconnect(next),
        "forget" => forget(next),
        key if key.starts_with("device:") => match next {
            "on" => connect(&key["device:".len()..]),
            "off" => disconnect(&key["device:".len()..]),
            _ => Err(Error::Unsupported("on/off")),
        },
        _ => Err(Error::Unsupported("bluetooth field")),
    }
}

#[cfg(test)]
mod tests {
    use super::{attrib_on, collect_devices, forget, BluetoothDevice};

    #[test]
    fn forget_refuses_openrun_daily_driver() {
        let err = forget("c0:86:b3:6f:97:7a").unwrap_err();
        assert!(
            format!("{err}").contains("OpenRun"),
            "forget must refuse the daily-driver accessory"
        );
    }

    #[test]
    fn attrib_on_matches_profiler_strings() {
        assert!(attrib_on(Some(&plist::Value::String("attrib_on".into()))));
        assert!(!attrib_on(Some(&plist::Value::String("attrib_off".into()))));
    }

    #[test]
    fn collects_named_device_rows() {
        let mut row = plist::Dictionary::new();
        let mut payload = plist::Dictionary::new();
        payload.insert(
            "device_address".into(),
            plist::Value::String("aa:bb:cc:dd:ee:ff".into()),
        );
        payload.insert(
            "device_minorType".into(),
            plist::Value::String("Headphones".into()),
        );
        row.insert("OpenRun".into(), plist::Value::Dictionary(payload));
        let mut devices = Vec::new();
        collect_devices(
            Some(&plist::Value::Array(vec![plist::Value::Dictionary(row)])),
            false,
            &mut devices,
        );
        assert_eq!(
            devices,
            vec![BluetoothDevice {
                name: "OpenRun".into(),
                address: "aa:bb:cc:dd:ee:ff".into(),
                connected: false,
                kind: "Headphones".into(),
            }]
        );
    }
}
