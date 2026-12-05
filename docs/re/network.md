# Network — RE notes

Host: macOS Tahoe 26.5.1 (25F80). `com.apple.Network-Settings.extension`.

## Catalog and static analysis

The pane is `/System/Library/ExtensionKit/Extensions/Network.appex`.
It links public `SystemConfiguration`, `NetworkExtension`, `CoreWLAN`,
IOKit and Security plus private `NetworkServiceProxy`,
`SystemAdministration`, `ApplicationFirewall`, `EAP8021X`, Settings and
FeatureFlags frameworks.

Its entitlements name the privileged boundaries:

- Authorization right `system.services.systemconfiguration.network`
- `com.apple.private.admin.writeconfig`
- `com.apple.private.appfirewallclient`
- `com.apple.private.networkserviceproxy`
- Mach lookup `com.apple.ALF.ApplicationFirewall.message`
- Wi-Fi scan/associate/power/keychain entitlements

The GhidraVibe analysis HTTP endpoint remained unavailable (connection
refused on `127.0.0.1:8089`). Static fallback used `Info.plist`,
`NetworkSearchGroups.searchTerms`, `Proxies.plist`, `otool` and
entitlement inspection. `Proxies.plist` directly catalogs WPAD, PAC,
HTTP, HTTPS and SOCKS controls.

## Required injected observation

Both arm64e observers were rebuilt and injected into real System
Settings:

```
libss2_swiftui_dump.dylib
libss2_hook.dylib
```

`network-main-1788420017-swiftui.txt` captured 169 host views, 3,112
Swift mirror nodes and 387 AX nodes. Its remote pane AX subtree names:

- Wi-Fi — Connected
- Filters — Inactive
- Firewall — Inactive
- Thunderbolt Bridge — Not connected
- iPhone USB — Not connected

The ExtensionKit body runs in `Network.appex` behind the remote host.
Direct execution correctly aborts with “An XPC Service cannot be run
directly.” Setting the observer environment in the user launchd domain
and relaunching through ExtensionKit caused the dylibs to load into the
host and helper processes, but ExtensionKit stripped/rejected injection
for the Network appex itself (`vmmap` showed no `libss2` mappings).
The launchd variables were removed immediately afterward. Host AX
observation is preserved in the artifact; appex in-process observation
remains open. A direct Frida attach to the live Network appex was also
attempted after installing Frida through the project dev shell and was
definitively denied: `unable to access process with pid ... from the
current user account`. This is an attach authorization boundary, not an
analysis ambiguity; no further access workaround was attempted in this
iteration.

## Live store observations

`networksetup -listnetworkserviceorder` matches the pane’s service list
and ordering:

1. AX88179A (`en5`)
2. Thunderbolt Bridge (`bridge0`)
3. Wi-Fi (`en0`)
4. iPhone USB (`en6`)

`scutil --nwi` reported the active service state as `en0`,
`10.0.0.51`, IPv4/IPv6/DNS reachable. `route -n get default` reported
gateway `10.0.0.1` via `en0`. These values matched the new crate output
1:1.

Application Firewall uses the private ApplicationFirewall service, not
the obsolete `/Library/Preferences/com.apple.alf.plist` (absent on this
host). Apple’s `/usr/libexec/ApplicationFirewall/socketfilterfw`
reported:

- global state disabled
- stealth mode off
- block-all disabled
- built-in/downloaded signed software auto-allow enabled
- seven explicit application rules

Writes through `socketfilterfw` and most `networksetup` service
mutations require the pane’s admin authorization right. The crate
calls `sudo -n` `socketfilterfw` (no AppleScript).

## Crate/UI

`system-settings-core::network` now exposes:

- ordered service names + enabled state
- active interface
- IPv4 address
- default gateway
- firewall global state
- firewall stealth state
- firewall Options: block-all, allow-signed, allow-signed-app, per-app list
- firewall setters via `sudo -n` `socketfilterfw`, including per-app
  block/unblock and add/remove
- network-service enable/disable setter

All are implemented in Rust using Apple command front doors to the same
SystemConfiguration/ApplicationFirewall services; no C/Objective-C/Swift
is compiled into the product. `ss2 get network` was cross-checked
against `networksetup`, `scutil`, `route` and `socketfilterfw`. C ABI and
Slint page `06 network` are wired to the crate.

## Firewall Options (PS-36, 2026-12-05)

The Options… sheet is entirely `socketfilterfw`, but three of its read
parsers were wrong and are now fixed:

| Flag | Real output | Trap |
| --- | --- | --- |
| `--getstealthmode` | `Firewall stealth mode is on` / `… is off` | It never prints `enabled`, so the old `contains("enabled")` read always returned off. |
| `--getblockall` | `Firewall is blocking all non-essential incoming connections.` when on; `Firewall has block all state set to disabled.` when off | The on wording never contains `enabled`; the old read always returned off. |
| `--getallowsigned` | Two lines: built-in and downloaded signed software | There is no `--getallowsignedapp` query. The old call printed usage and the second flag always read off. Both now come from the same two-line output. |

Live round-trips through the crate (`ss2 set network …`, `ss2 get network …`)
and the OS flag were both checked, then the host baseline was restored:

- `firewall on` → OS enabled, crate on → `off` → OS disabled (global toggle,
  network posture restored immediately).
- `firewall-stealth on` → OS on, crate on → `off` → OS off.
- `firewall-block-all on` → OS blocking, crate on → `off` → OS disabled.
  **Trap:** the block-all write also turned the global firewall on and
  `--setblockall off` did not turn it back off, so the probe had to restore
  `--setglobalstate off` explicitly. Snapshot the global state before any
  Options write.
- `firewall-allow-signed-app off` → OS downloaded-signed DISABLED → `on` →
  OS ENABLED.
- `firewall-app-incoming:/usr/bin/ruby off` → `--getappblocked` blocked →
  `… on` → permitted.
- `firewall-app-add:/usr/bin/true run` → eight rules, then
  `firewall-app-remove:/usr/bin/true run` → seven rules.

Per-app state is read with `--listapps` (`Allow`/`Block incoming
connections`) and with `--getappblocked <path>` (`Blocked`/`Allowed`). Public
values are `on`/`off`; the crate converts `on` to “not blocked”. The writes
run through `sudo -n`, which is passwordless on this host; without a cached
credential they return an explicit root-required error. Every Options write and
the global Firewall toggle now round-trip crate → OS → crate; the remaining
open item is parity with Settings' own authenticated sheet and the no-sudo
error path.

## Service enable / Details (2026-09-03)

`networksetup -setnetworkserviceenabled "Thunderbolt Bridge"` works
unprivileged. `ss2 set network service-enable:Thunderbolt Bridge off`
then `on` matched crate `service.Thunderbolt Bridge=off/on`. Wi-Fi was
not touched. `ss2 get network service-details:Thunderbolt Bridge`
returns the same `networksetup -getinfo` DHCP/IPv6 block Settings
shows for that service. Wi-Fi Details stay on the Wi-Fi pane.

## Still open (out of pane denominator)

- Virtual-interface create/remove: VLAN, bridge and bond
- Firewall app-rule mutation (Options reads are verified)
- In-process Network appex Frida attach remains denied for the current user
