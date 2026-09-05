# Sound

Status: **alert sound picker implemented** on macOS Tahoe 26.5.1 (25F80),
2026-09-04. Selection writes `NSGlobalDomain` `com.apple.sound.beep.sound`
and previews with `AudioServicesPlayAlertSound`, matching Settings.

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

- Volume state: CoreAudio `vmvc` / `volm` / `mute` on the default
  devices (`setMainVolume:` / `setMute:`). Alert volume is global
  `com.apple.sound.beep.volume` (`setAlertSoundVolume:`). Session read:
  output 6, input 15, alert 100, output not muted.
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

`system-settings-core::sound` reads volumes, mute, Sound toggles, default
devices, and CoreAudio inventory. Alert sound is writable:

- Live `AlertSoundPicker` names (2026-09-04 dump
  `popup-id-AlertSoundPicker-1788535086-swiftui.txt`): Boop, Breeze, Bubble,
  Crystal, Funky, Heroine, Jump, Mezzo, Pebble, Pluck, Pong, Sonar, Sonumi,
  Submerge.
- Absent `com.apple.sound.beep.sound` = **Boop** (platform default). `set
  alert-sound Boop` removes the key.
- `/Library/Audio/Sounds/Alerts` is empty on this host. Tahoe picker titles
  are the `en` values in Sound.appex `AlertSounds.loctable` for the classic
  `/System/Library/Sounds` files: Tink→Boop, Blow→Breeze, Pop→Bubble,
  Glass→Crystal, Funk→Funky, Hero→Heroine, Frog→Jump, Basso→Mezzo,
  Bottle→Pebble, Purr→Pluck, Morse→Pong, Ping→Sonar, Sosumi→Sonumi,
  Submarine→Submerge. The crate writes those paths.
- Preview uses `AudioServicesCreateSystemSoundID` +
  `AudioServicesPlayAlertSound` (alert volume). Boop uses
  `kSystemSoundID_UserPreferredAlert` (`0x1000`). Settings Play sound is
  `play-alert`.
- Notify: `com.apple.sound.settingsChangedNotification`.

`ss2 set sound alert-sound Breeze` and the Slint Cycle row both set + preview.
Restore Boop after probes.

## Output & Input device selection

Live Settings (`InputOutputTab`, dump `sound-final-1788423042.txt`): Output /
Input tabs, `InputSourceTable` outline with Name + Type, then the volume
slider for that tab. Clicking a row calls `AppleSound_AudioDeviceMgr`
`setDefaultOutputDevice:` / `setDefaultInputDevice:`, which is
`AudioObjectSetPropertyData` on `kAudioHardwarePropertyDefaultOutputDevice`
(`dOut`) / `DefaultInputDevice` (`dIn `).

The crate lists visible CoreAudio devices (skips `hidn` / aggregate helpers)
and writes those selectors. Transport labels match the Type column
(Built-in, Bluetooth, USB, …). Notify
`com.apple.sound.outputDeviceChanged` / `inputDeviceChanged` plus
`settingsChangedNotification`.

Slint: Sound → Output and Sound → Input (Enter), not a flat unlabeled dump.
`ss2 set sound default-output "MacBook Air Speakers"`. Restore the live
default (this host often OpenRun Pro by Shokz) after probes.
