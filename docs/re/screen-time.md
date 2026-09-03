# Screen Time

Status: **in progress, verified read-only slice** on macOS Tahoe 26.5.1
(25F80), 2026-09-03. This is not 100%: most nested controls and all
service-mediated writes remain unverified.

## Installed extension and catalog

- appex: `/System/Library/ExtensionKit/Extensions/ScreenTimePreferencesExtension.appex`
- bundle: `com.apple.Screen-Time-Settings.extension`
- executable: `ScreenTimePreferencesExtension`
- legacy bundle: `com.apple.preference.screentime`
- extension point: `com.apple.Settings.extension.ui`
- private services: `com.apple.ScreenTimeAgent.settings` and
  `com.apple.ManagedSettingsAgent`

`screen-time.features.json` contains all **949** English keys from all **17**
primary and auxiliary loctables used by the appex and its Screen Time
frameworks. It uses the union of `en` and `en_GB`: Apple omits many
source-identical entries from `en`, while `en_GB` retains those keys. Values
prefer `en` where present. The catalog also preserves every English
`ScreenTime.searchTerms` path and string. It is not truncated.

Loctable counts:

- appex: AppLimits 35, InfoPlist 3, Localizable 385,
  STPTimeAmountPicker 5, Usage 49
- ScreenTime.framework: Localizable 1
- ScreenTimeCore: Localizable 44, RatingProviders 7
- ScreenTimeSettingsUI: Localizable 163, Restrictions 36,
  DowntimeCommunication 21, ScreenTimeCommunication 5
- ScreenTimeUI: BlockingUI Opaque 14, Translucent 14, base 2,
  Localizable 70
- ScreenTimeUICore: Localizable 95

## Live injected observation

The working native arm64e ObjC observer (`libss2_hook.dylib`) loaded into
System Settings PID 50608. The host AX walk crossed the ExtensionKit remote
surface for appex PID 50693:

- `artifacts/view-dumps/screen-time-main-1788424623.txt`

Top-level live controls and values:

- App & Website Activity (navigation)
- Screen Distance (navigation)
- Communication Limits (navigation)
- Communication Safety (navigation)
- Content & Privacy (navigation)
- Share across devices: off (`AXSwitch value=0`)
- Lock Screen Time Settings: off (`AXSwitch value=0`)
- Help

No control was changed. The observer logged no Screen Time preference write.
This capture used the simpler ObjC observer. The Swift recursive observer's
arm64e PAC build was fixed separately by commit `5cf6072`; it was not used for
this Screen Time capture.

## Store evidence and core surface

`lsof` on ScreenTimeAgent PID 86389 identified the local Core Data store:

`$DARWIN_USER_DIR/com.apple.ScreenTimeAgent/Store/RMAdminStore-Local.sqlite`

On this host `$DARWIN_USER_DIR` is the sibling `0` directory of `$TMPDIR`.
The schema directly names:

- `ZSCREENTIMESETTINGS.ZSCREENTIMEENABLED`
- `ZSCREENTIMESETTINGS.ZCLOUDSYNCENABLED`
- `ZUSERDEVICESTATE.ZMANAGEMENTENABLED`
- `ZCOREORGANIZATIONSETTINGS.ZPASSCODE*`
- nested settings, schedules, downtime, limits, exceptions, usage, requests,
  communication policy, communication safety, and Screen Distance state

The live local row reported Screen Time off and cloud sync off. The local
device state reported management off. No organization settings row contained
a passcode. The two latter results match the injected off switches exactly.

`system-settings-core::screen_time::get()` uses pure Rust FFI through
`libc::dlopen`/`dlsym` to load macOS `/usr/lib/libsqlite3.dylib`, then opens
the database with `SQLITE_OPEN_READONLY | SQLITE_OPEN_NOMUTEX`. It has no
bundled SQLite or C build dependency, never invokes ObjC, and never mutates
Core Data. It reports Screen Time enabled, Share Across Devices, settings
lock, and local management state.
`SS2_SCREEN_TIME_DB` is an explicit fixture/diagnostic override; normal path
discovery uses `confstr(_CS_DARWIN_USER_DIR)`, not a username, `TMPDIR`, or a
machine-specific hash.
`ss2 get screen-time` and the Slint `screen-time` page call only this core API.

Writes are not implemented. Static imports, entitlements, and the live process
show that changes are mediated by private ScreenTimeAgent/ManagedSettings
services and authorization rights. Direct SQLite edits would not be the
System Settings commit path.

## Static and dynamic evidence

GhidraVibe `vibe_health` reached the MCP but
`http://127.0.0.1:8089` refused the analysis connection. Static fallback
identified `STPConcreteOptionViewModelBacking` getters/setters for Screen Time
enabled, Share Across Devices, and passcode use, plus
`notifyServerOfScreenTimeEnabled:` and `NSUserDefaults` use.

The appex has private Screen Time, persistence, usage-tracking, managed
settings, CloudKit, and ScreenTimeAgent Mach lookup entitlements. LLDB attached
read-only and mapped the getter symbols, but reopening the already-loaded pane
did not execute them again. It detached without changing process state.
Frida 17.17.0 enumerated the appex but attach was denied for the current user,
so no Frida setter/XPC trace was claimed.

agent-device 0.18.3-wawona.3 and `help workflow` were checked first. Its macOS
open succeeded, but its snapshot attached to Agent Device Runner rather than
System Settings. It was not used for mutation or verification.

## Remaining work

- Inject the observer into the appex itself and dump every nested page, sheet,
  picker, schedule, limit editor, exception list, and passcode flow.
- Restore Ghidra analysis and decompile model-to-XPC paths.
- Resolve Frida attach and trace ScreenTimeAgent/ManagedSettings messages.
- Verify each catalogued control in both directions.
- Implement only the service contracts proven by those traces; never write
  the Core Data files directly.
