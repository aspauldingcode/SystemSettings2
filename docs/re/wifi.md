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

The feature catalog was normalized after the first full nested-view pass:
localized descriptions, status words, security option labels, and alert copy
no longer count as separate features. They are evidence on their owning
control. Missing real surfaces were added for scan/join, Other Network fields,
known-row actions, Details sub-pages, diagnostics, 6E, managed profiles, and
Lockdown confirmation. The honest current denominator is 44 controls,
navigation targets, actions, and status outputs; each Details sub-page will
expand further when its nested controls are dumped.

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

After repairing the injected observer, this was also verified through the
actual Settings switch: injected AX changed on → off, the crate returned
`power=off`, the crate restored on through `networksetup`, and
`wifi-power-crate-restored-1788427030-swiftui.txt` reported AX switch value 1.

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

## Injected nested views

The repaired arm64e Swift observer crossed the remote ExtensionKit surface and
captured the top-level pane plus both nested sheets:

- `artifacts/view-dumps/wifi-main-1788425606-swiftui.txt`
- `artifacts/view-dumps/press-Advanced_-1788425665-swiftui.txt`
- `artifacts/view-dumps/press-Details_-1788425693-swiftui.txt`

The current-network sheet contains Summary, TCP/IP, DNS, WINS, 802.1X,
Proxies, and Hardware pages. Summary exposed Auto-Join, Private Wi-Fi Address,
Low Data Mode, Limit IP Address Tracking, the current IP address and router.
Advanced exposed both administrator requirements, legacy networks/options,
the Wi-Fi MAC address, and the complete known-network table and row menus.

The observer now accepts narrowly scoped `press:<button description>` and
`toggle:<adjacent label>` requests. This enabled nested navigation despite
`agent-device` continuing to attach its macOS runner instead of System
Settings.

## Low Data Mode probe

The injected action changed the live switch `0 → 1 → 0`. Unified logging
recorded:

`Toggled low data mode switch from detail page, new value: 1`

Fresh AX capture
`artifacts/view-dumps/wifi-low-data-restored-1788425809-swiftui.txt` confirmed
the original off state after an uncommitted toggle. A subsequent probe pressed
OK: the selected network dictionary in root-owned
`com.apple.wifi.known-networks.plist` gained `LowDataMode = true`. Reopening
Details, toggling off, and pressing OK wrote `LowDataMode = false`.

OK also materialized `PrivateMACAddressModeUserSetting = static` although its
previous fixed behavior was implicit. The restore therefore replaced only the
selected network dictionary from the pre-probe backup, restarted `airportd`,
and verified exact dictionary equality with both optional keys absent. Evidence
is under `artifacts/backups/1788425750-wifi-low-data/`.

The Rust crate now implements this same field without native product code:
`low_data_mode_get(ssid)` reads the root-owned profile and
`low_data_mode_set(ssid, enabled)` atomically updates `LowDataMode` (removing
the key for false) while preserving the rest of the plist, then reloads
`airportd`. It is available through
`ss2 get/set wifi low-data-mode:<SSID> ...` and the generic C ABI key path;
the process must run as root.

Live crate → Settings proof:

- privileged Rust write on: fresh Details dump
  `rust-low-data-on-1788427303-swiftui.txt` reported Low data mode value 1;
- privileged Rust restore off: fresh process/dump
  `rust-low-data-off-fresh-1788427426-swiftui.txt` reported value 0;
- the only post-restore semantic differences were daemon-maintained
  `UpdatedAt` and `BrokenBackhaulStateUdatedAt` timestamps; connectivity and
  the user-facing value were restored.

The same profile writer backs per-network Auto-Join. A Settings off+OK trap
created `AutoJoinDisabled = true`; enabled is represented by the key being
absent. `auto_join_get/set(ssid)` and the `auto-join:<SSID>` CLI/C ABI key use
that inverse contract. Rust restore removed the key and
`rust-auto-join-restored-1788427580-swiftui.txt` showed the Settings switch at
value 1. As with the Low Data probe, Settings OK materialized unrelated private
address defaults; those were removed during restoration.

Per-network “Limit IP address tracking” follows a second inverse/absence
contract. Settings off+OK added `PrivacyProxyEnabled = false`; enabled is
represented by absence. `limit_ip_tracking_get/set(ssid)` and the
`limit-ip-tracking:<SSID>` CLI/C ABI key implement that store. Rust removed
the field to restore enabled, and
`rust-limit-ip-restored-1788427842-swiftui.txt` showed the live switch at
value 1. A first automation attempt selected the adjacent Low Data switch;
the observer was corrected to select the first `AXSwitch` following the exact
label, that bad probe was fully restored, and only the corrected trap counts.

