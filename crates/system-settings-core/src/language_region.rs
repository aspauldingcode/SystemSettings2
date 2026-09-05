//! Language & Region — locale GET plus user-plist leftovers trapped on
//! Tahoe 26.5.1 (`docs/re/language-region.md`). Date/number formats write
//! `AppleICUDateFormatStrings` / `AppleICUNumberSymbols`. Preferred-language
//! list mutation is withheld (relaunches the session).

use crate::prefs;
use crate::user_store::output;
use crate::{notify, Error, Result};

const TEMPERATURE: &str = "AppleTemperatureUnit";
const METRIC: &str = "AppleMetricUnits";
const MEASUREMENT: &str = "AppleMeasurementUnits";
const FIRST_WEEKDAY: &str = "AppleFirstWeekday";
const LIVE_TEXT: &str = "AppleLiveTextEnabled";
const DATE_FORMATS: &str = "AppleICUDateFormatStrings";
const NUMBER_SYMBOLS: &str = "AppleICUNumberSymbols";
/// Narrow no-break space — Settings / `IPNumberFormat` grouping for the space pair.
const NNBSP: &str = "\u{202f}";

/// Settings English temperature radios.
pub const TEMPERATURE_UNITS: &[&str] = &["celsius", "fahrenheit"];
/// Settings English measurement radios (Metric / US / UK).
pub const MEASUREMENT_SYSTEMS: &[&str] = &["metric", "us", "uk"];
/// Settings English first-day popup (`AppleFirstWeekday.gregorian`).
pub const FIRST_WEEKDAYS: &[(&str, i32)] = &[
    ("sunday", 1),
    ("monday", 2),
    ("tuesday", 3),
    ("wednesday", 4),
    ("thursday", 5),
    ("friday", 6),
    ("saturday", 7),
];
pub const FIRST_WEEKDAY_TOKENS: &[&str] = &[
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];
/// Settings Date format popup (live AX examples 8/19/26 … 2026-08-19).
/// Store is ICU short pattern in `AppleICUDateFormatStrings.1`.
pub const DATE_FORMATS_PUBLIC: &[(&str, &str)] = &[
    ("m-d-yy", "M/d/yy"),
    ("d-m-yy", "d/M/yy"),
    ("m-d-yyyy", "M/d/yyyy"),
    ("dd-mm-yyyy", "dd/MM/yyyy"),
    ("dd-mm-yyyy-dot", "dd.MM.yyyy"),
    ("dd-mm-yyyy-dash", "dd-MM-yyyy"),
    ("yyyy-m-d", "yyyy/M/d"),
    ("yyyy-mm-dd-dot", "yyyy.MM.dd"),
    ("yyyy-mm-dd", "yyyy-MM-dd"),
];
pub const DATE_FORMAT_TOKENS: &[&str] = &[
    "m-d-yy",
    "d-m-yy",
    "m-d-yyyy",
    "dd-mm-yyyy",
    "dd-mm-yyyy-dot",
    "dd-mm-yyyy-dash",
    "yyyy-m-d",
    "yyyy-mm-dd-dot",
    "yyyy-mm-dd",
];
/// Settings Number format popup (`IPNumberFormat` / `AppleICUNumberSymbols`).
/// Tokens name grouping then decimal. Unset = locale `comma-dot` on this host.
/// Store keys: `0`/`10` decimal, `1`/`17` grouping.
pub const NUMBER_FORMATS: &[(&str, &str, &str)] = &[
    ("comma-dot", ".", ","),
    ("dot-comma", ",", "."),
    ("space-dot", ".", NNBSP),
    ("space-comma", ",", NNBSP),
];
pub const NUMBER_FORMAT_TOKENS: &[&str] = &["comma-dot", "dot-comma", "space-dot", "space-comma"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageRegionStatus {
    pub locale: String,
    pub languages: String,
    pub temperature: String,
    pub measurement: String,
    pub first_day_of_week: String,
    pub live_text: bool,
    pub calendar: String,
    pub date_format: String,
    pub number_format: String,
}

pub fn get() -> Result<LanguageRegionStatus> {
    Ok(LanguageRegionStatus {
        locale: prefs::get_string("AppleLocale")?.unwrap_or_else(|| "en_US".into()),
        languages: language_list(),
        temperature: temperature_token()?,
        measurement: measurement_token()?,
        first_day_of_week: first_weekday_token()?,
        // Unset = on (Settings AX switch value=1 on this host).
        live_text: prefs::get_bool(LIVE_TEXT)?.unwrap_or(true),
        calendar: "gregorian".into(),
        date_format: date_format_token()?,
        number_format: number_format_token()?,
    })
}

fn language_list() -> String {
    output(
        "/usr/bin/defaults",
        &["read", "NSGlobalDomain", "AppleLanguages"],
    )
    .unwrap_or_else(|| "(en-US)".into())
    .lines()
    .map(str::trim)
    .filter(|line| line.contains("en") || line.contains("-"))
    .take(3)
    .collect::<Vec<_>>()
    .join(" ")
}

fn temperature_token() -> Result<String> {
    Ok(match prefs::get_string(TEMPERATURE)?.as_deref() {
        Some(raw) if raw.eq_ignore_ascii_case("celsius") => "celsius".into(),
        Some(raw) if raw.eq_ignore_ascii_case("fahrenheit") => "fahrenheit".into(),
        // Unset follows the United States locale default (live AX Fahrenheit).
        _ => "fahrenheit".into(),
    })
}

fn measurement_token() -> Result<String> {
    let metric = prefs::get_bool(METRIC)?.unwrap_or(false);
    let units = prefs::get_string(MEASUREMENT)?;
    Ok(match (metric, units.as_deref()) {
        (true, Some("Inches")) => "uk".into(),
        (true, _) => "metric".into(),
        (false, _) => "us".into(),
    })
}

fn first_weekday_token() -> Result<String> {
    let n = prefs::get_dict_i32(FIRST_WEEKDAY, "gregorian")?.unwrap_or(1);
    Ok(FIRST_WEEKDAYS
        .iter()
        .find(|(_, value)| *value == n)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| "sunday".into()))
}

