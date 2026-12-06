//! AutoFill & Passwords — Safari container AutoFill prefs + verification-code delete.
//!
//! Live trap Golden Gate 27.2.1 (2026-12-06):
//! - AutoFill Passwords and Passkeys → Safari container `AutoFillPasswords`
//!   (master OFF also clears `AutoFillFromiCloudKeychain`)
//! - AutoFill from → Passwords → `AutoFillFromiCloudKeychain`
//! - Delete After Use → `com.apple.onetimepasscodes` + `com.apple.MobileSMS`
//!   `DeleteVerificationCodes`
//! - Set Up Codes In → LaunchServices default handler for `otpauth` /
//!   `apple-otpauth` / `otpauth-migration` (host: `com.apple.Passwords` only)
//!
//! Safari Settings reads the **container** plist. Do **not** rewrite that file
//! with the `plist` crate (XML date precision truncates/corrupts; full rewrite
//! wipes sibling keys). Mutate one key via `/usr/bin/defaults write <path>`.
//!
//! See `docs/re/passwords.md`.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;

use crate::{prefs, Error, Result};

type CFTypeRef = *const c_void;
type CFStringRef = CFTypeRef;
type CFArrayRef = CFTypeRef;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: CFTypeRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFArrayGetCount(the_array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: isize) -> CFTypeRef;
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn LSCopyDefaultHandlerForURLScheme(scheme: CFStringRef) -> CFStringRef;
    fn LSCopyAllHandlersForURLScheme(scheme: CFStringRef) -> CFArrayRef;
    fn LSSetDefaultHandlerForURLScheme(scheme: CFStringRef, handler: CFStringRef) -> i32;
}

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

const AUTOFILL_PASSWORDS: &str = "AutoFillPasswords";
const AUTOFILL_FROM_ICLOUD: &str = "AutoFillFromiCloudKeychain";

const OTP: &str = "com.apple.onetimepasscodes";
const MOBILE_SMS: &str = "com.apple.MobileSMS";
const DELETE_CODES: &str = "DeleteVerificationCodes";

/// Public token ↔ bundle id for Set Up Codes In (`otpauth` handler).
pub const SET_UP_CODES_IN: &[(&str, &str)] = &[("passwords", "com.apple.Passwords")];

const OTP_SCHEMES: &[&str] = &["otpauth", "apple-otpauth", "otpauth-migration"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordsStatus {
    /// AutoFill Passwords and Passkeys master toggle.
    pub autofill_passwords_passkeys: bool,
    /// AutoFill from — Passwords provider row.
    pub autofill_from_passwords: bool,
    /// Delete After Use (verification codes in Messages/Mail).
    pub delete_after_use: bool,
    /// Set Up Codes In popup — host shows Passwords only so far.
    pub set_up_codes_in: String,
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn on_off(v: bool) -> &'static str {
    if v {
        "on"
    } else {
        "off"
    }
}

fn safari_container_plist() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unresolved"))?;
    Ok(PathBuf::from(home).join(
        "Library/Containers/com.apple.Safari/Data/Library/Preferences/com.apple.Safari.plist",
    ))
}

fn read_safari_bool(key: &str) -> bool {
    let Ok(path) = safari_container_plist() else {
        return false;
    };
    plist::Value::from_file(&path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .and_then(|dict| dict.get(key).and_then(plist::Value::as_boolean))
        .unwrap_or(false)
}

/// Single-key mutate via `defaults write <plist-path>`. Never rewrite the file.
fn defaults_write_bool(path: &Path, key: &str, value: bool) -> Result<()> {
    let path = path
        .to_str()
        .ok_or(Error::Prefs("Safari container path not UTF-8"))?;
    let status = Command::new("/usr/bin/defaults")
        .args([
            "write",
            path,
            key,
            "-bool",
            if value { "true" } else { "false" },
        ])
        .status()
        .map_err(|_| Error::Prefs("defaults write spawn failed"))?;
    if !status.success() {
        return Err(Error::Prefs("defaults write non-zero"));
    }
    Ok(())
}

fn write_safari_bools(pairs: &[(&str, bool)]) -> Result<()> {
    let path = safari_container_plist()?;
    for (key, value) in pairs {
        defaults_write_bool(&path, key, *value)?;
    }
    Ok(())
}

fn delete_after_use() -> bool {
    prefs::get_bool_app(OTP, DELETE_CODES)
        .ok()
        .flatten()
        .or_else(|| prefs::get_bool_app(MOBILE_SMS, DELETE_CODES).ok().flatten())
        .unwrap_or(false)
}

fn cf_string(s: &str) -> Result<CFStringRef> {
    let c = CString::new(s).map_err(|_| Error::Prefs("CFString nul"))?;
    let r = unsafe {
        CFStringCreateWithCString(ptr::null(), c.as_ptr(), K_CF_STRING_ENCODING_UTF8)
    };
    if r.is_null() {
        return Err(Error::Prefs("CFStringCreate failed"));
    }
    Ok(r)
}

fn cf_string_to_rust(s: CFStringRef) -> String {
    if s.is_null() {
        return String::new();
    }
    let mut buf = [0i8; 512];
    let ok = unsafe {
        CFStringGetCString(
            s,
            buf.as_mut_ptr(),
            buf.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
        )
    };
    if ok == 0 {
        return String::new();
    }
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn bundle_to_codes_token(bundle: &str) -> String {
    SET_UP_CODES_IN
        .iter()
        .find(|(_, id)| id.eq_ignore_ascii_case(bundle))
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| {
            bundle
                .rsplit('.')
                .next()
                .unwrap_or(bundle)
                .to_ascii_lowercase()
        })
}

fn codes_token_to_bundle(token: &str) -> Result<&'static str> {
    let lower = token.to_ascii_lowercase();
    SET_UP_CODES_IN
        .iter()
        .find(|(name, _)| *name == lower)
        .map(|(_, bundle)| *bundle)
        .ok_or(Error::Unsupported(
            "set-up-codes-in token (only passwords on this host)",
        ))
}

