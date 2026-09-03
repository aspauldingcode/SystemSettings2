//! Keyboard — NSGlobalDomain key-repeat and fn-key stores.

use crate::prefs;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardStatus {
    pub key_repeat: Option<i32>,
    pub initial_key_repeat: Option<i32>,
    pub fn_state: Option<bool>,
}

pub fn get() -> Result<KeyboardStatus> {
    Ok(KeyboardStatus {
        key_repeat: prefs::get_i32("KeyRepeat")?,
        initial_key_repeat: prefs::get_i32("InitialKeyRepeat")?,
        fn_state: prefs::get_bool("com.apple.keyboard.fnState")?,
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "key-repeat" => prefs::set_i32(
            "KeyRepeat",
            next.parse()
                .map_err(|_| Error::Unsupported("key-repeat must be an integer"))?,
        ),
        "initial-key-repeat" => prefs::set_i32(
            "InitialKeyRepeat",
            next.parse()
                .map_err(|_| Error::Unsupported("initial-key-repeat must be an integer"))?,
        ),
        "fn-state" => prefs::set_bool("com.apple.keyboard.fnState", next == "on"),
        _ => Err(Error::Unsupported("keyboard field")),
    }
}
