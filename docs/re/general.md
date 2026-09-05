# General — hub catalog

Pane: `com.apple.systempreferences.GeneralSettings`
(`GeneralSettings.appex` inside System Settings.app).

Wave 1 implements the **hub only**. Children are wave 8 (Passwords also has a sidebar pane in wave 6).

## Info.plist `hosted_bundles` (13)

`presentsInSidebar = true`.

- `com.apple.SystemProfiler.AboutExtension`
- `com.apple.Software-Update-Settings.extension`
- `com.apple.settings.Storage`
- `com.apple.AirDrop-Handoff-Settings.extension`
- `com.apple.LoginItems-Settings.extension`
- `com.apple.Coverage-Settings.extension`
- `com.apple.Localization-Settings.extension`
- `com.apple.Date-Time-Settings.extension`
- `com.apple.Sharing-Settings.extension`
- `com.apple.Time-Machine-Settings.extension`
- `com.apple.Transfer-Reset-Settings.extension`
- `com.apple.Startup-Disk-Settings.extension`
- `com.apple.Profiles-Settings.extension`

Loctable is a title + blurb only. Each child is its own appex.

## Live AX (2026-09-02, 26.5.1)

Hub order (crate `HOSTED` matches this, not Info.plist order):

1. About
2. Software Update
3. Storage
4. AppleCare & Warranty
5. **AirDrop & Continuity** (not “Handoff”)
6. **AutoFill & Passwords** — extra vs Info.plist; binary string `com.apple.Passwords-Settings.extension`
7. Date & Time
8. Language & Region
9. Login Items & Extensions
10. Sharing
11. Startup Disk
12. Time Machine
13. Device Management
14. Transfer or Reset

Slint General is the hub: each row opens that hosted child and shows its options. Back / Escape returns to this list.

## About (read)

Matches System Settings → General → About (AX 2026-09-02):

| About UI | Source |
| --- | --- |
| Name | `scutil --get ComputerName` |
| MacBook Air | marketing family / SystemProfiler `CPU Names` |
| M1, 2020 | `~/Library/Preferences/com.apple.SystemProfiler.plist` → `CPU Names` (`MacBook Air (M1, 2020)`) |
| Chip | `machdep.cpu.brand_string` |
| Memory | `hw.memsize` → `N GB` |
| Serial number | IORegistry `IOPlatformSerialNumber` |
| macOS Tahoe | major of `ProductUserVisibleVersion` → marketing map |
| Version 26.5.1 | `ProductUserVisibleVersion` |

Also keeps `hw.model` (`MacBookAir10,1`) and build (`25F80`) for CLI/doctor — not on the default About chrome.

## SIP

`csr_get_active_config`. This host: SIP disabled (required for listener inject; product writes do not need inject). Proto lists `sip` after hub rows; it is **not** an Apple General control.
