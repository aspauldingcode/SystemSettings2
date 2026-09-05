//! Battery pane — power sources, health, and `pmset` energy settings.
//! See `docs/re/battery.md`.
//!
//! Real appex on this host is `PowerPreferences.appex`
//! (`CFBundleIdentifier com.apple.Battery-Settings.extension`).

use std::io::Cursor;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{Error, Result};

/// Settings `LowPowerModePickerView` on this laptop.
pub const LOW_POWER_MODES: &[&str] = &["never", "only-on-battery", "always"];
/// Options pickers that split AC vs Battery (`womp`, `disksleep`).
pub const POWER_SOURCE_MODES: &[&str] = &[
    "never",
    "only-on-battery",
    "only-on-power-adapter",
    "always",
];
/// `HOURLY_GRAPH_TITLE_FMT` / `DAILY_GRAPH_TITLE_FMT` — always 24 / 10.
pub const USAGE_PERIODS: &[&str] = &["last-24-hours", "last-10-days"];

const POWERLOG: &str = "/var/db/powerlog/Library/BatteryLife/CurrentPowerlog.PLSQL";
const LAST_24: &str = "last-24-hours";
const LAST_10: &str = "last-10-days";

static USAGE_PERIOD: Mutex<String> = Mutex::new(String::new());
static STATUS: Mutex<Option<(Instant, BatteryStatus)>> = Mutex::new(None);
const STATUS_TTL: Duration = Duration::from_millis(400);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatteryStatus {
    pub low_power_mode: bool,
    /// `never` / `only-on-battery` / `always` (and `only-on-power-adapter` if set).
    pub low_power_mode_setting: String,
    pub on_ac_power: bool,
    pub charging: bool,
    pub charged: bool,
    pub percent: Option<u64>,
    pub cycle_count: Option<u64>,
    pub health: Option<String>,
    pub maximum_capacity_percent: Option<u64>,
    pub power_nap: bool,
    pub wake_for_network: bool,
    /// Options: Slightly dim the display on battery.
    pub slightly_dim_display_on_battery: bool,
    /// Options: Prevent automatic sleeping on power adapter when the display is off.
    pub prevent_sleep_on_power_adapter: bool,
    /// Options: Put hard disks to sleep when possible.
    pub put_hard_disks_to_sleep: String,
    /// Options: Wake for network access.
    pub wake_for_network_access: String,
    /// Options: Optimize video streaming while on battery. Live sheet is off;
    /// `setHDRLowPowerEnabled:` store is not trapped yet.
    pub optimize_video_streaming_on_battery: bool,
    pub reduce_brightness: bool,
    pub display_sleep_minutes: Option<u64>,
    pub system_sleep_minutes: Option<u64>,
    pub ups_present: bool,
    pub battery_usage_available: bool,
    pub optimized_charging: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageBar {
    pub start: i64,
    pub value: u8,
    pub minutes: u32,
    pub charging: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageHistory {
    pub period: String,
    pub last_charged_to: Option<u8>,
    pub last_charged_line: String,
    pub last_charged_when: String,
    pub battery_level: Vec<UsageBar>,
    pub screen_on: Vec<UsageBar>,
    pub screen_on_max: u32,
    pub axis: String,
}

fn pmset_text() -> Result<String> {
    crate::user_store::output("/usr/bin/pmset", &["-g"])
        .ok_or(Error::Unsupported("pmset -g failed"))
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
    let stdout = crate::user_store::system_profiler_xml("SPPowerDataType")
        .ok_or(Error::Unsupported("system_profiler Power failed"))?;
    let root = plist::Value::from_reader(Cursor::new(stdout))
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

fn invalidate_status() {
    if let Ok(mut cache) = STATUS.lock() {
        *cache = None;
    }
}

pub fn get() -> Result<BatteryStatus> {
    if let Ok(cache) = STATUS.lock() {
        if let Some((at, status)) = cache.as_ref() {
            if at.elapsed() < STATUS_TTL {
                return Ok(status.clone());
            }
        }
    }
    let status = get_uncached()?;
    if let Ok(mut cache) = STATUS.lock() {
        *cache = Some((Instant::now(), status.clone()));
    }
    Ok(status)
}

fn get_uncached() -> Result<BatteryStatus> {
    let pmset = pmset_text()?;
    let batt_text = crate::user_store::output("/usr/bin/pmset", &["-g", "batt"])
        .ok_or(Error::Unsupported("pmset -g batt failed"))?;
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
        .map(health_token);
    let custom = pmset_custom().unwrap_or_else(|_| pmset.clone());
    let lpm = source_mode(
        section_on(&custom, "Battery Power:", "lowpowermode"),
        section_on(&custom, "AC Power:", "lowpowermode"),
    );
    let dim = section_on(&custom, "Battery Power:", "lessbright");
    let wake = source_mode(
        section_on(&custom, "Battery Power:", "womp"),
        section_on(&custom, "AC Power:", "womp"),
    );
    let disks = source_mode(
        section_on(&custom, "Battery Power:", "disksleep"),
        section_on(&custom, "AC Power:", "disksleep"),
    );
    let prevent_adapter_sleep = !section_on(&custom, "AC Power:", "sleep");
    let cycle_count =
        find_key(&power, "sppower_battery_cycle_count").and_then(plist::Value::as_unsigned_integer);
    let maximum_capacity_percent =
        find_key(&power, "sppower_battery_health_maximum_capacity").and_then(percent_from);
    Ok(BatteryStatus {
        low_power_mode: lpm != "never",
        low_power_mode_setting: lpm,
        on_ac_power,
        charging,
        charged,
        percent,
        cycle_count,
        health,
        maximum_capacity_percent,
        power_nap: pmset_flag(&pmset, "powernap"),
        wake_for_network: wake != "never",
        slightly_dim_display_on_battery: dim,
        prevent_sleep_on_power_adapter: prevent_adapter_sleep,
        put_hard_disks_to_sleep: disks,
        wake_for_network_access: wake,
        optimize_video_streaming_on_battery: false,
        reduce_brightness: dim,
        display_sleep_minutes: pmset_u64(&pmset, "displaysleep"),
        system_sleep_minutes: pmset_u64(&pmset, "sleep"),
        ups_present: batt_text.contains("UPS"),
        battery_usage_available: Path::new(
            "/var/db/powerlog/Library/BatteryLife/CurrentPowerlog.PLSQL",
        )
        .exists(),
        optimized_charging: optimized_charging_get().unwrap_or(false),
    })
}

/// PowerUI `PowerUISmartChargeClient` (`initWithClientName:@"Settings"`).
/// Live trap: `isSmartChargingCurrentlyEnabled:` 1 → `disableSmartCharging:` → 0
/// → `enableSmartCharging:` → 1.
fn powerui_client() -> Result<*mut libc::c_void> {
    unsafe {
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let foundation = libc::dlopen(
            c"/System/Library/Frameworks/Foundation.framework/Foundation".as_ptr(),
            libc::RTLD_LAZY,
        );
        let powerui = libc::dlopen(
            c"/System/Library/PrivateFrameworks/PowerUI.framework/PowerUI".as_ptr(),
            libc::RTLD_LAZY,
        );
        if objc.is_null() || foundation.is_null() || powerui.is_null() {
            return Err(Error::Unsupported("PowerUI runtime unavailable"));
        }
        type GetClass = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgId =
            unsafe extern "C" fn(*mut libc::c_void, *mut libc::c_void) -> *mut libc::c_void;
        type MsgIdId = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut libc::c_void,
        ) -> *mut libc::c_void;
        type MsgIdCStr = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *const std::ffi::c_char,
        ) -> *mut libc::c_void;
        let get_class = libc::dlsym(objc, c"objc_getClass".as_ptr());
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        if get_class.is_null() || register_sel.is_null() || msg_send.is_null() {
            return Err(Error::Unsupported("libobjc symbols unavailable"));
        }
        let get_class: GetClass = std::mem::transmute_copy(&get_class);
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_id: MsgId = std::mem::transmute_copy(&msg_send);
        let msg_id_id: MsgIdId = std::mem::transmute_copy(&msg_send);
        let msg_id_cstr: MsgIdCStr = std::mem::transmute_copy(&msg_send);
        let cls = get_class(c"PowerUISmartChargeClient".as_ptr());
        let nsstring = get_class(c"NSString".as_ptr());
        if cls.is_null() || nsstring.is_null() {
            return Err(Error::Unsupported("PowerUISmartChargeClient unavailable"));
        }
        let name = msg_id_cstr(
            nsstring,
            register_sel(c"stringWithUTF8String:".as_ptr()),
            c"Settings".as_ptr(),
        );
        let alloc = msg_id(cls, register_sel(c"alloc".as_ptr()));
        let client = msg_id_id(alloc, register_sel(c"initWithClientName:".as_ptr()), name);
        if client.is_null() {
            return Err(Error::Unsupported("PowerUISmartChargeClient init failed"));
        }
        Ok(client)
    }
}

pub fn optimized_charging_get() -> Result<bool> {
    unsafe {
        let client = powerui_client()?;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgBoolErr = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut *mut libc::c_void,
        ) -> u8;
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_bool_err: MsgBoolErr = std::mem::transmute_copy(&msg_send);
        let mut err = std::ptr::null_mut();
        let enabled = msg_bool_err(
            client,
            register_sel(c"isSmartChargingCurrentlyEnabled:".as_ptr()),
            &mut err,
        );
        Ok(enabled != 0)
    }
}

