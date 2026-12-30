# Appearance — trapped keys

Host: macOS 26.5.1 (25F80). Pane: `com.apple.Appearance-Settings.extension`.

Ghidra analysis HTTP was down (`127.0.0.1:8089` refused). Catalog + strings + live AX + `defaults` trap.

## UI (agent-device snapshot)

Appearance · Liquid Glass · Theme / Color · Text highlight · Icon & widget style · Icon theme Light/Dark/Auto · Icon, widget & folder color · Windows · Sidebar icon size · Tint window background with wallpaper color · Show scroll bars · Click in the scroll bar to.

## Stores (`NSGlobalDomain` via CFPreferences / cfprefsd — not a side sqlite)

Writes go through `CFPreferencesSetAppValue` so cfprefsd’s in-memory cache matches Settings. Do not write `.GlobalPreferences.plist` as a raw file.

| UI | Key | Values |
| --- | --- | --- |
| Appearance Light / Dark / Auto | `AppleInterfaceStyle` + `AppleInterfaceStyleSwitchesAutomatically` | absent = Light; `Dark`; Auto = switches=1 |
| Liquid Glass Clear / Tinted | `NSGlassDiffusionSetting` | `0` Clear, `1` Tinted (trapped 2026-09-02: Tinted write flipped False→True) |
| Accent color | `AppleAccentColor` / `AppleAccentColorVariant` / `AppleAquaColorVariant` | Red=0 Orange=1 Yellow=2 Green=3 Blue=4 Purple=5 Pink=6. **Trapped:** Purple `4→5`. **Graphite:** `AppleAccentColor=-1` + `AppleAquaColorVariant=6`. **Multicolor:** *deletes* `AppleAccentColor` (absent); Aqua stays 1. |
| Text highlight | `AppleHighlightColor` | RGB + name suffix. Settings popup: Blue / Purple / Pink / Red / Orange / Yellow / Green / Graphite (not only Blue+Green). Custom also in `com.apple.Appearance-Settings.extension` `AppleOtherHighlightColor`; its public token and write path remain untraced. `apply_field` rejects values outside the eight named presets before writing. |
| Icon & widget style | `AppleIconAppearanceTheme` (Style is stale) | **Default** deletes Theme. **Dark+Auto** → `RegularAutomatic`. **Clear+Auto** → `ClearAutomatic`. **Tinted+Auto** → `TintedAutomatic`. **Tinted+Light** → `TintedLight`. `AppleIconAppearanceStyle` stayed `Tinted`. Default hides Light/Dark/Auto; label becomes “Folder color”. |
| Icon tint | `AppleIconAppearanceTintColor` / `CustomTintColor` | e.g. Other + RGB |
| Sidebar icon size | `NSTableViewDefaultSizeMode` | 1 Small, 2 Medium, 3 Large |
| Tint window with wallpaper | `AppleReduceDesktopTinting` | inverted vs UI switch |
| Show scroll bars | `AppleShowScrollBars` | Automatic / WhenScrolling / Always |
| Click in scroll bar | `AppleScrollerPagingBehavior` | 0 next page, 1 jump to spot |

Live traps 2026-09-02 (restored home after): Pink `Accent=6`; Red `0`; Dark style → `RegularAutomatic` then Always → `RegularDark`; sidebar Small=1 Large=3 Medium writes 2; tint off → `AppleReduceDesktopTinting=1`; WhenScrolling / Always; jump `AppleScrollerPagingBehavior=1`; highlight preset `… Green`; icon tint `Red`. Crate roundtrip restored Blue / TintedAutomatic / Other / Medium. Open Appearance pane caches until you leave and re-enter.

2026-09-03: accent integer-only writes left `AppleAccentColorVariant` stale (`0.2039 0.3294 0.5411 1.00` while `AppleAccentColor=5` Purple) so chrome lagged. Highlight cycle in the proto was Blue/Green only; Settings popup lists all eight named colors. Crate now writes Variant + the AppKit named `AppleHighlightColor` string for each.

