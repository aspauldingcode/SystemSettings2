//! CFPreferences against NSGlobalDomain (`kCFPreferencesAnyApplication`).
//! Always `SetValue` + `Synchronize` (CurrentUser / AnyHost) so cfprefsd sees
//! the write before this process exits — `SetAppValue`/`AppSynchronize` alone
//! can stay process-local until quit on AppKit hosts.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::ptr;

use crate::{Error, Result};

type CFTypeRef = *const c_void;
type CFStringRef = CFTypeRef;
type CFAllocatorRef = CFTypeRef;
type Boolean = u8;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT32_TYPE: i32 = 3;
const K_CF_NUMBER_SINT64_TYPE: i32 = 4;
const K_CF_NUMBER_FLOAT32_TYPE: i32 = 5;
const K_CF_NUMBER_FLOAT64_TYPE: i32 = 6;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFPreferencesAnyApplication: CFStringRef;
    static kCFPreferencesCurrentUser: CFStringRef;
    static kCFPreferencesAnyHost: CFStringRef;
    static kCFPreferencesCurrentHost: CFStringRef;
    static kCFBooleanTrue: CFTypeRef;
    static kCFBooleanFalse: CFTypeRef;

    fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFBooleanGetValue(boolean: CFTypeRef) -> Boolean;
    fn CFNumberGetValue(number: CFTypeRef, the_type: i32, value_ptr: *mut c_void) -> Boolean;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> Boolean;
    fn CFNumberCreate(
        allocator: CFAllocatorRef,
        the_type: i32,
        value_ptr: *const c_void,
    ) -> CFTypeRef;
    fn CFPreferencesCopyValue(
        key: CFStringRef,
        application_id: CFStringRef,
        user_name: CFStringRef,
        host_name: CFStringRef,
    ) -> CFTypeRef;
    fn CFPreferencesSetValue(
        key: CFStringRef,
        value: CFTypeRef,
        application_id: CFStringRef,
        user_name: CFStringRef,
        host_name: CFStringRef,
    );
    fn CFPreferencesSynchronize(
        application_id: CFStringRef,
        user_name: CFStringRef,
        host_name: CFStringRef,
    ) -> Boolean;
    fn CFPreferencesAppValueIsForced(
        key: CFStringRef,
        application_id: CFStringRef,
    ) -> Boolean;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(the_dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn CFDictionaryCreate(
        allocator: CFAllocatorRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: isize,
        key_call_backs: *const c_void,
        value_call_backs: *const c_void,
    ) -> CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFDataCreate(allocator: CFAllocatorRef, bytes: *const u8, length: isize) -> CFTypeRef;
    fn CFDataGetBytePtr(the_data: CFTypeRef) -> *const u8;
    fn CFDataGetLength(the_data: CFTypeRef) -> isize;
    fn CFPropertyListCreateWithData(
        allocator: CFAllocatorRef,
        data: CFTypeRef,
        options: usize,
        format: *mut usize,
        error: *mut CFTypeRef,
    ) -> CFTypeRef;
    fn CFPropertyListCreateData(
        allocator: CFAllocatorRef,
        property_list: CFTypeRef,
        format: usize,
        options: usize,
        error: *mut CFTypeRef,
    ) -> CFTypeRef;
}

struct CfString(CFStringRef);

impl CfString {
    fn new(s: &str) -> Result<Self> {
        let c = CString::new(s).map_err(|_| Error::Prefs("key contains NUL"))?;
        let r = unsafe {
            CFStringCreateWithCString(ptr::null(), c.as_ptr(), K_CF_STRING_ENCODING_UTF8)
        };
        if r.is_null() {
            return Err(Error::Prefs("CFStringCreateWithCString failed"));
        }
        Ok(Self(r))
    }
}

