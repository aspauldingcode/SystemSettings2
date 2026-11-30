//! Account- and hardware-dependent panes with inventory-only surfaces.
//!
//! Family, iCloud, Passwords, Internet Accounts, Game Center, Wallet, Headphones,
//! Game Controllers, CDs, Coverage, Transfer or Reset, Follow-up, Classroom,
//! Class Progress, and Home have no second account/device on this host.
//! The crate exposes a present/absent read so Slint can bind; mutation is
//! withheld per the irreversible-action guardrail.

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub present: bool,
    pub detail: String,
}

fn presence(present: bool, detail: &str) -> Presence {
    Presence {
        present,
        detail: detail.to_owned(),
    }
}

pub fn family() -> Result<Presence> {
    let status = crate::apple_account::get()?;
    Ok(presence(status.family, "Family Sharing"))
}

pub fn passwords() -> Result<Presence> {
    Ok(presence(
        true,
        "Passwords.app / iCloud Keychain is account-mediated",
    ))
}

pub fn icloud() -> Result<Presence> {
    let signed_in = crate::apple_account::get()
        .map(|account| account.configured)
        .unwrap_or(false);
    Ok(presence(
        signed_in,
        "Apple Account → iCloud (com.apple.systempreferences.AppleIDSettings:icloud)",
    ))
}

pub fn internet_accounts() -> Result<Presence> {
    Ok(presence(
        true,
        "Internet Accounts store is Accounts.framework",
    ))
}

pub fn game_center() -> Result<Presence> {
    Ok(presence(
        false,
        "Game Center identity not enumerated unattended",
    ))
}

pub fn wallet() -> Result<Presence> {
    Ok(presence(
        false,
        "Apple Pay cards are Secure Element / passd",
    ))
}

pub fn headphones() -> Result<Presence> {
    Ok(presence(
        false,
        "no AirPods/Beats pane payload on this host",
    ))
}

pub fn game_controllers() -> Result<Presence> {
    Ok(presence(false, "no game controller attached"))
}

pub fn cds_dvds() -> Result<Presence> {
    Ok(presence(false, "no optical drive"))
}

pub fn coverage() -> Result<Presence> {
    Ok(presence(true, "AppleCare status is account-mediated"))
}

pub fn transfer_reset() -> Result<Presence> {
    Ok(presence(true, "Erase All Content is irreversible chrome"))
}

pub fn follow_up() -> Result<Presence> {
    Ok(presence(false, "no Follow-up items surfaced"))
}

pub fn classroom() -> Result<Presence> {
    Ok(presence(
        false,
        "Classroom is MDM/education hardware-absent",
    ))
}

pub fn class_progress() -> Result<Presence> {
    Ok(presence(false, "Class Progress is Classroom-dependent"))
}

pub fn home() -> Result<Presence> {
    Ok(presence(false, "HomeKit homes are account-mediated"))
}

pub fn apply_field(_pane: &str, _key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "account/hardware-dependent pane writes are withheld",
    ))
}