fn otpauth_default_bundle() -> String {
    let scheme = match cf_string("otpauth") {
        Ok(s) => s,
        Err(_) => return "com.apple.Passwords".into(),
    };
    let handler = unsafe { LSCopyDefaultHandlerForURLScheme(scheme) };
    unsafe { CFRelease(scheme) };
    if handler.is_null() {
        return "com.apple.Passwords".into();
    }
    let bundle = cf_string_to_rust(handler);
    unsafe { CFRelease(handler) };
    if bundle.is_empty() {
        "com.apple.Passwords".into()
    } else {
        bundle
    }
}

/// Public option list for Cycle / catalog (installed otpauth handlers).
pub fn set_up_codes_in_options() -> Vec<String> {
    let scheme = match cf_string("otpauth") {
        Ok(s) => s,
        Err(_) => return vec!["passwords".into()],
    };
    let all = unsafe { LSCopyAllHandlersForURLScheme(scheme) };
    unsafe { CFRelease(scheme) };
    if all.is_null() {
        return vec!["passwords".into()];
    }
    let n = unsafe { CFArrayGetCount(all) };
    let mut out = Vec::new();
    for i in 0..n {
        let h = unsafe { CFArrayGetValueAtIndex(all, i) } as CFStringRef;
        let bundle = cf_string_to_rust(h);
        if !bundle.is_empty() {
            out.push(bundle_to_codes_token(&bundle));
        }
    }
    unsafe { CFRelease(all) };
    if out.is_empty() {
        out.push("passwords".into());
    }
    out.sort();
    out.dedup();
    out
}

fn set_up_codes_in(token: &str) -> Result<()> {
    let bundle = codes_token_to_bundle(token.trim())?;
    let handlers = set_up_codes_in_options();
    if !handlers.iter().any(|h| h == token.trim()) {
        // Token known to crate but not installed on this Mac.
        return Err(Error::Unsupported(
            "set-up-codes-in handler not installed on this Mac",
        ));
    }
    let handler = cf_string(bundle)?;
    for scheme_name in OTP_SCHEMES {
        let scheme = cf_string(scheme_name)?;
        let _ = unsafe { LSSetDefaultHandlerForURLScheme(scheme, handler) };
        unsafe { CFRelease(scheme) };
    }
    unsafe { CFRelease(handler) };
    let now = otpauth_default_bundle();
    if !now.eq_ignore_ascii_case(bundle) {
        return Err(Error::Unsupported(
            "LaunchServices refused otpauth handler change",
        ));
    }
    Ok(())
}

pub fn get() -> Result<PasswordsStatus> {
    Ok(PasswordsStatus {
        autofill_passwords_passkeys: read_safari_bool(AUTOFILL_PASSWORDS),
        autofill_from_passwords: read_safari_bool(AUTOFILL_FROM_ICLOUD),
        delete_after_use: delete_after_use(),
        set_up_codes_in: bundle_to_codes_token(&otpauth_default_bundle()),
    })
}

fn set_safari_autofill(master: bool) -> Result<()> {
    // Settings master OFF clears the from-Passwords row; master ON restores it.
    write_safari_bools(&[
        (AUTOFILL_PASSWORDS, master),
        (AUTOFILL_FROM_ICLOUD, master),
    ])
}

fn set_from_passwords(on: bool) -> Result<()> {
    write_safari_bools(&[(AUTOFILL_FROM_ICLOUD, on)])
}

fn set_delete_after_use(on: bool) -> Result<()> {
    prefs::set_bool_app(OTP, DELETE_CODES, on)?;
    prefs::set_bool_app(MOBILE_SMS, DELETE_CODES, on)?;
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "autofill-passwords-passkeys" => set_safari_autofill(parse_on_off(next)?),
        "autofill-from-passwords" => set_from_passwords(parse_on_off(next)?),
        "delete-after-use" => set_delete_after_use(parse_on_off(next)?),
        "set-up-codes-in" => set_up_codes_in(next),
        "open-passwords" => Err(Error::Unsupported(
            "Open Passwords launches Passwords.app (chrome)",
        )),
        _ => Err(Error::Unsupported("passwords field")),
    }
}

/// Public pair helpers for catalog / tests.
pub fn pairs() -> Result<Vec<(String, String)>> {
    let s = get()?;
    Ok(vec![
        (
            "autofill-passwords-passkeys".into(),
            on_off(s.autofill_passwords_passkeys).into(),
        ),
        (
            "autofill-from-passwords".into(),
            on_off(s.autofill_from_passwords).into(),
        ),
        (
            "delete-after-use".into(),
            on_off(s.delete_after_use).into(),
        ),
        ("set-up-codes-in".into(), s.set_up_codes_in),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rejects_raw_store() {
        assert!(parse_on_off("1").is_err());
        assert!(parse_on_off("true").is_err());
        assert_eq!(parse_on_off("on").unwrap(), true);
        assert_eq!(parse_on_off("off").unwrap(), false);
    }
}