impl Drop for CfString {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

fn sync_global() -> Result<()> {
    unsafe {
        if CFPreferencesSynchronize(
            kCFPreferencesAnyApplication,
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        ) == 0
        {
            return Err(Error::Prefs("CFPreferencesSynchronize global failed"));
        }
    }
    Ok(())
}

fn set_global(key: CFStringRef, value: CFTypeRef) {
    unsafe {
        CFPreferencesSetValue(
            key,
            value,
            kCFPreferencesAnyApplication,
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
    }
}

fn copy_global(key: CFStringRef) -> CFTypeRef {
    unsafe {
        CFPreferencesCopyValue(
            key,
            kCFPreferencesAnyApplication,
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        )
    }
}

pub fn get_string(key: &str) -> Result<Option<String>> {
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = if CFGetTypeID(v) == CFStringGetTypeID() {
            let mut buf = [0i8; 512];
            if CFStringGetCString(
                v,
                buf.as_mut_ptr(),
                buf.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
            ) != 0
            {
                Ok(Some(
                    CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned(),
                ))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        };
        CFRelease(v);
        out
    }
}

pub fn get_bool(key: &str) -> Result<Option<bool>> {
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = if CFGetTypeID(v) == CFBooleanGetTypeID() {
            Ok(Some(CFBooleanGetValue(v) != 0))
        } else if CFGetTypeID(v) == CFNumberGetTypeID() {
            let mut n: i32 = 0;
            if CFNumberGetValue(
                v,
                K_CF_NUMBER_SINT32_TYPE,
                &mut n as *mut i32 as *mut c_void,
            ) != 0
            {
                Ok(Some(n != 0))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        };
        CFRelease(v);
        out
    }
}

pub fn get_i32(key: &str) -> Result<Option<i32>> {
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = if CFGetTypeID(v) == CFNumberGetTypeID() {
            let mut n: i64 = 0;
            if CFNumberGetValue(
                v,
                K_CF_NUMBER_SINT64_TYPE,
                &mut n as *mut i64 as *mut c_void,
            ) != 0
            {
                Ok(Some(n as i32))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        };
        CFRelease(v);
        out
    }
}

pub fn set_string(key: &str, value: &str) -> Result<()> {
    let key = CfString::new(key)?;
    let value = CfString::new(value)?;
    set_global(key.0, value.0);
    sync_global()
}

pub fn set_bool(key: &str, value: bool) -> Result<()> {
    let key = CfString::new(key)?;
    unsafe {
        let v = if value {
            kCFBooleanTrue
        } else {
            kCFBooleanFalse
        };
        set_global(key.0, v);
    }
    sync_global()
}

pub fn set_i32(key: &str, value: i32) -> Result<()> {
    let key = CfString::new(key)?;
    unsafe {
        let n = value;
        let num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            &n as *const i32 as *const c_void,
        );
        if num.is_null() {
            return Err(Error::Prefs("CFNumberCreate failed"));
        }
        set_global(key.0, num);
        CFRelease(num);
    }
    sync_global()
}

/// One integer field inside a global dictionary (`AppleFirstWeekday.gregorian`).
pub fn get_dict_i32(key: &str, field: &str) -> Result<Option<i32>> {
    let key = CfString::new(key)?;
    let field = CfString::new(field)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        if CFGetTypeID(v) != CFDictionaryGetTypeID() {
            CFRelease(v);
            return Ok(None);
        }
        let inner = CFDictionaryGetValue(v, field.0);
        let out = if inner.is_null() || CFGetTypeID(inner) != CFNumberGetTypeID() {
            None
        } else {
            let mut n: i32 = 0;
            if CFNumberGetValue(
                inner,
                K_CF_NUMBER_SINT32_TYPE,
                &mut n as *mut i32 as *mut c_void,
            ) != 0
            {
                Some(n)
            } else {
                None
            }
        };
        CFRelease(v);
        Ok(out)
    }
}

