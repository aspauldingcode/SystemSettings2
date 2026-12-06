//! AutoFill & Passwords — Safari container AutoFill prefs + verification-code delete.
//!
//! Live trap Golden Gate 27.2.1 (2026-12-06):
//! - AutoFill Passwords and Passkeys → Safari container `AutoFillPasswords`
//!   (master OFF also clears `AutoFillFromiCloudKeychain`)
//! - AutoFill from → Passwords → `AutoFillFromiCloudKeychain`
//! - Delete After Use → `com.apple.onetimepasscodes` + `com.apple.MobileSMS`
//!   `DeleteVerificationCodes`
//!
//! Safari Settings reads the **container** plist. Do **not** rewrite that file
//! with the `plist` crate (XML date precision truncates/corrupts; full rewrite
//! wipes sibling keys). Mutate one key via `/usr/bin/defaults write <path>`.
//!
//! See `docs/re/passwords.md`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{prefs, Error, Result};

const AUTOFILL_PASSWORDS: &str = "AutoFillPasswords";
const AUTOFILL_FROM_ICLOUD: &str = "AutoFillFromiCloudKeychain";

const OTP: &str = "com.apple.onetimepasscodes";
const MOBILE_SMS: &str = "com.apple.MobileSMS";
const DELETE_CODES: &str = "DeleteVerificationCodes";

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

pub fn get() -> Result<PasswordsStatus> {
    Ok(PasswordsStatus {
        autofill_passwords_passkeys: read_safari_bool(AUTOFILL_PASSWORDS),
        autofill_from_passwords: read_safari_bool(AUTOFILL_FROM_ICLOUD),
        delete_after_use: delete_after_use(),
        // Live AX popup value; alternate providers not trapped on this host.
        set_up_codes_in: "passwords".into(),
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
        "set-up-codes-in" => Err(Error::Unsupported(
            "Set Up Codes In write not trapped (Passwords-only on this host)",
        )),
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
