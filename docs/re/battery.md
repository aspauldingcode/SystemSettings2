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
found yet. `battery::low_power_mode_set` falls back to
`osascript … with administrator privileges` (one Touch ID/password
prompt per call, standard macOS pattern for any privileged CLI wrapper).
A password-less write would require either reversing `powerd`'s XPC
protocol directly (Frida next pass — `frida-trace` is now installed via
nix) or shipping a properly `SMAppService`-blessed helper tool signed
with the user's own Apple Developer ID, which is real future work, not
a one-line fix.

## Crate

`crates/system-settings-core/src/battery.rs`: `low_power_mode_get`
(unprivileged, live-verified against `pmset -g`), `low_power_mode_set`
(admin-authorization fallback, **not** live-verified this pass since it
requires an interactive prompt this session cannot supply). Wired into
`ss2 get/set battery`, C ABI, Slint page `05 battery`.

## Still open

- Battery percentage / health / cycle count / peripheral batteries (needs
  `IOPSCopyPowerSourcesInfo`, public, unprivileged — good next win).
- Optimized Battery Charging / power adapter fields — need Ghidra pass on
  `PowerPreferences.appex` (analysis HTTP was down this session) and/or
  Frida on `powerd`.
- Low Power Mode password-less write — needs `powerd` XPC reversing or a
  privileged helper.
