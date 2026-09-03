//! Desktop & Dock — Dock and Mission Control preference stores.

use crate::user_store::{bool_key, home_plist, i64_key, string_key};
use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopDockStatus {
    pub autohide: bool,
    pub magnification: bool,
    pub tile_size: i64,
    pub orientation: String,
    pub show_recents: bool,
    pub show_process_indicators: bool,
    pub minimize_to_application: bool,
}

pub fn get() -> Result<DesktopDockStatus> {
    let dock = home_plist("com.apple.dock").unwrap_or_default();
    Ok(DesktopDockStatus {
        autohide: bool_key(&dock, "autohide", false),
        magnification: bool_key(&dock, "magnification", false),
        tile_size: i64_key(&dock, "tilesize", 64),
        orientation: string_key(&dock, "orientation", "bottom"),
        show_recents: bool_key(&dock, "show-recents", true),
        show_process_indicators: bool_key(&dock, "show-process-indicators", true),
        minimize_to_application: bool_key(&dock, "minimize-to-application", false),
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let flag = if matches!(next, "on" | "true" | "1") {
        "true"
    } else {
        "false"
    };
    let mut command = std::process::Command::new("/usr/bin/defaults");
    command.args(["write", "com.apple.dock"]);
    match key {
        "autohide" | "magnification" | "show-recents" | "show-process-indicators"
        | "minimize-to-application" => {
            command.args([key, "-bool", flag]);
        }
        "orientation" => {
            command.args(["orientation", "-string", next]);
        }
        _ => return Err(Error::Unsupported("desktop-dock field")),
    }
    let status = command.status()?;
    if !status.success() {
        return Err(Error::Unsupported("defaults write com.apple.dock failed"));
    }
    let _ = std::process::Command::new("/usr/bin/killall").arg("Dock").status();
    Ok(())
}