pub fn optimized_charging_set(on: bool) -> Result<()> {
    unsafe {
        let client = powerui_client()?;
        type RegisterSel = unsafe extern "C" fn(*const std::ffi::c_char) -> *mut libc::c_void;
        type MsgBoolErr = unsafe extern "C" fn(
            *mut libc::c_void,
            *mut libc::c_void,
            *mut *mut libc::c_void,
        ) -> u8;
        let objc = libc::dlopen(c"/usr/lib/libobjc.A.dylib".as_ptr(), libc::RTLD_LAZY);
        let register_sel = libc::dlsym(objc, c"sel_registerName".as_ptr());
        let msg_send = libc::dlsym(objc, c"objc_msgSend".as_ptr());
        let register_sel: RegisterSel = std::mem::transmute_copy(&register_sel);
        let msg_bool_err: MsgBoolErr = std::mem::transmute_copy(&msg_send);
        let mut err = std::ptr::null_mut();
        let selector = if on {
            c"enableSmartCharging:"
        } else {
            c"disableSmartCharging:"
        };
        let ok = msg_bool_err(client, register_sel(selector.as_ptr()), &mut err);
        if ok == 0 {
            return Err(Error::Unsupported("PowerUI smart charging set failed"));
        }
        Ok(())
    }
}

