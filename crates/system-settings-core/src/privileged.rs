//! Non-interactive root. Product Rust never uses AppleScript.

use std::process::Command;

use crate::{Error, Result};

const SUDO: &str = "/usr/bin/sudo";

/// `sudo -n program args…`. Fails if there is no cached credential.
pub fn run(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(SUDO)
        .arg("-n")
        .arg(program)
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Unsupported(
            "root required; passwordless sudo declined",
        ))
    }
}

pub fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(SUDO)
        .arg("-n")
        .arg(program)
        .args(args)
        .output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.trim().is_empty() {
            return Err(Error::Unsupported(
                "root required; passwordless sudo declined",
            ));
        }
        return Err(Error::Database(err.into_owned()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn sh(command: &str) -> Result<()> {
    run("/bin/sh", &["-c", command])
}
