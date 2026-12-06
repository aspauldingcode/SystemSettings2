# Golden Gate 27.2.1 — prove batch (2026-12-06)

Host: macOS **27.2.1 (26B131)**. SIP off. `ss2` = `target/debug/ss2`.

## Scripts (`scripts/prove-*.sh`)

| Script | Result |
| --- | --- |
| `prove-menu-bar.sh` | PASS |
| `prove-date-time.sh` | PASS |
| `prove-language-region.sh` | PASS |
| `prove-login-items-get.sh` | PASS |
| `prove-airdrop-handoff.sh` | PASS (handoff SET; discoverable/widgets/airplay GET) |
| `prove-desktop-dock.sh` | PASS (store round-trip). Note: hardcoded restore left `autohide=off` on this host — fixed script to restore captured baseline; host restored `on` |
| `prove-keyboard-brightness.sh` | PASS |
| `prove-keyboard-shortcuts.sh` | PASS (`shortcut:52`) |
| `prove-keyboard-modifiers.sh` | PASS (GET identity) |
| `prove-keyboard-combos.sh` | PASS (`combo:52`) |

## Manual crate probes (same session)

| Control | Probe | Result |
| --- | --- | --- |
| Appearance `liquid-glass-tint-amount` | 0→50→0; `NSGlassTintAmount` 0.5 mid | PASS |
| Wallpaper `all-spaces` | on→off→on | PASS |
| Privacy `advertising-personalized` | off→on→off | PASS |
| Passwords GET | autofill + delete-after-use `on`; `set-up-codes-in=passwords` | PASS |

## AX both-way (same session, continued)

| Control | Probe | Result |
| --- | --- | --- |
| Appearance tint crate→AX | `ss2 set … 50` → pane bounce → AXSlider value=`0.5`; cold relaunch after set `0` → AX `0` | PASS |
| Wallpaper `all-spaces` | store on→off→on; AX row absent on this host | PASS store / AX N/A |
| Share iCloud Analytics UI | AX `iCloud_Analytics_Toggle` 0→1→0; Accounts + `akd` | PASS UI; AuthKit helper SET AMFI-killed (137) |
| Sound `alert-volume` | 100→50→100 | PASS |
| Sound `ui-effects` | on→off→on | PASS |
| Wi-Fi `power` | on→off→on | PASS |
| Bluetooth `discoverable` | off→on→off | PASS |
| Displays `brightness` | 93→88→93 | PASS |
| Lock Screen `show-sleep` | on→off→on | PASS |
| Focus `dims-lock-screen:Do Not Disturb` | on→off→on | PASS |
| Notifications `summarize-previews` | off→on→off | PASS |
| Trackpad `tap-to-click` | off→on→off | PASS |
| Spotlight `category:fonts` | on→off→on | PASS |
| Siri `learn-from:com.apple.Safari` | on→off→on | PASS |
| Touch ID `unlock` SET | `ss2-tidmgmt` SIGKILL (9) | GET OK / SET AMFI wall |
| Keyboard nav/spelling/capitalize | off↔on each | PASS |
| Battery power-nap / dim / prevent-sleep | flip+restore | PASS |
| AirDrop Handoff `handoff` | on↔off↔on | PASS |
| Passwords `delete-after-use` | on↔off↔on | PASS |
| Wallpaper `all-spaces` (re) | on↔off↔on | PASS |
| Network firewall + stealth | off↔on each | PASS |
| Printers `sharing` | off↔on↔off | PASS |
| Accessibility motion/transparency/contrast/VO | flip+restore | PASS |
| VPN / Sharing / Mouse / Host-absent panes | GET smoke | GET-proven |
| Privacy analytics Mac/Siri/developers/assistive + ads + splat/indicators | flip+restore | PASS |
| Remaining host-absent / meta / never-mutate panes | GET only | GET-proven (54/54 marked) |
| Passwords `set-up-codes-in` | LS otpauth → `passwords`; SET identity | PASS |
| Privacy `location:com.apple.Safari` | never→allow→never | PASS |
| Gatekeeper source write | Settings confirmation / auth wall | blocked (expected) |

**Tint note:** soft navigate can leave Appearance in-memory tint rewriting prefs.
Cold relaunch or Desktop↔Appearance bounce after write before trusting AX.

## Still owed on GG

- More Privacy / Wallpaper AX where rows exist
- Remaining prove surface: sound, wifi, bluetooth, displays, focus, lock-screen, touch-id helpers, privacy firewall (auth), Gatekeeper write ceiling
- `nix run` launch smoke; entitled-helper smoke (Touch ID list / Screen Time read)
- Set Up Codes In write; Analytics Share iCloud **SET** (AuthKit coded; AMFI SIGKILL wall on ad-hoc `ss2-aamgmt`)

Never: Lockdown on, erase/reset, FileVault off, Startup Disk bless.
