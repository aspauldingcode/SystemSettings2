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