Private Wi-Fi address mode is
`PrivateMACAddressModeUserSetting = static|rotating|off`; absence delegates to
the system default (`PrivateMACAddressModeSystemSetting = 0` resolves to Fixed
on this host). Injected popup selection Fixed → Rotating plus OK wrote
`rotating` and `PrivateMACAddressModeUserSettingUpdatedAt`. The crate exposes
`private_address_mode_get/set(ssid, mode)` with
`fixed|rotating|off|default`, updates the same timestamps, and reloads
`airportd`. Rust read the Settings commit as rotating, then `default` removed
the override; `rust-private-address-restored-final-1788428109-swiftui.txt`
showed Fixed and the connection remained active.

Top-level “Ask to join networks” uses
`JoinModeFallback` in `com.apple.airport.preferences.plist`:

- absent → Notify;
- `["Prompt"]` → Ask;
- `["DoNothing"]` → Off.

The injected popup exposed all three options and live selections proved Ask
and Off. `ask_join_networks_mode/set` plus the `ask-to-join-networks` CLI/C ABI
key implement the same values. With Settings closed, the Rust setter wrote
`["DoNothing"]`; fresh-process dump
`verify-ask-join-off-relaunch-1788430313-swiftui.txt` rendered Off. Rust then
removed the override to restore Notify and read it back immediately. Settings
caches this model, so an already-open pane does not reliably refresh after an
out-of-process store write.

“Ask to join hotspots” is `AutoHotspotMode` in the same plist. Live menu
selection proved `Automatic`, `AskToJoin`, and `Never`. The crate now reads
and writes those values, the CLI/C ABI accept `auto-hotspot`, and Slint exposes
the three-value cycle. Rust wrote `Never`, read it back, and fresh-process dump
`verify-hotspot-never-relaunch-1788430452-swiftui.txt` rendered Never. It then
restored the original `Automatic` value. Writes to this root-owned plist
require privilege.

Advanced's three switches are also direct airport preferences:

- Change networks → `RequireAdminNetworkChange`;
- Turn Wi-Fi on or off → `RequireAdminPowerToggle`;
- Show legacy networks and options → `AllowLegacyNetworks` (absent or false is
  disabled; airportd normalized the Rust restore to explicit false).

Each injected switch changed its field 1:1. The crate exposes gets/sets and
CLI/C ABI keys for all three, and Slint has crate-backed toggles. Privileged
Rust wrote all three true values and read them back; fresh Advanced dump
`verify-advanced-on-relaunch-1788430573-swiftui.txt` reported all three
switches at 1. Rust then restored the original false values.

The root-readable known-network store is now decoded into a pure-Rust
`KnownNetwork` inventory: SSID, security types, Auto-Join, Low Data, IP
tracking, and explicit private-address mode. The privileged CLI enumerated 41
profiles on this host. Slint's field model now supports owned/dynamic keys and
generates four editable crate-backed rows per profile when launched with
access to the mode-0600 store; ordinary unprivileged launches still degrade to
the public summary instead of inventing data.

## Details sub-pages

The observer's generic `activate:` fallback reported success on sidebar labels
without changing the selected `AXOutlineRow`, so the first six labeled files
were discarded: they all contained Summary. A dedicated `select:` command now
sets `AXSelected=true` on the owning row. Replacement dumps captured the real
TCP/IP, DNS, WINS, 802.1X, Proxies, and Hardware bodies:

- TCP/IP: IPv4 mode (Using DHCP, Using DHCP with Manual Address, Manually,
  Off), address/subnet/router, DHCP lease renewal and client ID; IPv6 mode
  (Automatically, Manually, Link-Local Only), router, address/prefix table,
  and manual router/address/prefix fields.
- DNS: encrypted DNS servers or IP addresses and search-domain lists, each
  with Add and Remove actions.
- WINS: NetBIOS name, Workgroup, and a WINS server list with Add/Remove.
- 802.1X: the current personal network has only the configuration-profile
  guidance and empty `AuthProfileList`; an enterprise/managed profile remains
  necessary for the conditional profile tree.
- Proxies: Auto discovery, PAC configuration and URL, HTTP/HTTPS/SOCKS
  enablement with server/port and conditional username/password, Exclude
  simple hostnames, and the bypass-hosts field.
- Hardware: physical MAC address, Automatic/Manual configuration, and
  Standard (1500)/Custom MTU. Custom exposes a 1,280–1,500 field.

