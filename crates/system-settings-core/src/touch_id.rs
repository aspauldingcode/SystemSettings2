//! Touch ID & Password — biometric inventory. Fingerprint mutation is withheld.

use crate::user_store::output;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchIdStatus {
    pub biometrics_available: bool,
}

pub fn get() -> Result<TouchIdStatus> {
    let text = output("/usr/bin/bioutil", &["-c"]).unwrap_or_default();
    Ok(TouchIdStatus {
        biometrics_available: text.to_ascii_lowercase().contains("touch")
            || text.to_ascii_lowercase().contains("biometric")
            || !text.trim().is_empty(),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "fingerprint enroll/delete is single-instance-irreversible on this host",
    ))
}
