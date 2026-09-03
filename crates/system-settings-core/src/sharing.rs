//! Instant Hotspot inventory through Sharing's `SFRemoteHotspotSession`.
//!
//! Settings' Personal Hotspots section is Continuity / `SFRemoteHotspotDevice`,
//! not a CoreWLAN BSS. Confirmed by Frida in `Wi-Fi.appex`: live objects named
//! `Susu’s iPhone` while `CWNetwork.isPersonalHotspot` stayed false.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_void};
use std::sync::Mutex;

use crate::wifi::AvailableNetwork;

type Id = *mut c_void;
type Sel = *mut c_void;
type Class = *mut c_void;
type GetClass = unsafe extern "C" fn(*const c_char) -> Class;
type RegisterSel = unsafe extern "C" fn(*const c_char) -> Sel;
type MsgId = unsafe extern "C" fn(Id, Sel) -> Id;
type MsgVoidId = unsafe extern "C" fn(Id, Sel, Id);
type MsgVoid = unsafe extern "C" fn(Id, Sel);
type MsgUSize = unsafe extern "C" fn(Id, Sel) -> usize;
type MsgCString = unsafe extern "C" fn(Id, Sel) -> *const c_char;
type AllocClass = unsafe extern "C" fn(Class, *const c_char, usize) -> Class;
type AddMethod = unsafe extern "C" fn(Class, Sel, *const c_void, *const c_char) -> u8;
type RegisterClass = unsafe extern "C" fn(Class);
type RunLoop = unsafe extern "C" fn(Id, c_double, u8) -> i32;

static FOUND: Mutex<Vec<AvailableNetwork>> = Mutex::new(Vec::new());