2026-09-05: prefs + `AppleColorPreferencesChangedNotification` still left menu-bar / traffic-light chrome on the previous accent. Live AppKit path is `NSColorSetUserAccentColor(NSUserAccentColor, YES)` (`NSColor_UserAccent.m`): updates `globalCachedAccentColor`, writes `AppleAccentColor` + `AppleAquaColorVariant`, posts `AppleAquaColorVariantChanged`. Graphite `-1`; Multicolor `-2`/`-3` (`NSUserAccentHasHardwareColor`). `NSColorModifyHighlightForChangedUserAccentKey` is a stub (returns 0) on 26.5.

Notifications (strings in Appearance.appex): `AppleInterfaceThemeChangedNotification`, `AppleColorPreferencesChangedNotification`, `AppleShowScrollBarsSettingChanged`, `AppleSideBarDefaultIconSizeChanged`, `AppleReduceDesktopTintingChanged`. Accent also needs `AppleAquaColorVariantChanged` + `NSSystemColorPreferencesChangedNotification`. Posted on the distributed center **and** Darwin/`notify_post`. Live Light/Dark/Auto also calls SkyLight `SLSSetAppearanceThemeLegacy` / `SLSSetAppearanceThemeSwitchesAutomatically` (prefs alone do not switch chrome).

Swift models in the binary: `AppearanceModel`, `GlassStyleModel`, `AccentColorModel`, `HighlightColorModel`, `IconAppearanceModel`, `SidebarIconModel`, `WallpaperTintingModel`.

## Golden Gate static catalog (2026-12-04)

Host: macOS 27.2.1 (26B131). Artifact: `/System/Library/ExtensionKit/Extensions/Appearance.appex/Contents/MacOS/Appearance`; Info.plist reports `DTPlatformVersion=27.2`, `DTPlatformBuild=26B109`, and bundle `com.apple.Appearance-Settings.extension`. SHA-256: `c549b15dd40fcb820803b7a8e92c053229ff2a60a2913b9820e30d08e05d559d`.

The shipped binary contains the localized label **More in Accessibility Settings**, accessibility description **Button that opens Accessibility settings.**, and target `x-apple.systempreferences:com.apple.Accessibility-Settings.extension?Seeing_Display`. `macho_xref.py` located the literal's code reference at `0x1000077f0`; headless GhidraVibe decompiled its enclosing `FUN_1000076b0`, whose path builds a Foundation `URL` and calls `NSWorkspace.openURL`. The source path string is `Appearance/AccessibilitySettingsSection.swift`.

This is static identification only. It does not establish that the link is visible in the current pane, nor that the target route opens successfully. Live AX and route acceptance remain open; no product surface should expose it as verified yet. The unrelated `Increase Contrast`, `Reduce Transparency`, and Liquid Glass warning strings were not counted as controls because this pass did not establish their UI context.

## Golden Gate live retest (2026-12-05)

Host: macOS 27.2.1 (26B131). Appearance.appex: `DTPlatformVersion=27.2`,
`DTPlatformBuild=26B109`, SHA-256
`c549b15dd40fcb820803b7a8e92c053229ff2a60a2913b9820e30d08e05d559d`.
The live AX tree exposed the Appearance, Liquid Glass preview, Color, Icon &
widget style, Windows, scrolling, and Accessibility link groups. The current
Accessibility button label includes an ellipsis (`More in Accessibility
Settings…`). The Liquid Glass group contains a `Liquid Glass Tint Amount`
slider at value 0 alongside preview content; its effect and persisted store
remain unproven and are tracked as identified.

The live **More in Accessibility Settings…** button was pressed once; System
Settings opened Accessibility → Display, matching the statically identified
`Seeing_Display` route. This confirms the handoff only; Display content remains
outside this Appearance acceptance pass.

Live accent retest: pressing Red in Settings changed `AppleAccentColor` from 4
to 0; `AppleAccentColorVariant` remained the prior Blue RGB string. `ss2 get
appearance accent` returned `red`. `ss2 set appearance accent blue` restored
`AppleAccentColor=4`, the Blue RGB variant and Aqua variant 1; the reloaded AX
selection read Blue. Treat the integer as the current selected color and do not
assume Settings refreshed every legacy companion key.

