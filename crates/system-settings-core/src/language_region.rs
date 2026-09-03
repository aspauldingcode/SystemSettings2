//! Language & Region — AppleLanguages / AppleLocale.

use crate::prefs;
use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageRegionStatus {
    pub locale: String,
    pub languages: String,
}

pub fn get() -> Result<LanguageRegionStatus> {
    Ok(LanguageRegionStatus {
        locale: prefs::get_string("AppleLocale")?.unwrap_or_else(|| "en_US".into()),
        languages: output("/usr/bin/defaults", &["read", "NSGlobalDomain", "AppleLanguages"])
            .unwrap_or_else(|| "(en-US)".into())
            .lines()
            .map(str::trim)
            .filter(|line| line.contains("en") || line.contains("-"))
            .take(3)
            .collect::<Vec<_>>()
            .join(" "),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "language list mutation is withheld; it relaunches user sessions",
    ))
}