All conditional mode/toggle changes were draft sheet state and were discarded
with Cancel. Evidence uses the `details-*-selected-*.txt`,
`tcp-ipv*-*.txt`, `proxies-conditional-fields-*.txt`,
`proxy-sign-in-fields-*.txt`, and `hardware-*.txt` artifacts.

The first committed Proxies trap changed only Auto proxy discovery and pressed
OK. `networksetup -getproxyautodiscovery Wi-Fi` changed from `Off` to `On`,
proving the pane commits the same SystemConfiguration field exposed by
Apple's stable `networksetup` front door. The pure-Rust crate wraps that front
door as `proxy_auto_discovery_get/set`; CLI/C ABI use
`proxy-auto-discovery`, and Slint exposes the same toggle. Rust read the
Settings On commit, restored Off, and fresh-process dump
`verify-wpad-off-relaunch-1788432743-swiftui.txt` rendered switch value 0.

Automatic proxy configuration requires a URL before Settings will commit On.
Rust set `http://127.0.0.1/ss2-probe.pac` through
`networksetup -setautoproxyurl`; fresh dump
`verify-rust-pac-url-1788433020-swiftui.txt` rendered the toggle on and the
exact URL. Settings off+OK removed the URL, restoring the original null/off
state, and Rust read both restored values. The Slint field model now has an
editable text kind that commits on Return, so both the toggle and URL are
crate-backed inputs rather than display-only rows.

HTTP proxy enablement follows the same front-door contract. A temporary
`127.0.0.1:9` unauthenticated endpoint made the state valid; Rust toggled
HTTP off/on and fresh dump `verify-rust-http-on-1788433310-swiftui.txt`
rendered the on switch and exact endpoint. Settings off+OK made Rust read off.
Because disabling retains the endpoint, the final restore explicitly reset
server to blank, port to 0, authentication off, and state off.

The same serial probe verified HTTPS and SOCKS in
`verify-rust-https-on-1788433422-swiftui.txt` and
`verify-rust-socks-on-1788433515-swiftui.txt`. Each Rust state write appeared
in fresh Settings, each Settings off commit was read by Rust, and each
temporary endpoint was then reset to the original blank/0/unauthenticated
profile.

Rust endpoint setters now preserve the sibling value and expose separate
server/port keys for HTTP, HTTPS, and SOCKS. Fresh dump
`verify-rust-proxy-endpoints-1788433997-swiftui.txt` matched all six
Rust-written `127.0.0.1:9` fields, after which every profile was reset to
blank/0/off. These six features remain `slint`, not `verified`: AX
`kAXValue` changes altered the visible native text fields but did not trigger
the SwiftUI edit binding, so the Settings-to-Rust text-entry direction still
needs an in-process model setter or genuine keyboard event.

DNS servers, search domains, and proxy bypass domains now use comma-separated
pure-Rust list APIs over `networksetup`. Fresh dumps
`verify-rust-dns-server-1788434133-swiftui.txt`,
`verify-rust-search-domain-1788434196-swiftui.txt`, and
`verify-rust-proxy-bypass-1788434264-swiftui.txt` matched Rust writes. The
original configured DNS/search lists were restored empty (so DHCP inheritance
resumed), and bypass domains were restored exactly to `*.local,169.254/16`.
They remain `slint` pending the Settings-origin edit direction.

Hardware mode is encoded by the presence of
`Sets/<current>/Network/Interface/en0/AirPort/MTU` in
`preferences.plist`: Settings Manually at standard MTU added `MTU = 1500`;
`networksetup -setMTUAndMediaAutomatically` removed it. Rust set 1499 and
fresh dump `verify-rust-custom-mtu-1788434556-swiftui.txt` rendered
Configure=Manually, MTU=Custom, and `1,499`. Settings then selected
Automatically; Rust read automatic/standard/1500 and the explicit key was
absent, exactly restoring home. The custom numeric field remains `slint`
pending a Settings-origin text edit.

IPv4 `ConfigMethod` is read directly from the active Wi-Fi service and mapped
as DHCP / INFORM ("Using DHCP with Manual Address") / Manual / Off; setters use
the matching `networksetup` front doors. These modes remain `slint` because a
live active-interface mode flip needs an atomic connectivity guard.

DHCP Client ID is crate-backed. Rust `ss2-probe` appeared exactly in
`verify-rust-dhcp-client-id-1788435180-swiftui.txt`. A critical restore detail:
`networksetup -setdhcp` retains an existing ID even when passed an empty
argument. Clearing therefore uses `scutil --prefs` to remove
`/NetworkServices/<Wi-Fi>/IPv4/DHCPClientID`, commit, and apply. A second Rust
set/clear test confirmed the home empty value.

