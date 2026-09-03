//! Mouse — global tracking/scroll direction.

use crate::prefs;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseStatus {
    pub natural_scroll: Option<bool>,
}

pub fn get() -> Result<MouseStatus> {
    Ok(MouseStatus {
        natural_scroll: prefs::get_bool("com.apple.swipescrolldirection")?,
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "natural-scroll" => prefs::set_bool("com.apple.swipescrolldirection", next == "on"),
        _ => Err(Error::Unsupported("mouse field")),
    }
}
