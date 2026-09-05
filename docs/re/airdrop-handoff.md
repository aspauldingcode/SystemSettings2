# AirDrop & Handoff — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.AirDrop-Handoff-Settings.extension`.

| Settings English | Public token | Store |
| --- | --- | --- |
| No One | `off` | `SFAirDropDiscoveryController.discoverableMode` `0` (`Off`) |
| Contacts Only | `contacts-only` | `1` |
| Everyone | `everyone` | `2` |
| Allow Handoff between this Mac and your iCloud devices | `handoff` `on`/`off` | ByHost `com.apple.coreservices.useractivityd` `ActivityAdvertisingAllowed` + `ActivityReceivingAllowed` (absent = on) |
| iPhone Widgets | `iphone-widgets` GET `on`/`off` | `com.apple.chronod` `remoteWidgetsEnabled` (CFPreferences; file cache lags) |
| AirPlay Receiver | `airplay-receiver` GET `on`/`off` | `com.apple.airplay.security` `ReceiverDisabled` (absent = on) |

Live AX (2026-09-04): AirDrop popup **No One**, Handoff **on**, iPhone Widgets **on**,
AirPlay Receiver **on**, Allow AirPlay for **Current User**, Require password **on**.

`SFAirDropDiscoveryController` getter `0` matches the No One popup.
`com.apple.sharingd` `DiscoverableMode` can still say `Everyone` after an
unsigned plist write that sharingd / Settings ignore. GET uses the
controller. `setDiscoverableMode:` is a no-op unsigned — apply fails if
the mode does not stick.

Handoff probe: both ByHost flags 1 → 0 → 1. Host restore **on**.

iPhone Widgets probe: Settings AX 1 → 0 wrote `com.apple.chronod`
`remoteWidgetsEnabled` (and `effectiveRemoteWidgetsEnabled`). Restored **on**.
Unsigned `CHSRemoteDeviceService.toggleRemoteWidgetsEnabled` is
`BSServiceConnectionErrorDomain` Code=3. Crate CFPrefs write does not move
Settings AX. GET only.

AirPlay Receiver AXPress presents
`AirDrop & Continuity is trying to modify your system settings`
(`SFAuthorization` / `system.preferences` / `AirPlayShared`). Sheet
cancelled; switch left **on**. Appex keys: `ReceiverDisabled`,
`AirPlayAccessMode`, `com.apple.airplay.security`,
`allowAirPlayIncomingRequests` (`com.apple.applicationaccess` MDM),
`requirePassword`. Allow AirPlay for / Require password not shipped —
no committed row without the auth write. Host restore **on**.
