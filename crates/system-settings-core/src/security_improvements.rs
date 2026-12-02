//! Background Security Improvements — the `SplatEnabled` flag in the
//! Software Update system domain.
//!
//! Golden Gate renders this row inside Privacy & Security but stores it with
//! Software Update: `/Library/Preferences/com.apple.SoftwareUpdate.plist`,
//! key `SplatEnabled` (`SUOSUSplatController`). Enabling from Settings writes
//! the flag directly; disabling prompts for an administrator password
//! (`Background Security Improvements is trying to modify your Privacy &
//! Security settings.`). The crate uses passwordless `sudo -n` for both
//! directions and reports a root-required error when that is unavailable.
//!
//! `cfprefsd` caches the any-user domain, so every write reloads it before the
//! pane is expected to show the new value.

use std::path::Path;

use crate::user_store::output;
use crate::{privileged, Result};

/// System (any-user) Software Update preferences.
pub const DOMAIN: &str = "/Library/Preferences/com.apple.SoftwareUpdate";
/// Background Security Improvements enrolment flag.
pub const KEY: &str = "SplatEnabled";

fn parse_flag(text: &str) -> bool {
    let text = text.trim();
    text == "1" || text.eq_ignore_ascii_case("true") || text.eq_ignore_ascii_case("yes")
}

/// Read the live flag. A missing key means Apple's default: enabled.
pub fn enabled() -> bool {
    output("/usr/bin/defaults", &["read", DOMAIN, KEY])
        .map(|text| parse_flag(&text))
        .unwrap_or(true)
}

/// True when the key is present in the system domain. Used by status output to
/// distinguish "enabled" from "not configured".
pub fn configured() -> bool {
    Path::new(&format!("{DOMAIN}.plist")).exists()
        && output("/usr/bin/defaults", &["read", DOMAIN, KEY]).is_some()
}

/// Enable or disable Background Security Improvements.
///
/// The system domain is root-owned, so both directions need `sudo -n`. Apple
/// gates the disable direction behind administrator authorization; the crate
/// writes the same flag the authenticated Settings flow commits.
pub fn set_enabled(on: bool) -> Result<()> {
    privileged::run(
        "/usr/bin/defaults",
        &[
            "write",
            DOMAIN,
            KEY,
            "-bool",
            if on { "true" } else { "false" },
        ],
    )?;
    // Reload the any-user domain so Settings and softwareupdated observe the
    // new value without a logout.
    let _ = privileged::run("/usr/bin/killall", &["cfprefsd"]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_store_is_the_software_update_domain() {
        assert_eq!(DOMAIN, "/Library/Preferences/com.apple.SoftwareUpdate");
        assert_eq!(KEY, "SplatEnabled");
    }

    #[test]
    fn defaults_boolean_forms_parse() {
        for text in ["1", "true", "TRUE", " yes \n"] {
            assert!(parse_flag(text), "{text:?}");
        }
        for text in ["0", "false", "FALSE", "no", ""] {
            assert!(!parse_flag(text), "{text:?}");
        }
    }
}
