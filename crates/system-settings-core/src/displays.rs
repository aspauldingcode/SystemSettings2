//! Displays — built-in panel inventory from SPDisplaysDataType.

use std::io::Cursor;

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayStatus {
    pub name: String,
    pub resolution: String,
    pub main: bool,
    pub automatically_adjust_brightness: bool,
    pub chipset: Option<String>,
}

pub fn get() -> Result<DisplayStatus> {
    let output = std::process::Command::new("/usr/sbin/system_profiler")
        .args(["SPDisplaysDataType", "-xml"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("system_profiler Displays failed"));
    }
    let root = plist::Value::from_reader(Cursor::new(output.stdout))
        .map_err(|_| Error::Unsupported("invalid Displays profiler plist"))?;
    let items = root
        .as_array()
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("_items"))
        .and_then(plist::Value::as_array)
        .ok_or(Error::Unsupported("no display items"))?;
    let gpu = items
        .first()
        .and_then(plist::Value::as_dictionary)
        .ok_or(Error::Unsupported("no GPU item"))?;
    let chipset = gpu
        .get("sppci_model")
        .and_then(plist::Value::as_string)
        .map(str::to_owned);
    let display = gpu
        .get("spdisplays_ndrvs")
        .and_then(plist::Value::as_array)
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .ok_or(Error::Unsupported("no connected display"))?;
    Ok(DisplayStatus {
        name: display
            .get("_name")
            .and_then(plist::Value::as_string)
            .unwrap_or("Display")
            .to_owned(),
        resolution: display
            .get("_spdisplays_resolution")
            .and_then(plist::Value::as_string)
            .unwrap_or_default()
            .to_owned(),
        main: display
            .get("spdisplays_main")
            .and_then(plist::Value::as_string)
            .is_some_and(|value| value == "spdisplays_yes"),
        automatically_adjust_brightness: display
            .get("spdisplays_ambient_brightness")
            .and_then(plist::Value::as_string)
            .is_some_and(|value| value == "spdisplays_yes"),
        chipset,
    })
}

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("display writes go through WindowServer"))
}
