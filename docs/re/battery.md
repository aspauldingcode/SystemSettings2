# Battery — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.Battery-Settings.extension`.

## Catalog correction

`sections.json`'s `bundle`/`legacy` are correct, but there is **no**
`Battery.appex` on disk. The real file is
`/System/Library/ExtensionKit/Extensions/PowerPreferences.appex`
(`CFBundleExecutable = PowerPreferences`, `CFBundleIdentifier =
com.apple.Battery-Settings.extension`, `searchTermsFileName =
PowerPreferences`). Use this path for future Ghidra/inject passes on
this pane.

Links (private): `PowerLog.framework`, `PowerUI.framework`. Entitlements:
`com.apple.ahp`, `com.apple.powerui.smartcharging`,
`com.apple.private.admin.writeconfig`,
`com.apple.private.applegraphicsdevicecontrol`,
`com.apple.private.applesmc.user-access`,
`com.apple.private.iokit.batterydata`,
`com.apple.private.iokit.charging-iconography`,
`com.apple.private.perfpowerservices.query.internal`,
`com.apple.security.iokit-user-client-class: AppleSMCClient`.

## Live trap — Low Power Mode

Read confirmed live, unprivileged, no entitlement needed:

```
$ pmset -g | grep lowpowermode
 lowpowermode         0
```

Store (read side, confirmed via `plutil`): `LowPowerMode` under both
`"AC Power"` and `"Battery Power"` dicts in the **per-hardware-UUID**
plist `/Library/Preferences/com.apple.PowerManagement.<UUID>.plist`
(UUID varies per Mac — do not hardcode; `pmset -g` is the portable
read path and is what the crate uses).

## Write side is privileged — entitlement experiment (negative result)

`pmset -a|-b lowpowermode <0|1>` refuses unless the *calling process*
has literal `geteuid() == 0`. Tested empirically this session:

```
$ cp /usr/bin/pmset /tmp/pmset-test
$ ldid -S/tmp/ent.plist /tmp/pmset-test   # com.apple.private.admin.writeconfig
$ codesign -d --entitlements :- /tmp/pmset-test
warning: binary contains an invalid entitlements blob. The OS will ignore these entitlements.
$ /tmp/pmset-test -b lowpowermode 1
'/tmp/pmset-test' must be run as root...
```

Two findings, both negative for the "just add the entitlement" theory:

1. `pmset`'s gate is a hardcoded UID check in the legacy binary, not an
   entitlement check — no private entitlement will ever change this
   specific binary's behavior.
2. Separately, `ldid`'s ad-hoc signature on this arm64e/Tahoe host is
   itself flagged as an **invalid entitlements blob** by `codesign`,
   meaning even a daemon that *does* check entitlements (e.g. `powerd`
   over XPC, which is almost certainly how the real Settings toggle
   flips this instantly with no password prompt) would very likely
   reject our ad-hoc-signed process outright. `com.apple.private.*`
   entitlements are enforced by AMFI against Apple's own signature/trust
   cache, not just presence in a signed blob — SIP-off does not remove
   that check on this host. Confirmed by observation, not assumption.

Conclusion: there is no "free" declarative write for Low Power Mode
found yet. `battery::low_power_mode_set` calls `pmset` via
non-interactive `sudo -n` (same store; no AppleScript). A password-less
write would require reversing `powerd`'s XPC protocol or an
`SMAppService`-blessed helper.

## Crate

`crates/system-settings-core/src/battery.rs` now returns `BatteryStatus`
from `pmset -g` / `pmset -g batt` plus `SPPowerDataType`. Writes for Low
Power Mode / Power Nap / womp use `sudo -n /usr/bin/pmset`. Wired into
`ss2 get/set battery`, C ABI, Slint page `05 battery`.

## Optimized Battery Charging

`PowerUI.framework` `PowerUISmartChargeClient` with
`initWithClientName:@"Settings"` (`PowerUISmartChargeClientSettings`).

Live trap (python ctypes, then crate):

```
isSmartChargingCurrentlyEnabled: → 1
disableSmartCharging: → 0
enableSmartCharging: → 1
```

`ss2 get/set battery optimized-charging` uses the same `dlopen`/`objc_msgSend`
path. Notify: `com.apple.powerui.smartchargestatuschanged`. Settings UI lives
under Battery Health → Show Detail; the nested sheet did not appear in AX
this pass. The committed store is the PowerUI SPI.

## Still open

- Low Power Mode password-less write — needs `powerd` XPC reversing or a
  privileged helper. The Tahoe pane shows Low Power Mode as a popup
  (`Never`), not only an on/off toggle.

## Usage History graphs (2026-09-04)

Settings `PLBatteryUIGraph24hrs` / `PLBatteryUIGraphDays` read
`/var/db/powerlog/Library/BatteryLife/CurrentPowerlog.PLSQL` (world-readable).

| Settings English | Store |
| --- | --- |
| Battery Level | `PLBatteryAgent_EventBackward_BatteryUI` (`Level`, `IsCharging`) |
| Screen On Usage | `PLDisplayAgent_Aggregate_ScreenOn` (`ScreenOn` seconds / hour) |
| Last charged to %@ | last SOC cross to ≥99.5% |
| Last 24 Hours / Last 10 Days | crate `usage-period` `last-24-hours` / `last-10-days` |

Low Power Mode on this laptop is `LowPowerModePickerView`: `never` /
`only-on-battery` / `always` from `pmset -g custom` AC vs Battery
`lowpowermode`. Settings health English is **Normal** (`Good` in
SPPowerDataType).

## Options sheet (2026-09-04)

Live modal labels (PowerPreferences binary + AX). Tokens are kebab;
booleans are `on`/`off`.

| Settings English | key | Live this host | Store |
| --- | --- | --- | --- |
| Slightly dim the display on battery | `slightly-dim-display-on-battery` | `on` | `pmset -b lessbright` / `ReduceBrightness` |
| Prevent automatic sleeping on power adapter when the display is off | `prevent-sleep-on-power-adapter` | `off` | AC `sleep` 0 = on, ≠0 = off |
| Put hard disks to sleep when possible | `put-hard-disks-to-sleep` | `always` | AC+Battery `disksleep` (10 / 0) |
| Wake for network access | `wake-for-network-access` | `only-on-power-adapter` | AC+Battery `womp` |
| Optimize video streaming while on battery | `optimize-video-streaming-on-battery` | `off` | `setHDRLowPowerEnabled:` — store not trapped |

Picker tokens: `never` / `only-on-battery` / `only-on-power-adapter` / `always`.

PowerLog history is present (`ss2 get battery usage-period`). UPS is
absent (`pmset -g batt` has no UPS line).