pub fn set_dict_i32(key: &str, field: &str, value: i32) -> Result<()> {
    let key = CfString::new(key)?;
    let field = CfString::new(field)?;
    unsafe {
        let num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            &value as *const i32 as *const c_void,
        );
        if num.is_null() {
            return Err(Error::Prefs("CFNumberCreate failed"));
        }
        let keys = [field.0];
        let values = [num];
        let dict = CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        CFRelease(num);
        if dict.is_null() {
            return Err(Error::Prefs("CFDictionaryCreate failed"));
        }
        set_global(key.0, dict);
        CFRelease(dict);
    }
    sync_global()
}

/// String field inside a global dictionary (`AppleICUDateFormatStrings.1`).
pub fn get_dict_string(key: &str, field: &str) -> Result<Option<String>> {
    let key = CfString::new(key)?;
    let field = CfString::new(field)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        if CFGetTypeID(v) != CFDictionaryGetTypeID() {
            CFRelease(v);
            return Ok(None);
        }
        let inner = CFDictionaryGetValue(v, field.0);
        let out = if inner.is_null() || CFGetTypeID(inner) != CFStringGetTypeID() {
            None
        } else {
            let mut buf = [0i8; 512];
            if CFStringGetCString(
                inner,
                buf.as_mut_ptr(),
                buf.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
            ) != 0
            {
                Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
            } else {
                None
            }
        };
        CFRelease(v);
        Ok(out)
    }
}

/// Replace a global string dictionary (`AppleICUDateFormatStrings`).
pub fn set_dict_strings(key: &str, pairs: &[(&str, &str)]) -> Result<()> {
    let key = CfString::new(key)?;
    let fields: Result<Vec<CfString>> = pairs.iter().map(|(k, _)| CfString::new(k)).collect();
    let fields = fields?;
    let values: Result<Vec<CfString>> = pairs.iter().map(|(_, v)| CfString::new(v)).collect();
    let values = values?;
    unsafe {
        let keys: Vec<CFTypeRef> = fields.iter().map(|s| s.0).collect();
        let vals: Vec<CFTypeRef> = values.iter().map(|s| s.0).collect();
        let dict = CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            vals.as_ptr(),
            pairs.len() as isize,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        if dict.is_null() {
            return Err(Error::Prefs("CFDictionaryCreate failed"));
        }
        set_global(key.0, dict);
        CFRelease(dict);
    }
    sync_global()
}

pub fn get_f32(key: &str) -> Result<Option<f32>> {
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_global(key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = if CFGetTypeID(v) == CFNumberGetTypeID() {
            let mut n = 0.0_f64;
            if CFNumberGetValue(
                v,
                K_CF_NUMBER_FLOAT64_TYPE,
                &mut n as *mut f64 as *mut c_void,
            ) != 0
            {
                Ok(Some(n as f32))
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        };
        CFRelease(v);
        out
    }
}

pub fn set_f32(key: &str, value: f32) -> Result<()> {
    let key = CfString::new(key)?;
    unsafe {
        let n = value;
        let num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_FLOAT32_TYPE,
            &n as *const f32 as *const c_void,
        );
        if num.is_null() {
            return Err(Error::Prefs("CFNumberCreate failed"));
        }
        set_global(key.0, num);
        CFRelease(num);
    }
    sync_global()
}

fn number_as_i32(v: CFTypeRef) -> Option<i32> {
    unsafe {
        if CFGetTypeID(v) != CFNumberGetTypeID() {
            return None;
        }
        let mut n: i64 = 0;
        if CFNumberGetValue(
            v,
            K_CF_NUMBER_SINT64_TYPE,
            &mut n as *mut i64 as *mut c_void,
        ) != 0
        {
            Some(n as i32)
        } else {
            None
        }
    }
}

