//! Shared user-domain plist readers for later-wave panes.

use std::path::PathBuf;

pub fn home_plist(domain: &str) -> Option<plist::Dictionary> {
    let home = std::env::var_os("HOME")?;
    plist::Value::from_file(
        PathBuf::from(home)
            .join("Library/Preferences")
            .join(format!("{domain}.plist")),
    )
    .ok()
    .and_then(plist::Value::into_dictionary)
}

pub fn bool_key(dictionary: &plist::Dictionary, key: &str, default: bool) -> bool {
    dictionary
        .get(key)
        .and_then(plist::Value::as_boolean)
        .unwrap_or(default)
}

pub fn i64_key(dictionary: &plist::Dictionary, key: &str, default: i64) -> i64 {
    dictionary
        .get(key)
        .and_then(plist::Value::as_signed_integer)
        .unwrap_or(default)
}

pub fn string_key(dictionary: &plist::Dictionary, key: &str, default: &str) -> String {
    dictionary
        .get(key)
        .and_then(plist::Value::as_string)
        .unwrap_or(default)
        .to_owned()
}

pub fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program).args(args).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}
