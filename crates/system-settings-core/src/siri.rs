//! Apple Intelligence & Siri — assistant.support store.

use crate::user_store::{bool_key, home_plist};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiriStatus {
    pub assistant_enabled: bool,
    pub dictation_enabled: bool,
    pub allow_explicit_content: bool,
}

pub fn get() -> Result<SiriStatus> {
    let support = home_plist("com.apple.assistant.support").unwrap_or_default();
    Ok(SiriStatus {
        assistant_enabled: bool_key(&support, "Assistant Enabled", false),
        dictation_enabled: bool_key(&support, "Dictation Enabled", false),
        allow_explicit_content: bool_key(&support, "Allow Explicit Content", true),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "Siri enablement is mediated by assistantd",
    ))
}