struct Runtime {
    get_class: GetClass,
    register_sel: RegisterSel,
    msg_id: MsgId,
    msg_void_id: MsgVoidId,
    msg_void: MsgVoid,
    msg_usize: MsgUSize,
    msg_c_string: MsgCString,
    alloc_class: AllocClass,
    add_method: AddMethod,
    register_class: RegisterClass,
    run_loop: RunLoop,
    default_mode: Id,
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
    let sharing = unsafe {
        libc::dlopen(
            c"/System/Library/PrivateFrameworks/Sharing.framework/Sharing".as_ptr(),
            libc::RTLD_LAZY,
        )
    };
    if sharing.is_null() {
        return None;
    }
    let core = unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation".as_ptr(),
            libc::RTLD_LAZY,
        )
    };
    if core.is_null() {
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
        msg_void_id: unsafe { std::mem::transmute::<Id, MsgVoidId>(msg_send) },
        msg_void: unsafe { std::mem::transmute::<Id, MsgVoid>(msg_send) },
        msg_usize: unsafe { std::mem::transmute::<Id, MsgUSize>(msg_send) },
        msg_c_string: unsafe { std::mem::transmute::<Id, MsgCString>(msg_send) },
        alloc_class: unsafe { symbol(objc, c"objc_allocateClassPair")? },
        add_method: unsafe { symbol(objc, c"class_addMethod")? },
        register_class: unsafe { symbol(objc, c"objc_registerClassPair")? },
        run_loop: unsafe { symbol(core, c"CFRunLoopRunInMode")? },
        default_mode: unsafe { libc::dlsym(core, c"kCFRunLoopDefaultMode".as_ptr()) },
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

unsafe fn ns_string(runtime: &Runtime, object: Id) -> Option<String> {
    let bytes = unsafe { (runtime.msg_c_string)(object, selector(runtime, "UTF8String")?) };
    (!bytes.is_null()).then(|| {
        unsafe { CStr::from_ptr(bytes) }
            .to_string_lossy()
            .into_owned()
    })
}

unsafe fn object_at(runtime: &Runtime, array: Id, index: usize) -> Option<Id> {
    type MsgIdUSize = unsafe extern "C" fn(Id, Sel, usize) -> Id;
    let sel = selector(runtime, "objectAtIndex:")?;
    let send: MsgIdUSize = unsafe { std::mem::transmute_copy(&runtime.msg_id) };
    let value = unsafe { send(array, sel, index) };
    (!value.is_null()).then_some(value)
}

extern "C" fn collect_devices(_this: Id, _cmd: Sel, _session: Id, devices: Id) {
    let Some(runtime) = (unsafe { runtime() }) else {
        return;
    };
    if devices.is_null() {
        return;
    }
    let Some(count_sel) = (unsafe { selector(&runtime, "count") }) else {
        return;
    };
    let count = unsafe { (runtime.msg_usize)(devices, count_sel) };
    let mut found = Vec::new();
    for index in 0..count {
        let Some(device) = (unsafe { object_at(&runtime, devices, index) }) else {
            continue;
        };
        let name = unsafe { send_id(&runtime, device, "deviceName") }
            .and_then(|value| unsafe { ns_string(&runtime, value) })
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let model = unsafe { send_id(&runtime, device, "model") }
            .and_then(|value| unsafe { ns_string(&runtime, value) })
            .unwrap_or_default();
        found.push(AvailableNetwork {
            ssid: name,
            channel: String::new(),
            phy_mode: model,
            security: "Personal Hotspot".into(),
            signal_strength_dbm: None,
            noise_dbm: None,
            personal_hotspot: true,
        });
    }
    if let Ok(mut slot) = FOUND.lock() {
        *slot = found;
    }
}

fn client_class(runtime: &Runtime) -> Option<Class> {
    let name = c"SS2HotspotClient";
    let existing = unsafe { (runtime.get_class)(name.as_ptr()) };
    if !existing.is_null() {
        return Some(existing);
    }
    let super_name = CString::new("NSObject").ok()?;
    let superclass = unsafe { (runtime.get_class)(super_name.as_ptr()) };
    if superclass.is_null() {
        return None;
    }
    let class = unsafe { (runtime.alloc_class)(superclass, name.as_ptr(), 0) };
    if class.is_null() {
        return None;
    }
    let sel = unsafe { selector(runtime, "session:updatedFoundDevices:") }?;
    let types = c"v@:@@";
    if unsafe {
        (runtime.add_method)(
            class,
            sel,
            collect_devices as *const c_void,
            types.as_ptr(),
        )
    } == 0
    {
        return None;
    }
    unsafe { (runtime.register_class)(class) };
    Some(class)
}

/// Nearby Instant Hotspot devices from `sharingd`.
pub fn instant_hotspots() -> Option<Vec<AvailableNetwork>> {
    unsafe {
        let runtime = runtime()?;
        let class_name = CString::new("SFRemoteHotspotSession").ok()?;
        let class = (runtime.get_class)(class_name.as_ptr());
        if class.is_null() {
            return None;
        }
        let alloc = send_id(&runtime, class, "alloc")?;
        let session = send_id(&runtime, alloc, "init")?;
        let client_class = client_class(&runtime)?;
        let client_alloc = send_id(&runtime, client_class, "alloc")?;
        let client = send_id(&runtime, client_alloc, "init")?;
        (runtime.msg_void_id)(session, selector(&runtime, "setDelegate:")?, client);
        (runtime.msg_void)(session, selector(&runtime, "startBrowsing")?);
        let mode = if runtime.default_mode.is_null() {
            return None;
        } else {
            // kCFRunLoopDefaultMode is a CFStringRef* in some SDKs and a
            // CFStringRef in others; both layouts are a pointer we can pass.
            std::ptr::read(runtime.default_mode as *const Id)
        };
        if mode.is_null() {
            return None;
        }
        (runtime.run_loop)(mode, 1.5, 0);
        (runtime.msg_void)(session, selector(&runtime, "stopBrowsing")?);
        FOUND.lock().ok().map(|slot| slot.clone())
    }
}