fn date_format_token() -> Result<String> {
    let raw = prefs::get_dict_string(DATE_FORMATS, "1")?;
    Ok(match raw.as_deref() {
        Some(pattern) => DATE_FORMATS_PUBLIC
            .iter()
            .find(|(_, icu)| *icu == pattern)
            .map(|(token, _)| (*token).to_string())
            .unwrap_or_else(|| "m-d-yy".into()),
        // Unset follows United States locale (live AX 8/19/26).
        None => "m-d-yy".into(),
    })
}

fn number_format_token() -> Result<String> {
    let decimal = prefs::get_dict_string(NUMBER_SYMBOLS, "0")?;
    let grouping = prefs::get_dict_string(NUMBER_SYMBOLS, "1")?;
    Ok(match (decimal.as_deref(), grouping.as_deref()) {
        (None, None) => "comma-dot".into(),
        (Some(decimal), Some(grouping)) => NUMBER_FORMATS
            .iter()
            .find(|(_, dec, grp)| *dec == decimal && *grp == grouping)
            .map(|(token, _, _)| (*token).to_string())
            .unwrap_or_else(|| "comma-dot".into()),
        _ => "comma-dot".into(),
    })
}

fn set_number_format(token: &str) -> Result<()> {
    let (decimal, grouping) = NUMBER_FORMATS
        .iter()
        .find(|(name, _, _)| *name == token)
        .map(|(_, decimal, grouping)| (*decimal, *grouping))
        .ok_or(Error::Unsupported("number-format"))?;
    if token == "comma-dot" {
        // Locale default: Settings / IPNumberFormat.setFormat: removes the dict.
        prefs::remove(NUMBER_SYMBOLS)?;
    } else {
        prefs::set_dict_strings(
            NUMBER_SYMBOLS,
            &[
                ("0", decimal),
                ("1", grouping),
                ("10", decimal),
                ("17", grouping),
            ],
        )?;
    }
    notify::post("AppleNumberPreferencesChangedNotification")
}

