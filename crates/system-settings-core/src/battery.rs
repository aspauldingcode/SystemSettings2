//! Battery pane — power sources, health, and `pmset` energy settings.
//! See `docs/re/battery.md`.
//!
//! Real appex on this host is `PowerPreferences.appex`
//! (`CFBundleIdentifier com.apple.Battery-Settings.extension`).

use std::io::Cursor;
use std::path::Path;
use std::process::Command;

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatteryStatus {
    pub low_power_mode: bool,
    pub on_ac_power: bool,
    pub charging: bool,
    pub charged: bool,
    pub percent: Option<u64>,
    pub cycle_count: Option<u64>,
    pub health: Option<String>,
    pub maximum_capacity_percent: Option<u64>,
    pub power_nap: bool,
    pub wake_for_network: bool,
    pub reduce_brightness: bool,
    pub display_sleep_minutes: Option<u64>,
    pub system_sleep_minutes: Option<u64>,
    pub ups_present: bool,
    pub battery_usage_available: bool,
}

fn pmset_text() -> Result<String> {
    let out = Command::new("/usr/bin/pmset").arg("-g").output()?;
    if !out.status.success() {
        return Err(Error::Unsupported("pmset -g failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn pmset_flag(text: &str, key: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim();
        trimmed
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim() != "0")
    })
}

fn pmset_u64(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let trimmed = line.trim();
        trimmed
            .strip_prefix(key)
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|value| value.parse().ok())
    })
}

fn power_items() -> Result<Vec<plist::Value>> {
    let output = Command::new("/usr/sbin/system_profiler")
        .args(["SPPowerDataType", "-xml"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("system_profiler Power failed"));
    }
    let root = plist::Value::from_reader(Cursor::new(output.stdout))
        .map_err(|_| Error::Unsupported("invalid Power profiler plist"))?;
    root.as_array()
        .and_then(|values| values.first())
        .and_then(plist::Value::as_dictionary)
        .and_then(|value| value.get("_items"))
        .and_then(plist::Value::as_array)
        .cloned()
        .ok_or(Error::Unsupported("system_profiler returned no Power data"))
}

fn find_key<'a>(value: &'a plist::Value, key: &str) -> Option<&'a plist::Value> {
    match value {
        plist::Value::Dictionary(dictionary) => {
            if let Some(found) = dictionary.get(key) {
                if found.as_dictionary().is_none() {
                    return Some(found);
                }
            }
            dictionary.values().find_map(|child| find_key(child, key))
        }
        plist::Value::Array(array) => array.iter().find_map(|child| find_key(child, key)),
        _ => None,
    }
}

fn percent_from(value: &plist::Value) -> Option<u64> {
    value.as_unsigned_integer().or_else(|| {
        value
            .as_string()
            .and_then(|text| text.trim_end_matches('%').parse().ok())
    })
}

pub fn get() -> Result<BatteryStatus> {
    let pmset = pmset_text()?;
    let batt = Command::new("/usr/bin/pmset").args(["-g", "batt"]).output()?;
    let batt_text = String::from_utf8_lossy(&batt.stdout);
    let on_ac_power = batt_text.contains("AC Power");
    let charged = batt_text.contains("charged");
    let charging = batt_text.contains("charging") && !charged;
    let percent = batt_text.lines().find_map(|line| {
        line.split(';').next().and_then(|part| {
            part.split_whitespace()
                .rev()
                .find_map(|token| token.trim_end_matches('%').parse().ok())
        })
    });
    let power = power_items()
        .ok()
        .map(plist::Value::Array)
        .unwrap_or(plist::Value::Array(Vec::new()));
    let health = find_key(&power, "sppower_battery_health")
        .and_then(plist::Value::as_string)
        .map(str::to_owned);
    let cycle_count = find_key(&power, "sppower_battery_cycle_count")
        .and_then(plist::Value::as_unsigned_integer);
    let maximum_capacity_percent =
        find_key(&power, "sppower_battery_health_maximum_capacity").and_then(percent_from);
    Ok(BatteryStatus {
        low_power_mode: pmset_flag(&pmset, "lowpowermode"),
        on_ac_power,
        charging,
        charged,
        percent,
        cycle_count,
        health,
        maximum_capacity_percent,
        power_nap: pmset_flag(&pmset, "powernap"),
        wake_for_network: pmset_flag(&pmset, "womp"),
        reduce_brightness: find_key(&power, "ReduceBrightness")
            .and_then(plist::Value::as_string)
            .map(|value| value.eq_ignore_ascii_case("Yes") || value == "1")
            .unwrap_or(false),
        display_sleep_minutes: pmset_u64(&pmset, "displaysleep"),
        system_sleep_minutes: pmset_u64(&pmset, "sleep"),
        ups_present: batt_text.contains("UPS"),
        battery_usage_available: Path::new(
            "/var/db/powerlog/Library/BatteryLife/CurrentPowerlog.PLSQL",
        )
        .exists(),
    })
}

pub fn low_power_mode_get() -> Result<bool> {
    Ok(get()?.low_power_mode)
}

/// `pmset` writes require literal root. This keeps the interactive
/// administrator fallback used by the first Low Power Mode trap.
pub fn low_power_mode_set(on: bool) -> Result<()> {
    privileged_pmset(&["-a", "lowpowermode", if on { "1" } else { "0" }])
}

fn privileged_pmset(args: &[&str]) -> Result<()> {
    let command = format!("/usr/bin/pmset {}", args.join(" "));
    let script = format!("do shell script \"{command}\" with administrator privileges");
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()?;
    if !status.success() {
        return Err(Error::Unsupported(
            "administrator authorization required/declined for pmset",
        ));
    }
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "low-power-mode" => low_power_mode_set(next == "on"),
        "power-nap" => privileged_pmset(&["-a", "powernap", if next == "on" { "1" } else { "0" }]),
        "wake-for-network" => {
            privileged_pmset(&["-a", "womp", if next == "on" { "1" } else { "0" }])
        }
        _ => Err(Error::Unsupported("battery field")),
    }
}

#[cfg(test)]
mod tests {
    use super::{percent_from, pmset_flag, pmset_u64};

    #[test]
    fn parses_pmset_flags_and_minutes() {
        let text = "lowpowermode         0\n powernap             1\n displaysleep         60\n";
        assert!(!pmset_flag(text, "lowpowermode"));
        assert!(pmset_flag(text, "powernap"));
        assert_eq!(pmset_u64(text, "displaysleep"), Some(60));
    }

    #[test]
    fn parses_capacity_percent_strings() {
        assert_eq!(
            percent_from(&plist::Value::String("84%".into())),
            Some(84)
        );
        assert_eq!(percent_from(&plist::Value::Integer(100.into())), Some(100));
    }
}