/// `CFPreferences` current-user + current-host (ByHost). Screen Saver `idleTime`.
pub fn get_i32_app_current_host(app: &str, key: &str) -> Result<Option<i32>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = CFPreferencesCopyValue(
            key.0,
            app.0,
            kCFPreferencesCurrentUser,
            kCFPreferencesCurrentHost,
        );
        if v.is_null() {
            return Ok(None);
        }
        let out = number_as_i32(v);
        CFRelease(v);
        Ok(out)
    }
}

pub fn get_bool_app_current_host(app: &str, key: &str) -> Result<Option<bool>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = CFPreferencesCopyValue(
            key.0,
            app.0,
            kCFPreferencesCurrentUser,
            kCFPreferencesCurrentHost,
        );
        if v.is_null() {
            return Ok(None);
        }
        let out = value_as_bool(v);
        CFRelease(v);
        Ok(out)
    }
}

pub fn set_bool_app_current_host(app: &str, key: &str, value: bool) -> Result<()> {
    unsafe {
        let v = if value {
            kCFBooleanTrue
        } else {
            kCFBooleanFalse
        };
        let app = CfString::new(app)?;
        let key = CfString::new(key)?;
        CFPreferencesSetValue(
            key.0,
            v,
            app.0,
            kCFPreferencesCurrentUser,
            kCFPreferencesCurrentHost,
        );
        if CFPreferencesSynchronize(app.0, kCFPreferencesCurrentUser, kCFPreferencesCurrentHost)
            == 0
        {
            return Err(Error::Prefs("CFPreferencesSynchronize current-host failed"));
        }
    }
    Ok(())
}

pub fn set_i32_app_current_host(app: &str, key: &str, value: i32) -> Result<()> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let n = value;
        let num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            &n as *const i32 as *const c_void,
        );
        if num.is_null() {
            return Err(Error::Prefs("CFNumberCreate failed"));
        }
        CFPreferencesSetValue(
            key.0,
            num,
            app.0,
            kCFPreferencesCurrentUser,
            kCFPreferencesCurrentHost,
        );
        CFRelease(num);
        if CFPreferencesSynchronize(app.0, kCFPreferencesCurrentUser, kCFPreferencesCurrentHost)
            == 0
        {
            return Err(Error::Prefs("CFPreferencesSynchronize current-host failed"));
        }
    }
    Ok(())
}

fn set_app_value(app: &str, key: &str, value: CFTypeRef) -> Result<()> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        CFPreferencesSetValue(
            key.0,
            value,
            app.0,
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
        if CFPreferencesSynchronize(app.0, kCFPreferencesCurrentUser, kCFPreferencesAnyHost) == 0 {
            return Err(Error::Prefs("CFPreferencesSynchronize app failed"));
        }
    }
    Ok(())
}

pub fn set_bool_app(app: &str, key: &str, value: bool) -> Result<()> {
    unsafe {
        set_app_value(
            app,
            key,
            if value {
                kCFBooleanTrue
            } else {
                kCFBooleanFalse
            },
        )
    }
}

fn copy_app(app: CFStringRef, key: CFStringRef) -> CFTypeRef {
    unsafe { CFPreferencesCopyValue(key, app, kCFPreferencesCurrentUser, kCFPreferencesAnyHost) }
}

fn value_as_bool(v: CFTypeRef) -> Option<bool> {
    unsafe {
        if CFGetTypeID(v) == CFBooleanGetTypeID() {
            Some(CFBooleanGetValue(v) != 0)
        } else if CFGetTypeID(v) == CFNumberGetTypeID() {
            let mut n: i32 = 0;
            if CFNumberGetValue(
                v,
                K_CF_NUMBER_SINT32_TYPE,
                &mut n as *mut i32 as *mut c_void,
            ) != 0
            {
                Some(n != 0)
            } else {
                None
            }
        } else {
            None
        }
    }
}

