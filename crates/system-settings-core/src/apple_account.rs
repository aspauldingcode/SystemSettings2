//! Apple Account — MobileMeAccounts inventory (no sign-out).

use crate::user_store::home_plist;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppleAccountStatus {
    pub configured: bool,
}

pub fn get() -> Result<AppleAccountStatus> {
    let accounts = home_plist("MobileMeAccounts").unwrap_or_default();
    Ok(AppleAccountStatus {
        configured: !accounts.is_empty(),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "signing out of the only Apple ID is withheld",
    ))
}
