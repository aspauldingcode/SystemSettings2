//! Date & Time — timezone GET plus the 24-hour toggle trapped on
//! Tahoe 26.5.1 (`AppleICUForce24HourTime`, see `docs/re/date-time.md`).
//! Automatic time / timezone writes need administrator authorization.

use crate::user_store::output;
use crate::{notify, prefs, Error, Result};

const FORCE_24: &str = "AppleICUForce24HourTime";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateTimeStatus {
    pub timezone: String,
    pub clock: String,
    pub twenty_four_hour: bool,
    pub set_time_automatically: bool,
    pub set_timezone_automatically: bool,
}

pub fn get() -> Result<DateTimeStatus> {
    let timezone = std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|path| {
            path.to_string_lossy()
                .rsplit("zoneinfo/")
                .next()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "unknown".into());
    let clock = output("/bin/date", &["+%Y-%m-%d %H:%M %Z"]).unwrap_or_default();
    Ok(DateTimeStatus {
        timezone,
        clock: clock.trim().to_owned(),
        // Unset = 12-hour on this US host (Settings AX switch off).
        twenty_four_hour: prefs::get_bool(FORCE_24)?.unwrap_or(false),
        set_time_automatically: true,
        set_timezone_automatically: true,
    })
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "24-hour-time" => {
            prefs::set_bool(FORCE_24, parse_on_off(next)?)?;
            notify::post("AppleTimePreferencesChangedNotification")
        }
        "timezone" | "set-time-automatically" | "set-timezone-automatically" | "clock" => {
            Err(Error::Unsupported(
                "systemsetup timezone / automatic time writes need administrator authorization",
            ))
        }
        _ => Err(Error::Unsupported("date-time field")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_four_hour_absent_is_off() {
        // Host baseline after restore: key unset → 12-hour.
        let status = get().expect("date-time get");
        assert!(!status.twenty_four_hour);
        assert!(status.timezone.contains("Los_Angeles"));
    }
}