Live scrollbar retest found a type change. Tahoe stored this value as an
integer; after Settings selected **Jump to the spot that’s clicked**,
`defaults read-type -g AppleScrollerPagingBehavior` reported `boolean`, value
1. The previous crate getter accepted only CFNumber and incorrectly returned
`next-page`. `appearance::get()` now falls back to the boolean getter when the
integer representation is absent. With the rebuilt CLI, Settings Boolean true
read as `jump`; a crate write of `jump` stored integer 1 and Settings selected
that option after pane re-entry. Restored integer 0 / `next-page`, verified by
the CLI, defaults and re-entered Settings AX (`Jump to the next page` value 1).
The Appearance baseline is restored.

### Liquid Glass Tint Amount (headless GhidraVibe, 2026-12-05)

The current live AX tree shows the slider in the Liquid Glass preview group at
value 0. GhidraVibe 5.14.2-headless was healthy, with the imported
`AppearancePreferencesFramework` program loaded from the current system dyld
shared cache. Narrow function-name search found
`GlassStyleModel.setTintAmount`, `previewTintAmount`, and `commitTintAmount`.
The decompiled model setter clamps its Float input to 0...1 before storing it
in the observable model. The preview and commit methods dispatch through
separate framework paths. The commit path remains indirect in this analysis;
no committed preference key, notification, or change to system appearance was
established. Treat the 0...1 model clamp as static evidence, not proof of the
slider's effective UI range or persistent behavior.

### Liquid Glass Tint Amount — trapped (2026-12-05, 27.2.1)

| Key | Type | Role |
| --- | --- | --- |
| `NSGlassTintAmount` | float 0…1 | **Committed store** for Liquid Glass Tint Amount |
| `NSGlassBuddyTintAmount` | float | Setup Buddy sibling — do not write from crate |
| `NSGlassDiffusionSetting` | bool/int | Clear / Tinted (already verified) |

**Settings → store (proven):** Computer Use `AXSlider` description
`Liquid Glass Tint Amount`. `AXValue` / `computer_set_value` does **not**
commit. `increment` / `decrement` do: `0.0 → 0.1 → 0.2` (and back). Buddy key
stayed `0`. Restored to `0.0` via `defaults write -g NSGlassTintAmount -float 0`.

**Direct write:** `defaults write -g NSGlassTintAmount -float 0.5` reads back
`0.5` immediately.

**Public API:** key `liquid-glass-tint-amount`, percent tokens `0`…`100`
(same pattern as Displays brightness). Store float stays inside
`appearance.rs`. Crate + `ss2` + Slint (`Kind::Slider`) wired.

**Verified 2026-12-05:** `ss2 set appearance liquid-glass-tint-amount 50` →
`defaults` `0.5` → `ss2 get` `50`. Quit/reopen Appearance → Swift AX
`AXSlider` **Liquid Glass Tint Amount** `value=0.5`. Restored to `0`.
Notify uses `AppleInterfaceThemeChangedNotification` (open pane may need
re-entry; prove used relaunch).

**GG 27.2.1 re-prove 2026-12-06:** crate→AX PASS after Desktop↔Appearance bounce
(`value=0.5`). Soft navigate while Settings held in-memory `0.5` could rewrite
prefs after a crate restore — **cold `killall 'System Settings'`** then write
`0` → relaunch → AX `0`. Swift AX scripts still broken (`-target-arch-variant`);
use `/tmp/ss2-ax-slider` (ApplicationServices C) or Computer Use.

## Read-only current store spot check (2026-12-15)

On macOS 27.2.1 (26B131), `cargo run -p ss2 -- get appearance` read the current
settings without writing them. The reported values were theme `dark`, Liquid
Glass `clear`, tint amount `0`, accent `blue`, highlight `blue`, icon style
`tinted`, icon theme `light`, icon tint `Other`, sidebar `medium`, wallpaper
tint `on`, scroll bars `automatic`, and scroll click `next-page`. Paired
read-only `defaults` queries agreed for the checked underlying representations:
`AppleInterfaceStyle=Dark`, `NSGlassTintAmount=0`, `AppleAccentColor=4`,
`AppleHighlightColor` held the Blue RGBA value, `AppleIconAppearanceTintColor`
was `Other`, `AppleIconAppearanceTheme` was `TintedLight`, and
`AppleScrollerPagingBehavior=0`.

