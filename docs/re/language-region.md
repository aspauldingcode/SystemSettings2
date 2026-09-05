# Language & Region

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/Localization.appex`

## Live pane (inject)

| Settings English | Public key | Tokens | Store |
| --- | --- | --- | --- |
| Preferred Languages | `languages` | GET | `AppleLanguages` (mutation withheld — relaunches session) |
| Region | `locale` | GET | `AppleLocale` `en_US` |
| Calendar | `calendar` | GET `gregorian` | live popup Gregorian |
| Temperature | `temperature` | `celsius` / `fahrenheit` | `AppleTemperatureUnit` (`Celsius` / `Fahrenheit`). Unset = `fahrenheit` (AX Fahrenheit selected) |
| Measurement system | `measurement` | `metric` / `us` / `uk` | `AppleMetricUnits` + `AppleMeasurementUnits` (`Centimeters` / `Inches`). Unset = `us` (AX US selected). UK = metric + Inches |
| First day of week | `first-day-of-week` | `sunday` … `saturday` | `AppleFirstWeekday` `{gregorian: 1…7}`. Unset = `sunday` |
| Date format | `date-format` | `m-d-yy` … `yyyy-mm-dd` | `AppleICUDateFormatStrings.1` ICU short. Crate write `d/M/yy` → Settings AX **19/8/26**. Unset = `m-d-yy` (AX 8/19/26) |
| Number format | `number-format` | `comma-dot` / `dot-comma` / `space-dot` / `space-comma` | `AppleICUNumberSymbols` (`0`/`10` decimal, `1`/`17` grouping). `IPNumberFormat.setFormat:` writes this; unset = `comma-dot` (AX **1,234,567.89**). `dot-comma` = AX **1.234.567,89**. Space pair grouping is U+202F |
| Live Text | `live-text` | `on` / `off` | `AppleLiveTextEnabled` (Localization `LiveTextToggle`). Unset = on |

Binary strings: `AppleFirstWeekday`, `AppleLiveTextEnabled`,
`AppleTemperatureUnitPreferencesChangedNotification`.