pub fn low_power_mode_get() -> Result<bool> {
    Ok(get()?.low_power_mode)
}

/// `pmset` writes require literal root. Same binary Settings wraps; no AppleScript.
pub fn low_power_mode_set(on: bool) -> Result<()> {
    set_low_power_mode(if on { "always" } else { "never" })
}

pub fn set_low_power_mode(token: &str) -> Result<()> {
    set_source_flag("lowpowermode", token, "1", "0")
}

fn set_source_flag(key: &str, token: &str, on: &str, off: &str) -> Result<()> {
    match token {
        "never" | "off" => privileged_pmset(&["-a", key, off]),
        "always" | "on" => privileged_pmset(&["-a", key, on]),
        "only-on-battery" => {
            privileged_pmset(&["-c", key, off])?;
            privileged_pmset(&["-b", key, on])
        }
        "only-on-power-adapter" => {
            privileged_pmset(&["-b", key, off])?;
            privileged_pmset(&["-c", key, on])
        }
        _ => Err(Error::Unsupported("power-source mode token")),
    }
}

fn privileged_pmset(args: &[&str]) -> Result<()> {
    crate::privileged::run("/usr/bin/pmset", args)
}

pub fn usage_period() -> String {
    USAGE_PERIOD
        .lock()
        .ok()
        .and_then(|period| {
            USAGE_PERIODS
                .contains(&period.as_str())
                .then(|| period.clone())
        })
        .unwrap_or_else(|| LAST_24.into())
}

pub fn set_usage_period(period: &str) -> Result<()> {
    if !USAGE_PERIODS.contains(&period) {
        return Err(Error::Unsupported("usage-period token"));
    }
    if let Ok(mut slot) = USAGE_PERIOD.lock() {
        *slot = period.to_owned();
    }
    Ok(())
}

pub fn usage_history() -> Result<UsageHistory> {
    usage_history_for(&usage_period())
}

