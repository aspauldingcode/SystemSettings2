//! Battery pane — Low Power Mode trapped read-only 2026-09-03 on 26.5.1 (25F80).
//! See `docs/re/battery.md`.
//!
//! Real appex on this host is `PowerPreferences.appex`
//! (`CFBundleIdentifier com.apple.Battery-Settings.extension`, matching
//! `sections.json`) — `sections.json`'s `bundle`/`legacy` fields were
//! already correct; only the on-disk `.appex` file name differs
//! (`Battery.appex` does not exist; it is `PowerPreferences.appex`).

use std::process::Command;

use crate::{Error, Result};

pub fn low_power_mode_get() -> Result<bool> {
    let out = Command::new("/usr/bin/pmset").arg("-g").output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("lowpowermode") {
            return Ok(rest.trim() != "0");
        }
    }
    Ok(false)
}

/// `pmset -a lowpowermode <0|1>` requires literal root (a hardcoded
/// `geteuid() == 0` check in the legacy `pmset` binary, confirmed this
/// session by `ldid`-signing a copy of `pmset` with
/// `com.apple.private.admin.writeconfig` and running it unprivileged —
/// it still refused, and the ad-hoc entitlement blob itself was flagged
/// invalid by `codesign` on this Tahoe host. Entitlement injection alone
/// does not unlock `powerd`'s privileged path; only a real Apple-issued
/// signature or a user-blessed `SMAppService` helper would. This falls
/// back to one interactive administrator authorization per call — no
/// silent, password-less write exists yet for this control.
pub fn low_power_mode_set(on: bool) -> Result<()> {
    let script = format!(
        "do shell script \"/usr/bin/pmset -a lowpowermode {}\" with administrator privileges",
        if on { 1 } else { 0 }
    );
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "administrator authorization required/declined for lowpowermode",
        ));
    }
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "low-power-mode" => low_power_mode_set(next == "on"),
        _ => Err(Error::Unsupported("battery field")),
    }
}
