# Screen Time

Status: **writable App & Website Activity + Share across devices** on macOS
Tahoe 26.5.1 (25F80), 2026-09-04. Nested App Limits / Downtime / Always
Allowed / Content & Privacy editors still have no Settings write API in the
crate; they read ScreenTimeAgent Core Data.

## Installed extension and catalog

- appex: `/System/Library/ExtensionKit/Extensions/ScreenTimePreferencesExtension.appex`
- bundle: `com.apple.Screen-Time-Settings.extension`
- URL: `x-apple.systempreferences:com.apple.Screen-Time-Settings.extension`

## Live pane (injected AX)

`artifacts/view-dumps/screen-time-main-1788424623.txt` — Screen Time **off**:

There is **no** top-level Screen Time master switch. Body:

- Intro `AppWebsiteOffInfoString`
- **Limit Usage:** App & Website Activity, Screen Distance
- **Communication:** Communication Limits, Communication Safety
- **Restrictions:** Content & Privacy
- **Share across devices** `AXSwitch` `id=Share across devices`
- **Lock Screen Time Settings** `AXSwitch`
- Help

Enabling Screen Time on Tahoe is **App & Website Activity**.

## Write path (trapped)

Unsigned processes get `NSCocoaErrorDomain` 4097
`com.apple.ScreenTimeAgent.private`. The Settings appex has
`com.apple.private.screen-time`. On this SIP-off host an ad-hoc signed helper
(`crates/system-settings-core/native/stmgmt.rs`) reaches the same
`STManagementState` API Settings uses.

| Control | API | Store |
| --- | --- | --- |
| App & Website Activity | `STManagementState setScreenTimeEnabled:error:` | `ZSCREENTIMESETTINGS.ZSCREENTIMEENABLED` + `ZUSERDEVICESTATE.ZSCREENTIMEENABLED` |
| Share across devices | `setScreenTimeSyncingEnabled:completionHandler:` | `ZCLOUDSYNCENABLED` on settings + local user-device state |
| Lock Screen Time Settings | `setRestrictionsPasscode:completionHandler:` / `clearRestrictionsPasscodeWithError:` | `ZCOREORGANIZATIONSETTINGS.ZPASSCODE*` |

`screenTimeState` / `screenTimeSyncState` completion integers on this host:

- `1` = off
- `2` = on

`isAppAndWebsiteActivityEnabledWithCompletionHandler:` matches
`ZSCREENTIMEENABLED`. There is **no** `isScreenTimeEnabled` selector.

Trap 2026-09-04 (restored off):

- enable YES → settings `1|1`, user-device `1|0|1`, `screenTimeState=2`,
  `appWebsite=1`. Enabling also turns cloud sync on.
- enable NO → both rows `0|0`, state `1`.
- sync-only YES while Screen Time off → settings `0|1`, `syncState=2`,
  `appWebsite=0`. sync NO → `0|0`.

Do **not** write the SQLite files. `ss2-stmgmt` is the commit path.

## Reads

`$DARWIN_USER_DIR/com.apple.ScreenTimeAgent/Store/RMAdminStore-Local.sqlite`

Additional local-user org columns used for the nested pages:

- `ZISEYERELIEFENABLED` — Screen Distance (Face ID iPhone/iPad; off on this Mac)
- `ZCOMMUNICATIONPOLICY` / `ZCOMMUNICATIONWHILELIMITEDPOLICY` — 0 on this host
- communication-safety flags
- `ZBLUEPRINTUSAGELIMIT` / `ZDOWNTIME` / `ZAPPEXCEPTION` / `ZBLUEPRINT` lists

Screen Distance has no `STManagementState` setter. `MOEyeReliefSettingsGroup`
is a ManagedSettings client store, not the Settings organization row.

## Slint / ss2

Main page matches the live groups. Nested pages open App & Website Activity
(writable toggle), Screen Distance, Communication, Content & Privacy, and
the activity children (App Limits / Downtime / Always Allowed) when activity
is on.

```
ss2 set screen-time app-website-activity on
ss2 set screen-time share-across-devices on
ss2 set screen-time lock-passcode 1234
ss2 set screen-time lock-settings off
```

Home on this machine is **all off**. Restore after probes.
