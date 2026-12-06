# Sharing (com.apple.Sharing-Settings.extension)

Host: Golden Gate 27.2.1 (26B131). Live AX + launchd traps 2026-12-06.

## Root rows (AX)

| Section | Controls |
| --- | --- |
| Content & Media | File Sharing, Media Sharing, Screen Sharing, Content Caching |
| Accessories & Internet | Bluetooth Sharing, Printer Sharing, Internet Sharing |
| Advanced | Remote Management, Remote Login, Remote Application Scripting |
| Footer | Local hostname (`*.local`) + Edit… |

Scanner Sharing / DVD or CD Sharing / Computer Name field not on this host’s root AX (hardware / scroll / rename).

## Launchd toggle store

Settings flips write `/var/db/com.apple.xpc.launchd/disabled.plist` (visible via `launchctl print-disabled system`):

| UI | Label | on | off |
| --- | --- | --- | --- |
| Screen Sharing | `com.apple.screensharing` | `=> enabled` / plist `false` | `=> disabled` / plist `true` |
| Remote Login | `com.openssh.sshd` | same | same |
| File Sharing | `com.apple.smbd` | appears `enabled` / `false` | `disabled` / `true` (or absent before first enable) |
| Remote Application Scripting | `com.apple.AEServer` | same as smbd | same as smbd |

Do **not** use `launchctl print … state = running` for GET — these are on-demand (Bonjour / sockets). Process idle ≠ Settings off.

Probe: Screen Sharing toggle → admin sheet (“Screen Sharing is trying to modify system settings”) → disabled.plist flip; restore. File Sharing same for `com.apple.smbd`.

## Hostname

- Computer Name: `scutil --get ComputerName`
- Local Hostname: `scutil --get LocalHostName` (UI appends `.local`)

## Content Caching

Settings toggle ↔ `AssetCacheManagerUtil` `Activated:` (`activate` / `deactivate`). Detail sheet: Cache pop-up, Share Internet Connection, Options…. Nested not crate-wired.

## Media Sharing

Master On when any of `home-sharing-enabled` / `public-sharing-enabled` / `photo-sharing-enabled` in `com.apple.amp.mediasharingd`. Root checkbox alone is insufficient — enable Home Sharing (Apple Account sheet) or Share media with guests. Guest trap: `public-sharing-enabled` 0↔1 ↔ “Media Sharing: On/Off”. Library Name = `shared-library-name`. Crate SET for guests/photos/library-name writes CFPreferences 0/1 / string; Settings sheet did not refresh without AMPSharing path — treat as partial until daemon wake found.

AMPSharing (Frida 2026-12-06, `SharingPrefsExtension.appex`): `AMPSPublicSharingPrefs` exposes `-setEnabled:withReply:` / `-enabled`. `AMPSSharingPrefs` exposes `-publicPrefs`, `-loadPublicSharingPrefs:`, and `-setSharedLibraryName:withReply:`. A synthetic facade `init` entered `setup`, which passed an `AMPLSharingClient` to `AMPSPublicSharingPrefs -initWithClient:` and returned `1`. This is evidence of object construction, not a Settings-driven setter trace.

On this build, repeated detail opens displayed only Help and Done. The extension could be present while the sheet was blank, but Frida found no existing instances of either preferences class in the sampled process. The extension could exit while the sheet remained open. Local attach by fresh PID worked (`-p`); `-U` hung. Dismiss the blank sheet with Done.

Both synthetic probes ended in `PAC_EXCEPTION` on Frida's `gum-js-loop` thread, with `objc_msgSend` above AMPSharing in the faulting stack (`SharingPrefsExtension-2026-12-06-140638.ips` and `-140720.ips`). No setter entry or reply was captured; `public-sharing-enabled` stayed `0`. This explains the two disconnects, not the blank sheet or the exact cause of the pointer-authentication faults.

A fresh local open without Frida attached (14:13:31 local) also showed only Help and Done. The Sharing host started the extension and tore down three completed extension requests; the PlugInKit host connection was invalidated about five seconds later. The bounded log showed `UIKit_PKSubsystem refused setup`, but does not establish that it caused the blank view. `mediasharingd` was registered in the current GUI domain, not running, and reported last exit code `0`; no manual start was attempted. Next: identify how the Sharing host requests the remote view controller, then observe a real Settings flip when the guest row renders. Callback ABI, daemon authorization, and UI reload remain unverified.

Static handoff lead: the extension plist names `MediaSharingServiceExtension` as principal and `MediaSharingPrefsViewController` as service controller. The arm64e Objective-C metadata shows the principal has no methods of its own; its `PPSharingServiceExtension` superclass, the imported `PPSharingServiceExtensionManager`, and the controller's `PPSharingServiceViewController` superclass all come from `PreferencePanesSupport`. This narrows the next trace to the inherited host handoff; it does not establish that the controller was instantiated on the blank open.

## Bluetooth Sharing

Master ↔ `IOBluetoothPreferenceGetServicesEnabled` (after `IOBluetoothPreferenceBuildPrefsServerConnection`). Nested: When receiving items / When other devices browse / folders via OBEX preference APIs. Leave Off after probes.

## Printer Sharing

Master ↔ `cupsctl` `_share_printers=1|0` (same global CUPS share as Printers & Scanners). Nested printers/users lists not crate-wired.

## Remote Management (ARD)

Master On ↔ `/Library/Application Support/Apple/Remote Desktop/RemoteManagement.launchd` text `enabled` (file removed when Off). `ADMARDConfig.isARDOn` agrees. When On, Screen Sharing UI disabled (controlled by ARD). Nested: menu bar status, request permission, VNC password, Allow access for, Options…, Computer Info fields.

## Internet Sharing

Master On ↔ `/Library/Preferences/SystemConfiguration/com.apple.nat.plist` → `NAT.Enabled` 1 (0 / absent plist ⇒ off). Nested keys observed: `PrimaryInterface` (share-from, e.g. Wi-Fi/`en0`), `SharingDevices` (share-to iface names, e.g. `bridge0`). UI: master checkbox stays disabled until ≥1 “To devices using” row checked; Turn On confirmation sheet warns about network impact. Restore Off after probes.

## Crate

`sharing_pane::get` → public `on`/`off` for service masters + `media-sharing-home` / `media-sharing-guests` / `media-sharing-photos`; strings for `library-name`, `internet-sharing-from`, `internet-sharing-to`, `computer-name`, `local-hostname`. `apply_field`: guests/photos/library-name; Home Sharing + admin service flips Unsupported.

## Still open

Nested detail sheets (VNC password, SMB users/folders, ARD Options, Content Caching Options, Media Options, BT receive/browse, Internet share-to iface SET), AMPSharing wake for media SET→UI, admin SET path (entitled helper or AuthorizationExecute).