pub fn usage_history_for(period: &str) -> Result<UsageHistory> {
    let period = if USAGE_PERIODS.contains(&period) {
        period
    } else {
        LAST_24
    };
    let now = unix_now();
    let (battery_level, screen_on, screen_on_max, axis) = if period == LAST_10 {
        ten_day_series(now)?
    } else {
        twenty_four_hour_series(now)?
    };
    let (last_charged_to, last_charged_when) = last_charge(now)?;
    let last_charged_line = last_charged_to
        .map(|level| format!("Last charged to {level}%"))
        .unwrap_or_else(|| "—".into());
    Ok(UsageHistory {
        period: period.to_owned(),
        last_charged_to,
        last_charged_line,
        last_charged_when,
        battery_level,
        screen_on,
        screen_on_max,
        axis,
    })
}

fn health_token(raw: &str) -> String {
    match raw {
        "Good" | "Normal" => "normal".into(),
        "Service Recommended" | "Poor" => "service-recommended".into(),
        other => other
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect::<Vec<_>>()
            .join("-"),
    }
}

fn pmset_custom() -> Result<String> {
    let out = Command::new("/usr/bin/pmset")
        .args(["-g", "custom"])
        .output()?;
    if !out.status.success() {
        return Err(Error::Unsupported("pmset -g custom failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn source_mode(battery: bool, ac: bool) -> String {
    match (battery, ac) {
        (true, true) => "always".into(),
        (true, false) => "only-on-battery".into(),
        (false, true) => "only-on-power-adapter".into(),
        (false, false) => "never".into(),
    }
}

fn section_on(text: &str, header: &str, key: &str) -> bool {
    let after = text.split(header).nth(1).unwrap_or("");
    let section = after
        .split("Power:")
        .next()
        .unwrap_or(after)
        .split("UPS Power:")
        .next()
        .unwrap_or(after);
    pmset_flag(section, key)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sqlite(sql: &str) -> Result<String> {
    let out = Command::new("/usr/bin/sqlite3")
        .args(["-separator", "|", POWERLOG, sql])
        .output()?;
    if !out.status.success() {
        return Err(Error::Database(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn twenty_four_hour_series(now: i64) -> Result<(Vec<UsageBar>, Vec<UsageBar>, u32, String)> {
    let since = now - 24 * 3600;
    let battery = parse_level_rows(&sqlite(&format!(
        "SELECT CAST(timestamp AS INT), CAST(ROUND(Level) AS INT), IsCharging \
         FROM PLBatteryAgent_EventBackward_BatteryUI \
         WHERE timestamp > {since} ORDER BY timestamp;"
    ))?)?;
    let screen_rows = parse_screen_rows(&sqlite(&format!(
        "SELECT CAST(timestamp AS INT), ScreenOn FROM PLDisplayAgent_Aggregate_ScreenOn \
         WHERE timestamp > {since} - 3600 ORDER BY timestamp;"
    ))?)?;
    let start_hour = ((since / 3600) + 1) * 3600;
    let mut screen = Vec::with_capacity(24);
    for hour in 0..24 {
        let slot = start_hour + hour * 3600;
        let minutes = screen_rows
            .iter()
            .find(|(ts, _)| *ts >= slot && *ts < slot + 3600)
            .map(|(_, seconds)| seconds / 60)
            .unwrap_or(0);
        screen.push(UsageBar {
            start: slot,
            value: minutes.min(60) as u8,
            minutes: minutes.min(60),
            charging: false,
        });
    }
    Ok((battery, screen, 60, hour_axis(start_hour)))
}

fn ten_day_series(now: i64) -> Result<(Vec<UsageBar>, Vec<UsageBar>, u32, String)> {
    let since = now - 10 * 86400;
    let battery_rows = parse_level_rows(&sqlite(&format!(
        "SELECT CAST(timestamp AS INT), CAST(ROUND(Level) AS INT), IsCharging \
         FROM PLBatteryAgent_EventBackward_BatteryUI \
         WHERE timestamp > {since} ORDER BY timestamp;"
    ))?)?;
    let screen_rows = parse_screen_rows(&sqlite(&format!(
        "SELECT CAST(timestamp AS INT), ScreenOn FROM PLDisplayAgent_Aggregate_ScreenOn \
         WHERE timestamp > {since} ORDER BY timestamp;"
    ))?)?;
    let mut day0 = start_of_local_day(now) - 9 * 86400;
    let mut battery = Vec::with_capacity(10);
    let mut screen = Vec::with_capacity(10);
    let mut labels = Vec::new();
    let mut screen_max = 60_u32;
    for _ in 0..10 {
        let next = day0 + 86400;
        let in_day: Vec<&UsageBar> = battery_rows
            .iter()
            .filter(|bar| bar.start >= day0 && bar.start < next)
            .collect();
        let level = in_day.last().cloned().cloned().unwrap_or(UsageBar {
            start: day0,
            value: 0,
            minutes: 0,
            charging: false,
        });
        let charging = in_day.iter().any(|bar| bar.charging);
        battery.push(UsageBar {
            start: day0,
            charging,
            ..level
        });
        let minutes = screen_rows
            .iter()
            .filter(|(ts, _)| *ts >= day0 && *ts < next)
            .map(|(_, seconds)| seconds)
            .sum::<u32>()
            / 60;
        screen_max = screen_max.max(minutes.max(1));
        screen.push(UsageBar {
            start: day0,
            value: 0,
            minutes,
            charging: false,
        });
        labels.push(month_day(day0));
        day0 = next;
    }
    if screen_max > 0 {
        for bar in &mut screen {
            bar.value = ((bar.minutes * 100) / screen_max).min(100) as u8;
        }
    }
    Ok((battery, screen, screen_max, labels.join("  ")))
}

fn parse_level_rows(text: &str) -> Result<Vec<UsageBar>> {
    let mut bars = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('|');
        let (Some(ts), Some(level), Some(charging)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        bars.push(UsageBar {
            start: ts.parse().unwrap_or(0),
            value: level.parse::<u8>().unwrap_or(0).min(100),
            minutes: 0,
            charging: charging.trim() != "0",
        });
    }
    Ok(bars)
}

fn parse_screen_rows(text: &str) -> Result<Vec<(i64, u32)>> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('|');
        let (Some(ts), Some(seconds)) = (parts.next(), parts.next()) else {
            continue;
        };
        rows.push((ts.parse().unwrap_or(0), seconds.parse().unwrap_or(0)));
    }
    Ok(rows)
}

fn last_charge(now: i64) -> Result<(Option<u8>, String)> {
    let since = now - 14 * 86400;
    let text = sqlite(&format!(
        "SELECT CAST(a.timestamp AS INT), CAST(ROUND(a.Level) AS INT) \
         FROM PLBatteryAgent_EventBackward_Battery a \
         JOIN PLBatteryAgent_EventBackward_Battery b ON b.ID = a.ID - 1 \
         WHERE a.Level >= 99.5 AND b.Level < 99.5 AND a.timestamp > {since} \
         ORDER BY a.timestamp DESC LIMIT 1;"
    ))?;
    let Some(line) = text.lines().next() else {
        return Ok((None, "—".into()));
    };
    let mut parts = line.split('|');
    let ts: i64 = parts.next().unwrap_or("").parse().unwrap_or(0);
    let level: u8 = parts.next().unwrap_or("100").parse().unwrap_or(100);
    Ok((Some(level.min(100)), settings_when(ts, now)))
}

fn hour_axis(start_hour: i64) -> String {
    (0..8)
        .map(|i| hour_label(start_hour + i * 3 * 3600))
        .collect::<Vec<_>>()
        .join("  ")
}

fn hour_label(ts: i64) -> String {
    let Some(tm) = local_tm(ts) else {
        return String::new();
    };
    let hour = tm.tm_hour;
    let h12 = match hour % 12 {
        0 => 12,
        n => n,
    };
    if hour == 0 {
        format!("{h12} A")
    } else if hour == 12 {
        format!("{h12} P")
    } else {
        format!("{h12}")
    }
}

fn month_day(ts: i64) -> String {
    let Some(tm) = local_tm(ts) else {
        return String::new();
    };
    const MONTHS: &[&str] = &[
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = MONTHS
        .get(tm.tm_mon.clamp(0, 11) as usize)
        .copied()
        .unwrap_or("");
    format!("{month} {}", tm.tm_mday)
}

fn settings_when(ts: i64, now: i64) -> String {
    let Some(then) = local_tm(ts) else {
        return "—".into();
    };
    let Some(today) = local_tm(now) else {
        return "—".into();
    };
    let time = ampm(then.tm_hour, then.tm_min);
    if then.tm_year == today.tm_year && then.tm_yday == today.tm_yday {
        format!("Today, {time}")
    } else if then.tm_year == today.tm_year && then.tm_yday + 1 == today.tm_yday {
        format!("Yesterday, {time}")
    } else {
        format!("{}, {time}", month_day(ts))
    }
}

fn ampm(hour: i32, min: i32) -> String {
    let suffix = if hour >= 12 { "PM" } else { "AM" };
    let h12 = match hour % 12 {
        0 => 12,
        n => n,
    };
    format!("{h12}:{min:02} {suffix}")
}

fn local_tm(ts: i64) -> Option<libc::tm> {
    let mut tm = unsafe { std::mem::zeroed() };
    let t = ts as libc::time_t;
    let ptr = unsafe { libc::localtime_r(&t, &mut tm) };
    if ptr.is_null() {
        None
    } else {
        Some(tm)
    }
}

fn start_of_local_day(now: i64) -> i64 {
    let Some(tm) = local_tm(now) else {
        return now - (now % 86400);
    };
    let mut start = tm;
    start.tm_hour = 0;
    start.tm_min = 0;
    start.tm_sec = 0;
    start.tm_isdst = -1;
    let t = unsafe { libc::mktime(&mut start) };
    if t < 0 {
        now - (now % 86400)
    } else {
        t as i64
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    let result = match key {
        "low-power-mode" => set_low_power_mode(next),
        "usage-period" => set_usage_period(next),
        "slightly-dim-display-on-battery" | "reduce-brightness" => {
            privileged_pmset(&["-b", "lessbright", if next == "on" { "1" } else { "0" }])
        }
        "prevent-sleep-on-power-adapter" => {
            privileged_pmset(&["-c", "sleep", if next == "on" { "0" } else { "1" }])
        }
        "put-hard-disks-to-sleep" => set_source_flag("disksleep", next, "10", "0"),
        "wake-for-network-access" | "wake-for-network" => {
            if next == "on" || next == "off" {
                privileged_pmset(&["-a", "womp", if next == "on" { "1" } else { "0" }])
            } else {
                set_source_flag("womp", next, "1", "0")
            }
        }
        "optimize-video-streaming-on-battery" => Err(Error::Unsupported(
            "optimize-video-streaming-on-battery store not trapped",
        )),
        "power-nap" => privileged_pmset(&["-a", "powernap", if next == "on" { "1" } else { "0" }]),
        "optimized-charging" => optimized_charging_set(next == "on"),
        _ => Err(Error::Unsupported("battery field")),
    };
    invalidate_status();
    result
}

#[cfg(test)]
mod tests {
    use super::{
        health_token, percent_from, pmset_flag, pmset_u64, source_mode, usage_history_for, LAST_10,
        LAST_24,
    };

    #[test]
    fn parses_pmset_flags_and_minutes() {
        let text = "lowpowermode         0\n powernap             1\n displaysleep         60\n";
        assert!(!pmset_flag(text, "lowpowermode"));
        assert!(pmset_flag(text, "powernap"));
        assert_eq!(pmset_u64(text, "displaysleep"), Some(60));
    }

    #[test]
    fn parses_capacity_percent_strings() {
        assert_eq!(percent_from(&plist::Value::String("84%".into())), Some(84));
        assert_eq!(percent_from(&plist::Value::Integer(100.into())), Some(100));
    }

    #[test]
    fn maps_health_and_low_power_picker() {
        assert_eq!(health_token("Good"), "normal");
        assert_eq!(health_token("Service Recommended"), "service-recommended");
        assert_eq!(source_mode(false, false), "never");
        assert_eq!(source_mode(true, false), "only-on-battery");
        assert_eq!(source_mode(false, true), "only-on-power-adapter");
        assert_eq!(source_mode(true, true), "always");
    }

    #[test]
    fn usage_history_matches_powerlog_graphs() {
        let hours = usage_history_for(LAST_24).expect("24h PowerLog");
        assert_eq!(hours.period, LAST_24);
        assert_eq!(hours.screen_on.len(), 24);
        assert_eq!(hours.screen_on_max, 60);
        assert!(hours.battery_level.len() >= 20);
        assert!(hours.battery_level.iter().any(|bar| bar.value > 0));
        assert!(hours.last_charged_to.unwrap_or(0) >= 99);
        assert!(hours.last_charged_line.starts_with("Last charged to"));
        let days = usage_history_for(LAST_10).expect("10d PowerLog");
        assert_eq!(days.screen_on.len(), 10);
        assert_eq!(days.battery_level.len(), 10);
        assert!(days.screen_on.iter().any(|bar| bar.minutes > 0));
    }
}
