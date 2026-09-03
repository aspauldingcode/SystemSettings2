# Sound

Status: **in progress, verified read-only slice** on macOS Tahoe 26.5.1
(25F80), 2026-09-03. This is not 100%: write paths, the Output tab's
conditional controls, alert-device routing, and in-appex dynamic tracing remain.

## Installed extension

- `/System/Library/ExtensionKit/Extensions/Sound.appex`
- bundle: `com.apple.Sound-Settings.extension`
- executable: universal `x86_64` + `arm64e`
- cloud store identifier: `com.apple.cloudsettings.sound`
- legacy bundle: `com.apple.preference.sound`
- frameworks: CoreAudio, AudioToolbox, AVRouting, IOKit, CloudSettings
- entitlements include system-wide AVFoundation device access, output-device
  selection, audio interprocess taps, and NVRAM write access.

`Sound.searchTerms` has six indexed groups: effects, volume, mute, input,
balance, and output.

## Live injected observation

The arm64e ObjC observer loaded into real System Settings as PID 67754. Its
host AX walk crossed the ExtensionKit remote surface and is preserved at:

- `artifacts/view-dumps/sound-main-1788422308.txt`
- `artifacts/view-dumps/sound-final-1788423042.txt` (final unchanged-state check)

Live controls and values:

- Alert sound: `Boop` (`AlertSoundPicker`), plus Play sound
- Play sound effects through: `Selected Sound Output Device`
  (`AlertDevicePicker`)
- Alert volume: `1` in AX / `100` from system volume settings
- Play sound on startup: off (`BootChimeCheckbox`)
- Play user interface sound effects: on (`SoundEffectsCheckbox`)
- Play feedback when volume is changed: off
  (`VolumeKeyFeedbackCheckbox`)
- Output & Input tab: Input selected
- Input devices: `MacBook Air Microphone` (Built-in), `STARDUST Microphone`
  (Continuity Camera)
- Input volume: `0.1490196` in AX / `15` from system volume settings
- Input level meter

The static binary also names conditional Output controls for source, volume,
mute and balance, and conditional input noise reduction. They are catalogued
but not claimed implemented without a live matching device/control state.

## Stores and read paths

- Volume state: Standard Additions `get volume settings`, backed by system
  audio APIs. Session read: output 6, input 15, alert 100, output not muted.
- Device inventory/defaults: CoreAudio registry via
  `system_profiler SPAudioDataType -json`. Default input was MacBook Air
  Microphone; default output was MacBook Air Speakers.
- Startup sound: IOKit NVRAM `StartupMute`; raw `%01`, matching the off switch.
- UI effects: global `com.apple.sound.uiaudio.enabled`; absent means enabled,
  matching the on switch.
- Volume feedback: global `com.apple.sound.beep.feedback`; absent means
  disabled, matching the off switch.
- Alert sound: global `com.apple.sound.beep.sound`; absent selects the platform
  default Boop, matching AX.
- Alert volume: global `com.apple.sound.beep.volume` was absent; live system
  audio API reported 100, matching AX 1.0.

`com.apple.soundpref` did not exist on this host. Global Sound keys were absent
except unrelated `com.apple.sound.beep.flash = 0`.

## Static symbols

The extension imports `AudioObjectGetPropertyData`,
`AudioObjectSetPropertyData`, CoreAudio property listeners,
`AudioServicesGetProperty`/`AudioServicesSetProperty`,
`CFPreferencesCopyValue`/`CFPreferencesSetValue`, and IOKit. ObjC names include
`AppleSound_SoundSettings`, `AppleSound_AudioDeviceMgr`,
`setAlertSoundPath:`, `setAlertSoundVolume:`, `setDefaultInputDevice:`,
`setDefaultOutputDevice:`, `setMainVolume:`, `setMute:`, `setBalance:`,
`setPlayVolumeKeyFeedback:`, and `setBootChimeMuted:`.

Notifications include `com.apple.sound.inputDeviceChanged`,
`outputDeviceChanged`, `alertVolumeChanged`, `outputVolumeChanged`,
`outputBalanceChanged`, `muteChanged`, and
`com.apple.sound.settingsChangedNotification`.

## Tool blockers

- GhidraVibe health succeeded, but its analysis endpoint at
  `127.0.0.1:8089` refused the connection. Static strings/imports were used.
- The original Swift recursive observer build crashed System Settings with an
  arm64e PAC violation because `clang` performed the final Swift object link.
  Commit `5cf6072` moved the final link to `xcrun swiftc`; repeated injection
  now loads successfully and emits recursive SwiftUI plus AX dumps.
- agent-device opened the pane, but snapshot and semantic press requests timed
  out. No probe mutation was confirmed, so no preference value was changed.
- The Sound appex is visible as a separate process. ExtensionKit/Frida attach
  was not retried after the previously established attach denial.

## Core surface

`system-settings-core::sound::get()` is pure Rust and read-only. It reports
alert/input/output volumes, mute state, Sound toggles, default devices, and
CoreAudio device inventory. `ss2 get sound` and the Slint `sound` page expose
that state. No Sound setter is implemented or implied.
