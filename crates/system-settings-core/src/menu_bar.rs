//! Menu Bar / Control Center visibility.

use crate::user_store::home_plist;
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBarStatus {
    pub wifi_visible: bool,
    pub battery_visible: bool,
    pub clock_visible: bool,
    pub focus_visible: bool,
}

fn visible(dictionary: &plist::Dictionary, key: &str) -> bool {
    dictionary
        .get(key)
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false)
}

pub fn get() -> Result<MenuBarStatus> {
    let cc = home_plist("com.apple.controlcenter").unwrap_or_default();
    Ok(MenuBarStatus {
        wifi_visible: visible(&cc, "NSStatusItem VisibleCC WiFi"),
        battery_visible: visible(&cc, "NSStatusItem VisibleCC Battery"),
        clock_visible: visible(&cc, "NSStatusItem VisibleCC Clock"),
        focus_visible: visible(&cc, "NSStatusItem VisibleCC FocusModes"),
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported(
        "Control Center visibility writes go through ControlCenter",
    ))
}
