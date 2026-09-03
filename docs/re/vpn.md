# VPN — RE notes

Host: macOS Tahoe 26.5.1 (25F80).
`com.apple.NetworkExtensionSettingsUI.NESettingsUIExtension`.

## Catalog/static analysis

The pane is `/System/Library/ExtensionKit/Extensions/VPN.appex`.
`hasPersonalities = true`; it links NetworkExtension,
ConfigurationProfiles, SystemAdministration, ApplicationFirewall,
SecurityInterface, Settings and OnBoardingKit.

Entitlements name the write path:

- `com.apple.developer.networking.networkextension` for packet tunnel,
  app proxy and content-filter providers
- `com.apple.private.networkextension.configuration`
- `com.apple.private.managedclient.configurationprofiles`
- `com.apple.private.admin.writeconfig`
- shared preference read/write for `com.apple.networkConnect`
- Apple keychain access group

The GhidraVibe analysis endpoint remained down, so this iteration used
the required static fallback (`Info.plist`, search terms, linkage and
entitlements).

## Injected live observation

Real System Settings was launched with both arm64e observer dylibs and
the VPN URL was opened. The host dump is
`vpn-main-1788420965-swiftui.txt`. This host has no `scutil --nc`
connection services, so the VPN personality redirected to General
instead of presenting a configuration list. The dump records that
result rather than pretending a hidden control existed.

ExtensionKit uses a separate `VPN.appex` process. As established during
the immediately preceding Network pass, direct XPC-service launch is
invalid, ExtensionKit strips launch-time dylib injection from the appex,
and Frida attach is denied to the current user. Those are environment
authorization boundaries; static contracts and public system front
doors are used for this hardware/account-dependent empty state.

## Live stores/front doors

`scutil --nc list` is the SystemConfiguration front door for configured
VPN connection services. It reported no configurations:

```
Available network connection services in the current set (*=enabled):
```

`systemextensionsctl list` reported one active NetworkExtension
provider:

```
com.paloaltonetworks.GlobalProtect.client.extension
```

It is a network system extension/filter provider, not a configured
`scutil --nc` VPN connection on this host. The Network pane separately
shows Filters as inactive, consistent with this distinction.

`scutil --nc start <name>` / `stop <name>` are the connection front door.
A disposable PPPoE service (`networksetup -createpppoeservice en0
SS2-VPN-PROBE …`) listed as enabled, `scutil --nc start` reached
Connecting / Status 1, `stop` idled it, and `-deletepppoeservice`
cleared the list. `scutil --nc show` reports “Not a connection oriented
service” for PPPoE, so on-demand is off. The probe was deleted; do not
leave dummy VPNs around.

## Crate/UI

`system-settings-core::vpn` exposes configured service name, enabled and
connected state; installed NetworkExtension provider bundle IDs; and
connect/disconnect operations. `ss2 get vpn` matched the live commands:
zero configurations and one GlobalProtect provider. C ABI and Slint page
`07 vpn` consume only this crate.

## Still open

- IKEv2 / L2TP / Cisco editors and certificate/keychain fields
- Per-app NetworkExtension VPN configuration
- On-demand *rule editor* (empty on-demand is verified; no NEVPN rules)
