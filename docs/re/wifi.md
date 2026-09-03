# Wi-Fi — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.wifi-settings-extension`.

## Catalog

- `Wi-Fi.appex` (`/System/Library/ExtensionKit/Extensions/Wi-Fi.appex`), legacy `Network.prefPane`.
- Links (public) `CoreWLAN.framework`; (private) `CoreWiFi.framework`, `WiFiSettingsKit.framework`,
  `NetworkServiceProxy.framework`, `WiFiVelocity.framework`, `CaptiveNetwork.framework`.
- Entitlements: `com.apple.private.corewifi.{bssid,countrycode,internal,mac-addr}`,
  `com.apple.private.admin.writeconfig`, `com.apple.private.networkserviceproxy`,
  mach-lookup `com.apple.private.corewifi.internal-xpc`, `com.apple.systemadministration.writeconfig`,
  `com.apple.wifi.keychain`. The appex is a thin UI client — actual state lives in the per-user
  `WiFiAgent` daemon (`/System/Library/CoreServices/WiFiAgent.app`), reached over XPC through
  `configd`'s AirPort plugin. `launchctl print system` lists `com.apple.private.corewifi-xpc`,
  `com.apple.private.corewifi.{readonly,unrestricted,user-agent}-xpc`.

## GhidraVibe

Analysis HTTP (`127.0.0.1:8089`) was down this session — no running Ghidra instance
(`list_instances` empty, port refused). Proceeded on static tools (`otool`, `codesign`,
`strings`, `plutil`) per `RE-WORKFLOW.md` §2 fallback; retry Ghidra on a later pass.

## Live trap (verified both directions)

Public `networksetup` is confirmed to drive the same committed store the Settings
toggle does (both terminate in `configd`'s AirPort plugin, not the appex itself —
no private XPC call was needed for this control):

```
$ networksetup -getairportpower en0        # Wi-Fi Power (en0): On
$ PlistBuddy -c 'Print PowerEnabled' /Library/Preferences/SystemConfiguration/com.apple.airport.preferences.plist
true
$ networksetup -setairportpower en0 off
$ PlistBuddy -c 'Print PowerEnabled' ...    # false
$ networksetup -setairportpower en0 on
$ PlistBuddy -c 'Print PowerEnabled' ...    # true (restored)
```

Store: `PowerEnabled` (bool) in
`/Library/Preferences/SystemConfiguration/com.apple.airport.preferences.plist` (root-owned,
world-readable 0644).

Same file also carries, read-only in the crate so far:

- `AutoHotspotMode` (string: `Automatic`/…) — Personal Hotspot Automatic/Never/Ask-to-Join.
- `RememberJoinedNetworks` (bool) — default Auto-Join-on-first-connect behavior.
- `PrivateMACAddressModeSystemSetting` / `PrivateMACAddressRotationKey*` — Private Wi-Fi Address.

Per-network state (`AddReason`, `ChannelHistory`, per-SSID Auto-Join) lives in
`/Library/Preferences/com.apple.wifi.known-networks.plist`, **mode 0600** — not
directly readable by an unprivileged process (confirmed via `ls -la`). Reading this
store from the crate needs either running as root or the same
`com.apple.private.corewifi.*` XPC path the appex uses; deferred, `known_network_count()`
degrades to `Ok(0)` rather than failing the whole `get()`.

## Blocked this pass

`agent-device` AX automation is blocked host-wide behind a one-time macOS "XCTest is
trying to Enable UI Automation — Touch ID or enter your password" system dialog that
only the signed-in user can approve (Touch ID/password, not scriptable, not something
this session can or should click through blind). All `snapshot`/`screenshot`/`click`
calls timed out identically until that dialog is answered. Live-trap verification for
this section used direct CLI (`networksetup`) + prefs read instead — equally rigorous
(same committed store, confirmed via entitlement/linkage RE above) but not yet an
AX-driven click on the actual Settings toggle. Re-run the agent-device pass once the
dialog is cleared to upgrade `power` from `trapped` to `verified`.

## Crate

`crates/system-settings-core/src/wifi.rs`: `power_get`/`power_set` (networksetup,
zero C/ObjC/Swift), `auto_hotspot_mode`, `remember_joined_networks` (read-only),
`known_network_count` (best-effort). Wired into `ss2 get/set wifi`, `ss2_apply("wifi", …)`
C ABI, and the Slint proto page `04 wi-fi`.

## Still open

- Networks list (scan/join/forget/password) — needs the private CoreWiFi XPC path or a
  root-context reader for `known-networks.plist`; Frida hook on `WiFiAgent` next pass.
- IP_ADDRESS / ROUTER / security-type display fields — read from `SCDynamicStore`, not yet wired.
- Personal Hotspot config (STARTUP, AutoHotspotMode write) — read-only so far.
- Private Wi-Fi Address rotation control — read-only so far.