This is a current CLI/store consistency spot check, not a new Settings UI or
visual-effect acceptance pass. It does not establish that every Appearance
control is accepted in the Rust and Slint replacement; GG #67 remains partial.

## Read-only store regression recheck (2026-12-19)

**Source:** clean checkout at `ee6dcbac2898256762079e3eba920c766bf0a0ad`, built
with `cargo run --locked -p ss2 -- get appearance`. **Host:** `sw_vers` reported
macOS 27.2.1 (26B131).

The CLI returned theme `dark`, Liquid Glass `clear`, tint amount `0`, accent
`blue`, highlight `blue`, icon tint `Other`, icon style `tinted`, icon theme
`light`, sidebar `medium`, wallpaper tint `on`, scroll bars `automatic`, and
scroll click `next-page`. Read-only `defaults` queries matched the checked
store values: `AppleInterfaceStyle=Dark`, `NSGlassTintAmount=0`,
`AppleAccentColor=4`, Blue `AppleHighlightColor`,
`AppleIconAppearanceTintColor=Other`, `AppleIconAppearanceTheme=TintedLight`,
and `AppleScrollerPagingBehavior=0`.

The command only read settings. This is API/store regression evidence, not a
live Settings AX or visual-effect check, and does not expand GG #67 acceptance.

## Percent-token boundary regression (2026-12-20)

**Source before fix:** `7aafecf9c0692700283e5fe071133e7dd60b5b4d`. The Slint
`Kind::Slider` commit path sends `round(level * 100)`, defining public values as
integer percentages from 0 through 100. The crate parser and UI paint function
both treated inputs at or below 1 as normalized fractions. Thus public token
`1` displayed and stored as 100% instead of 1%.

The crate now parses every finite numeric input as a percentage and rejects
non-finite input; the UI maps the same public percentage to its visual level.
The `ss2` surface passes the public token through unchanged. TDD first reproduced
the failure against the old behavior. After the fix, these focused tests passed:

- `cargo test --locked -p system-settings-core --lib slider_percent_tests` — 2 passed.
- `cargo test --locked -p system-settings --bin system-settings slider_percent_tests` — 1 passed.

No host setting was changed. This is source-contract regression evidence, not a
live Settings AX comparison or full Appearance acceptance result.

## Public picker token validation (2026-12-28)

Source baseline: `b5e00dc` (`docs(general): record headless Golden Gate recheck`).
Static inspection of `appearance::apply_field` found that invalid values for
theme, Liquid Glass, icon theme, sidebar size, scroll bars, scroll click, and
wallpaper tint fell through to valid default values. The crate now accepts the
named values returned by the corresponding Appearance enums (`light` / `dark`
/ `auto`, `clear` / `tinted`, `small` / `medium` / `large`, `automatic` /
`when-scrolling` / `always`, `next-page` / `jump`) and boolean `on` / `off`;
other values return `Unsupported` before the setter runs. This keeps the
existing Rust, `ss2`, and Slint token contract while preventing an input typo
from writing a different setting. This is a source-only change: no build,
tests, or live Settings probe were run, and GG #67 remains partial.

## Icon tint picker input validation (2026-12-30)

Source baseline: `a29b694` (`fix(wallpaper): restrict shuffle interval writes`).
The Appearance setter previously wrote any string to
`AppleIconAppearanceTintColor`, while Slint exposed a fixed nine-item picker.
The crate now publishes the Settings option list once, the Slint cycle uses
that same list, and the setter accepts only those values (`Other`, Red, Orange,
Yellow, Green, Blue, Purple, Pink, Graphite). Other inputs return before a
preference write. The public option spelling and current store representation
are unchanged. No build, tests, or live Settings probe were run.