fn set_date_format(token: &str) -> Result<()> {
    let icu = DATE_FORMATS_PUBLIC
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, pattern)| *pattern)
        .ok_or(Error::Unsupported("date-format"))?;
    // Medium/long/full stay locale-shaped; Settings AX reads short (1).
    prefs::set_dict_strings(
        DATE_FORMATS,
        &[
            ("1", icu),
            ("2", "MMM d, y"),
            ("3", "MMMM d, y"),
            ("4", "EEEE, MMMM d, y"),
        ],
    )?;
    notify::post("AppleDatePreferencesChangedNotification")
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_temperature(token: &str) -> Result<()> {
    let store = match token {
        "celsius" => "Celsius",
        "fahrenheit" => "Fahrenheit",
        _ => return Err(Error::Unsupported("celsius|fahrenheit")),
    };
    prefs::set_string(TEMPERATURE, store)?;
    notify::post("AppleTemperatureUnitPreferencesChangedNotification")
}

fn set_measurement(token: &str) -> Result<()> {
    match token {
        "metric" => {
            prefs::set_bool(METRIC, true)?;
            prefs::set_string(MEASUREMENT, "Centimeters")?;
        }
        "us" => {
            prefs::set_bool(METRIC, false)?;
            prefs::set_string(MEASUREMENT, "Inches")?;
        }
        "uk" => {
            prefs::set_bool(METRIC, true)?;
            prefs::set_string(MEASUREMENT, "Inches")?;
        }
        _ => return Err(Error::Unsupported("metric|us|uk")),
    }
    notify::post("AppleDatePreferencesChangedNotification")
}

fn set_first_weekday(token: &str) -> Result<()> {
    let n = FIRST_WEEKDAYS
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("first-day-of-week"))?;
    prefs::set_dict_i32(FIRST_WEEKDAY, "gregorian", n)?;
    notify::post("AppleDatePreferencesChangedNotification")
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "temperature" => set_temperature(next),
        "measurement" => set_measurement(next),
        "first-day-of-week" => set_first_weekday(next),
        "date-format" => set_date_format(next),
        "number-format" => set_number_format(next),
        "live-text" => {
            prefs::set_bool(LIVE_TEXT, parse_on_off(next)?)?;
            notify::post("AppleLiveTextEnabled")
        }
        "locale" | "languages" | "calendar" | "region" => Err(Error::Unsupported(
            "language list / region mutation is withheld; it relaunches user sessions",
        )),
        _ => Err(Error::Unsupported("language-region field")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_tokens_are_kebab() {
        for token in TEMPERATURE_UNITS.iter().chain(MEASUREMENT_SYSTEMS) {
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '-'),
                "{token}"
            );
        }
        for (token, n) in FIRST_WEEKDAYS {
            assert!(*n >= 1 && *n <= 7);
            assert!(token.chars().all(|c| c.is_ascii_lowercase()));
        }
    }

    #[test]
    fn host_defaults_match_united_states_ax() {
        let status = get().expect("language get");
        assert!(status.locale.contains("en_US") || status.locale.contains("en-US"));
        assert_eq!(status.temperature, "fahrenheit");
        assert_eq!(status.measurement, "us");
        assert_eq!(status.first_day_of_week, "sunday");
        assert!(status.live_text);
        assert_eq!(status.date_format, "m-d-yy");
        assert_eq!(status.number_format, "comma-dot");
    }

    #[test]
    fn date_format_tokens_are_kebab() {
        for token in DATE_FORMAT_TOKENS {
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{token}"
            );
        }
    }

    #[test]
    fn number_format_tokens_are_kebab() {
        for token in NUMBER_FORMAT_TOKENS {
            assert!(
                token.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{token}"
            );
        }
    }
}
