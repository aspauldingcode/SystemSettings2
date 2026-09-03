//! Optional listener-dylib launch. Product path is CFPreferences / store files.
//! SIP must be off. System Settings is **arm64e** — use the Clang/Swift hooks
//! from `crates/system-settings-hook/native/` (not the Rust arm64 cdylib).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::sip;
use crate::{Error, Result};

pub fn can_inject() -> bool {
    sip::sip_status().disabled
}

/// Prefer arm64e SwiftUI dump dylib, then ObjC hook.
pub fn default_hook_path() -> Option<PathBuf> {
    for c in [
        "target/debug/libss2_swiftui_dump.dylib",
        "target/release/libss2_swiftui_dump.dylib",
        "target/debug/libss2_hook.dylib",
        "target/release/libss2_hook.dylib",
    ] {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn launch_settings_with_hook(dylib: &Path) -> Result<()> {
    if !can_inject() {
        return Err(Error::Inject(
            "SIP is enabled; refuse DYLD_INSERT_LIBRARIES".into(),
        ));
    }
    if !dylib.exists() {
        return Err(Error::Inject(format!(
            "hook dylib missing: {}",
            dylib.display()
        )));
    }
    // `open` does not forward DYLD_* into the signed app.
    // Spawn the binary directly so the listener can load when AMFI allows it.
    let child =
        Command::new("/System/Applications/System Settings.app/Contents/MacOS/System Settings")
            .env("DYLD_INSERT_LIBRARIES", dylib)
            .env(
                "SS2_HOOK_LOG",
                std::env::var("SS2_HOOK_LOG").unwrap_or_else(|_| "/tmp/ss2-hook.log".into()),
            )
            .env(
                "SS2_VIEW_DUMP_DIR",
                std::env::var("SS2_VIEW_DUMP_DIR").unwrap_or_else(|_| "/tmp/ss2-view-dumps".into()),
            )
            .env(
                "SS2_VIEW_DUMP_REQUEST",
                std::env::var("SS2_VIEW_DUMP_REQUEST")
                    .unwrap_or_else(|_| "/tmp/ss2-dump.request".into()),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::Inject(e.to_string()))?;
    let _ = child.id();
    Ok(())
}
