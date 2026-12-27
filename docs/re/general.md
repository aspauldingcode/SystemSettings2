# General — hub catalog

Pane: `com.apple.systempreferences.GeneralSettings`
(`GeneralSettings.appex` inside System Settings.app).

Wave 1 implements the **hub only**. Children are wave 8 (Passwords also has a sidebar pane in wave 6).

## Info.plist `hosted_bundles` (14, Golden Gate 27.2.1 / 26B131)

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
- `com.apple.Passwords-Settings.extension`

Loctable is a title + blurb only. Each child is its own appex.

## Live AX (2026-09-02, Tahoe 26.5.1 / 25F80)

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

## Golden Gate static catalog (2026-12-04, 27.2.1 / 26B131)

Read-only disk inspection of
`/System/Library/ExtensionKit/Extensions/GeneralSettings.appex` shows
`SettingsExtensionAttributes.hosted_bundles` now contains 14 entries, with
`com.apple.Passwords-Settings.extension` at index 13. That bundle was absent
from the 26.5.1 hosted list and had been recorded as a hub-only extra. The
Golden Gate binary reports `GeneralSettings-2027.1.1`, contains
`GeneralSettingsList.swift` source references, and still exposes identifiers
for all 14 known hub items in its string catalog. This is static inventory
evidence; it does not establish current live AX order, conditional visibility,
or deep-link behavior. Those remain in GG-65 acceptance.

## Golden Gate headless static recheck (2026-12-27)

The installed GeneralSettings executable is build `2027.1.1` on 27.2.1
(26B131), with universal Mach-O SHA-256
`170035265793b8c1a89cf1cc133d5192d8adb999517b848cc34a113e14306e14`.
Headless Ghidra loaded its arm64e slice
(`3d8d4f7be8ecf76bda9a980b6a3d0d0f0dcdddce33ba26675f88b827f68afef`).
The `AutoFill & Passwords` title is referenced from the General row-label
switch at `0x100004ae0`; the binary also contains the Passwords bundle ID and
the managed-badge list-rebuild log string. These observations confirm that the
row label and managed-state refresh code remain in this build. They do not
show which account or management states suppress the row. The available
headless analysis did not recover a usable function body for that path, so
GG-65 conditional-visibility acceptance remains open and this feature stays
partial. No account, profile, or device-management state was changed.

## Golden Gate live hub retest (2026-12-05)

On macOS 27.2.1 (26B131), the live AX tree exposed all 14 hub rows in this
order: About, Software Update, Storage, AppleCare & Warranty, AirDrop &
Continuity, AutoFill & Passwords, Date & Time, Language & Region, Login Items
& Extensions, Sharing, Startup Disk, Time Machine, Device Management, and
Transfer or Reset. This matches the crate's current `HOSTED` catalog and
confirms Passwords is visible in the live hub. Conditional visibility across
account/device/management states remain open under GG-65.

**Deep-link (2026-12-05):** `x-apple.systempreferences:com.apple.Passwords-Settings.extension`
opens the **AutoFill & Passwords** pane (cryptex
`PasswordsSettingsExtension.appex`, PasswordManagerUI). Live chrome:
AutoFill Passwords and Passkeys toggle, AutoFill from (Passwords), Delete
After Use, Set Up Codes In. Child `passwords` section still catalog-only
(`identify`); store traps for those toggles are the next write.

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

## Golden Gate About API recheck (2026-12-19)

**Source:** clean checkout at `4ab2be0ed7fb4188eb4a90ba61359deeafcd7b20`,
built with `cargo run --locked -p ss2 -- get general`. **Host:** macOS 27.2.1
(26B131).

The public GET returned `model=MacBook Air`, `chip=Apple M1`, `memory=16 GB`,
`macos=macOS Golden Gate`, `version=27.2.1`, and `build=26B131`. `system_profiler
SPHardwareDataType` agreed on MacBook Air, Apple M1, and 16 GB; `sysctl` agreed
on Apple M1 and 17179869184 bytes. No serial number was captured. These reads
confirm current CLI/source consistency only; About-pane AX was not compared in
this recheck, so the historical verified status is unchanged.

## SIP

`csr_get_active_config`. This host: SIP disabled (required for listener inject; product writes do not need inject). Proto lists `sip` after hub rows; it is **not** an Apple General control.