/// App-domain read. Settings stores many flags as 0/1 integers.
/// `true` when a configuration profile forces this app-domain key.
///
/// This is the same `CFPreferencesAppValueIsForced` call the Settings appex
/// uses to show "This setting has been configured by a profile"; mere presence
/// of a value is not proof that the user is locked out.
pub fn app_value_is_forced(app: &str, key: &str) -> Result<bool> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe { Ok(CFPreferencesAppValueIsForced(key.0, app.0) != 0) }
}

pub fn get_bool_app(app: &str, key: &str) -> Result<Option<bool>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_app(app.0, key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = value_as_bool(v);
        CFRelease(v);
        Ok(out)
    }
}

pub fn get_i32_app(app: &str, key: &str) -> Result<Option<i32>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_app(app.0, key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = number_as_i32(v);
        CFRelease(v);
        Ok(out)
    }
}

pub fn get_string_app(app: &str, key: &str) -> Result<Option<String>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_app(app.0, key.0);
        if v.is_null() {
            return Ok(None);
        }
        let out = if CFGetTypeID(v) == CFStringGetTypeID() {
            let mut buf = [0i8; 512];
            if CFStringGetCString(
                v,
                buf.as_mut_ptr(),
                buf.len() as isize,
                K_CF_STRING_ENCODING_UTF8,
            ) != 0
            {
                Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
            } else {
                None
            }
        } else {
            None
        };
        CFRelease(v);
        Ok(out)
    }
}

pub fn set_string_app(app: &str, key: &str, value: &str) -> Result<()> {
    let value = CfString::new(value)?;
    set_app_value(app, key, value.0)
}

pub fn set_i32_app(app: &str, key: &str, value: i32) -> Result<()> {
    unsafe {
        let n = value;
        let num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            &n as *const i32 as *const c_void,
        );
        if num.is_null() {
            return Err(Error::Prefs("CFNumberCreate failed"));
        }
        let out = set_app_value(app, key, num);
        CFRelease(num);
        out
    }
}

/// Remove a global key (Settings Light appearance deletes `AppleInterfaceStyle`).
pub fn remove(key: &str) -> Result<()> {
    let key = CfString::new(key)?;
    set_global(key.0, ptr::null());
    sync_global()
}

const CF_PROPERTY_LIST_XML: usize = 100;

/// App-domain plist value via cfprefsd (not a raw file write).
pub fn get_app_plist(app: &str, key: &str) -> Result<Option<plist::Value>> {
    let app = CfString::new(app)?;
    let key = CfString::new(key)?;
    unsafe {
        let v = copy_app(app.0, key.0);
        if v.is_null() {
            return Ok(None);
        }
        let data = CFPropertyListCreateData(ptr::null(), v, CF_PROPERTY_LIST_XML, 0, ptr::null_mut());
        CFRelease(v);
        if data.is_null() {
            return Err(Error::Prefs("CFPropertyListCreateData failed"));
        }
        let ptr = CFDataGetBytePtr(data);
        let len = CFDataGetLength(data) as usize;
        let bytes = std::slice::from_raw_parts(ptr, len).to_vec();
        CFRelease(data);
        plist::Value::from_reader_xml(bytes.as_slice())
            .map(Some)
            .map_err(|e| Error::Plist(e.to_string()))
    }
}

pub fn set_app_plist(app: &str, key: &str, value: &plist::Value) -> Result<()> {
    let mut xml = Vec::new();
    value
        .to_writer_xml(&mut xml)
        .map_err(|e| Error::Plist(e.to_string()))?;
    unsafe {
        let data = CFDataCreate(ptr::null(), xml.as_ptr(), xml.len() as isize);
        if data.is_null() {
            return Err(Error::Prefs("CFDataCreate failed"));
        }
        let plist = CFPropertyListCreateWithData(ptr::null(), data, 0, ptr::null_mut(), ptr::null_mut());
        CFRelease(data);
        if plist.is_null() {
            return Err(Error::Prefs("CFPropertyListCreateWithData failed"));
        }
        let out = set_app_value(app, key, plist);
        CFRelease(plist);
        out
    }
}