IPv6 mode and atomic manual configuration are crate-backed through
`networksetup -setv6*`. The identifier-targeted popup command avoids the
unrelated hotspot popup that also reads "Automatically". Settings committed
Link-Local Only and Rust read `ConfigMethod=LinkLocal`; Rust then restored
Automatic, and fresh dump
`verify-rust-ipv6-automatic-1788436467-swiftui.txt` rendered the exact picker
value. Manual `address,prefix,router` remains implemented but unverified.

WINS lives at `/NetworkServices/<Wi-Fi service>/SMB` in raw
SystemConfiguration preferences. `scutil d.add` without a type marker writes
a string; `*` writes an array and is therefore used only for WINSAddresses.
Rust `SS2MAC` / `SS2GROUP` / `192.0.2.1` appeared in fresh dump
`verify-rust-wins-values2-1788437135-swiftui.txt`. Genuine keyboard edits in
Settings committed `SS2MAC2`, `SS2GROUP2`, and `192.0.2.2`; Rust read all
three. Reset removes the entire SMB path. With no explicit values, the UI's
effective defaults are uppercased LocalHostName (`MBA`) and `WORKGROUP`.

## Other Network sheet

Injected `Other…` opened “Add a Wi-Fi Network Profile” and captured Network
Name, Security, Password, Show password, Cancel, and OK. The security popup
contained None, WEP, WPA/WPA2 Personal, WPA2/WPA3 Personal, WPA3 Personal,
Dynamic WEP, WPA/WPA2 Enterprise, WPA2 Enterprise, and WPA3 Enterprise.
Selecting WPA2 Enterprise without submitting exposed conditional Mode
(Never, Ask To Join, Automatic), Username, and Password fields; Show password
was absent in that form. Evidence:

- `other-network-sheet-1788429940-swiftui.txt`;
- `other-network-security-menu-1788429972-swiftui.txt`;
- `other-network-enterprise-1788429997-swiftui.txt`;
- `other-network-enterprise-mode-menu-1788430999-swiftui.txt`.

Cancel closed the sheet without a network or store mutation. Association and
credential writes remain unimplemented pending WiFiAgent/CoreWiFi XPC tracing.

The extension binary says it saves a modified network profile and imports
`setLowDataMode:`; the exact private CoreWiFi XPC message remains to be traced.
LLDB attached to both live Wi-Fi appex processes and resolved
`-[CWNetworkProfile setLowDataMode:]` plus
`-[CWFNetworkProfile setLowDataMode:]`. Neither breakpoint fired during a
second restored probe, so the pane reaches the profile update through a
stripped Swift path or an XPC-side copy rather than either public Objective-C
setter entry point.

The same log window proved that IP address and router reads use
`com.apple.private.corewifi.internal-xpc` requests `GET IPv4 ADDRS` and
`GET IPv4 ROUTER`.

The crate's `networksetup -getinfo` values matched the live details sheet
(`10.0.0.51`, router `10.0.0.1`), and `ifconfig en0` matched the sheet's
active private Wi-Fi address. The separate `Wi-Fi ID` value is the hardware
address. Tahoe's direct SSID fields are privacy-redacted and
`networksetup -getairportnetwork` can return “not associated”, but
`State:/Network/Interface/<if>/AirPort` contains an unredacted binary
`CachedScanRecord`. The crate decodes its NSKeyedArchive object table and
resolves `SSID_STR`; it returned `Bubbles`, matching live Settings AX without
root or native product code. The same record yields RSSI (`-41 dBm` while AX
showed 3/3 bars) and security capability flags (`ALLOW_WPA2_PSK`, reported as
WPA2 Personal). Exact Apple dBm-to-bars thresholds remain open.

## Crate

`crates/system-settings-core/src/wifi.rs`: `power_get`/`power_set` (networksetup,
zero C/ObjC/Swift), current network, IPv4/router, active private Wi-Fi address,
hardware address, `auto_hotspot_mode`, `remember_joined_networks` (read-only),
and `known_network_count` (best-effort). Wired into `ss2 get/set wifi`,
`ss2_apply("wifi", …)` C ABI, and the Slint proto page `04 wi-fi`.

## Still open

- Live scan/join/forget/password operations — inventory and profile policy
  edits work; these operations still need the private CoreWiFi XPC path.
- IP address / router are live-trapped through CoreWiFi and still need crate wiring.
- Personal Hotspot config (STARTUP, AutoHotspotMode write) — read-only so far.
- Private Wi-Fi Address rotation control — read-only so far.
