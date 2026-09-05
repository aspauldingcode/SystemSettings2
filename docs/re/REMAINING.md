# Remaining work — reverse until proven

`sections.json` `pct: 100` is **sidebar inventory**, not replacement-ready.
A slice is done only after inject dump + store trap + crate write +
Settings AX agree both ways + `ss2` and Slint show the same tokens.

## Landed leftovers (2026-09-04)

| Id | Shipped | Still gated |
| --- | --- | --- |
| `desktop-dock` | Stage Manager `GloballyEnabled`, default browser LS, Shortcuts… action | Settings AX vs `GloballyEnabled` can lag |
| `bluetooth` | Discoverable apply via `IOBluetoothPreferenceSetDiscoverableState` | Unentitled setter is a no-op (same as power) |
| `menu-bar` | Hide menu bar, clock options, CC module matrix | — |
| `spotlight` | `orderedItems` categories, Privacy exclude/include | VolumeConfiguration needs sudo |
| `displays` | Brightness, Night Shift, True Tone, auto-brightness, resolution `WxH` | Scaled-mode AX vs token naming |
| `notifications` | Global tokens + per-app `app:<bundle>` | usernoted vendor XPC |
| `focus` | Mode visible / dim / badges / existing schedule | Activate mode, new triggers, filters |
| `accessibility` | Display / Zoom / VoiceOver tree | Nested VoiceOver utility |
| `privacy` | Firewall write, FileVault GET, Lockdown Mode | FileVault enable |
| `lock-screen` | Hint GET, lock message / login-window / power buttons (sudo) | `require-password` write |
| `siri` | Intelligence, Listen for, language, voice, responses, Suggestions blacklists | Shortcut write, delete history |
| `airdrop-handoff` | AirDrop GET via `SFAirDropDiscoveryController`, Handoff ByHost, iPhone Widgets / AirPlay Receiver GET | AirDrop mode write, widgets Chrono XPC, AirPlay Receiver admin write, Allow AirPlay for, Require password |
| `sharing` | SSH launchd GET | Service flips need administrator authorization (same `system.preferences` sheet as AirPlay Receiver) |
| `login-items` | BTM `BackgroundItems-v16.btm` Open at Login + background inventory | Add/Remove and `background:<id>` writes (`BTMManager` XPC Code=4097) |

Host restore: Stage Manager **off**, Siri **off**, Dock bottom/40, Safari
default, menu bar `never` hide, clock date **off**, resolution **1680x1050**,
Suggestions Safari learn-from **on**, Bluetooth discoverable **off**,
AirDrop **off** (Settings No One), Handoff **on**, iPhone Widgets **on**,
AirPlay Receiver **on**.

## Proof / clients-sync (2026-09-05)

- `ss2 get sound` prints `output-muted` (same catalog / set / proto token).
- Proto rows: Siri `dictation-enabled`, Battery Options `optimized-charging`.
- C ABI `ss2_get` also covers `siri`, `battery`, `sound`, `keyboard`.

## Proof / clients-sync (2026-09-04)

- `ss2_apply` / `ss2_get` route through `catalog::apply` / `catalog::get_*`. Header: `include/ss2.h`.
- AirDrop `discoverable` is catalog GET + proto Fixed (unsigned `setDiscoverableMode:` is a no-op).
- Inject dump filenames include pid; empty-window helpers skip consume; `toggle:` may repeat.
- Prove: `scripts/prove-menu-bar.sh`, `prove-airdrop-handoff.sh` (handoff only), `prove-login-items-get.sh`, `prove-keyboard-shortcuts.sh` (`shortcut:52` enable).
- Keyboard Shortcuts: `shortcut:<id>` enable, `combo:<id>` remap, `restore-defaults run`. Modifier Keys GET (IOHID identity; hidutil set does not persist). Function Keys app list live-empty (Touch Bar Add picker); no mapping plist.
- Language `date-format` SET (`AppleICUDateFormatStrings.1`). `number-format` SET (`AppleICUNumberSymbols`).
- Keyboard brightness slider SET via `KeyboardBrightnessClient` (`keyboard-brightness` `low` on this host).
- Apple Account leftover (Private Relay, Hide My Email, sign-out) not flipped — `networkserviceproxy` is opaque; no new store trapped.
- Date & Time `24-hour-time` SET (`AppleICUForce24HourTime`). Automatic time / timezone stay GET.
- Language & Region `temperature` / `measurement` / `first-day-of-week` / `live-text` SET. Preferred Languages / Region stay GET.
- Displays GET `resolution=1680x1050` matches the apply token. Stage Manager GET `off` matches `GloballyEnabled=0`; Settings AX can lag until reopen.

## P2 — stay gated

Software Update install, Startup Disk bless, Transfer or Reset,
language-list mutation.
