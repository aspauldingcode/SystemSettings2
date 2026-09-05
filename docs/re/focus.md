# Focus — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.Focus-Settings.extension`.

## Static and entitlement map

The on-disk bundle is `FocusSettingsExtension.appex`. It links private
DoNotDisturb, FocusSettingsUI and Settings frameworks. Its entitlement
set precisely describes the service API boundary: request/modify/update
rights for mode configurations, settings, state and assertions are
limited to Apple client identifiers including
`com.apple.Focus-Settings.extension` and
`com.apple.focussettingsui.activity-config`. It also has private
DoNotDisturb storage and Calendar/Contacts TCC allow-list access.

GhidraVibe analysis remained unavailable; linkage, entitlements, search
resources, injected views and live stores were used instead.

## Injected live view

Real System Settings was launched with both arm64e observers.
`focus-main-1788421436-swiftui.txt` captured the complete top-level
remote AX surface:

- Do Not Disturb
- Driving
- Gaming
- Reduce Interruptions
- School
- Sleep — On
- Add Focus…
- Share across devices — On
- Focus status — On

Personal and Work exist in the store with `visibility = 1` and are not
shown in this top-level AX list. This confirms that store visibility is
not equivalent to existence.

## Stores

`~/Library/DoNotDisturb/DB/ModeConfigurations.json` contains eight mode
records. Each includes identifiers, display metadata, visibility,
triggers, lock-screen dimming, app-badge suppression, intelligent
management and secure-data flags.

`Assertions.json` contains the active assertion. During observation it
named `com.apple.sleep.sleep-mode`, matching the injected AX text
`Sleep, On` exactly.

`Settings.sqlite` is a Core Data store for per-mode Focus Filters:
applications, focus modes and per-mode settings/actions. Its schema was
captured with `sqlite3`; it is not used for active mode state.

## Crate/UI

`system-settings-core::focus` parses the two JSON stores with pure-Rust
`serde_json` and exposes mode metadata, trigger counts and the active
assertion. `ss2 get focus` returned eight modes and active Sleep, matching
the injected pane. Slint page `08 focus` is crate-backed.

Mode visibility, lock-screen dimming, badge hiding, and existing
`DNDModeConfigurationScheduleTrigger.enabledSetting` writes go to
`ModeConfigurations.json` (`visible:` / `dims-lock-screen:` /
`hide-badges:` / `schedule:<mode-id>` `on`/`off`). Store ints are 0/2
(or visibility 0=shown, 1=hidden). Share-across-devices stays GET
(CloudKit `accountStatus`).

## Still open

- Activate/deactivate mode through `DNDModeAssertionService`
  (`takeModeAssertionWithDetails:error:` /
  `invalidateActiveModeAssertionWithError:`). Unsigned client gets
  `BSServiceConnectionErrorDomain` Code=3 (XPC). Settings client id
  `com.apple.Focus-Settings.extension` is entitlement-gated. No assertion
  was left behind after the probe.
- Add/delete/customize modes
- People/apps allow/silence lists and breakthrough urgency
- Creating new schedule triggers (enable existing ones is shipped)
- Focus Status per-app permission store
- Focus Filters encoded Core Data actions
