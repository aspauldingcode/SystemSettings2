# Wallpaper — imported from macos-wallpaper-daemon-rse

Do not reverse this pane from zero. Port [aspauldingcode/macos-wallpaper-daemon-rse](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse) into Rust. Local clone: `/Users/8amps/src/macos-wallpaper-daemon-rse`. Full notes: `docs/RE-Tahoe-26.5.md` in that repo.

Host: macOS Tahoe 26.5.1 (25F80). Pane: `com.apple.Wallpaper-Settings.extension`.

## Product path (not AppleScript)

`NSWorkspace.setDesktopImage` / osascript / `setLegacyDesktopPictureConfiguration` set **one** Mission Control space. Settings → **Show on all Spaces** is `WallpaperUserSettings.allDisplays` written into:

```
~/Library/Application Support/com.apple.wallpaper/Store/Index.plist
```

then WallpaperAgent (`com.apple.wallpaper.agent`) is notified / kickstarted.

## Show on all Spaces

| Settings UI | Swift | Index.plist |
| --- | --- | --- |
| ON | `WallpaperUserSettings.allDisplays(content)` | `AllSpacesAndDisplays.Type=individual` + Desktop + Idle; `Spaces={}` `Displays={}` |
| OFF | `perDisplaySpace([DisplaySpace:content])` | `Spaces[uuid].Displays[displayId]` populated |

ON was trapped live: Index.plist collapsed ~36 KB → ~1 KB when the switch flipped.

**OFF trapped 2026-12-05 (Golden Gate 27.2.1):** Settings AXCheckBox → `all-spaces=off`.
Index shape (artifact `artifacts/re/wallpaper/Index-all-spaces-off.plist`):

| Key | ON (all-displays) | OFF (per-Space) |
| --- | --- | --- |
| `AllSpacesAndDisplays` | `Type=individual` + Desktop + Idle | `Type=idle` + Idle only |
| `Spaces` | empty `{}` | Space UUID → `Default` + `Displays` (Desktop+Idle) |
| `Displays` | empty `{}` | display UUID → Desktop+Idle `Type=individual` |

Restored ON via Settings. Live Space + display UUIDs from `com.apple.spaces`
(`space_uuids` / `active_display_uuids`) — never hardcode host ids.

Crate path (2026-12-05): `set_show_on_all_spaces(false)` rebuilds that Index shape
via `enable_per_space_displays` using live `space_uuids` + `ManagedDisplayID`
(`active_display_uuids`); `true` collapses with `enable_all_displays`.
Catalog `all-spaces` is `Access::Set`; ss2 + Slint Toggle.

**Prove:** `ss2 set wallpaper all-spaces off` → Index Type=idle, 1 Space + 1
Display (same UUIDs as Settings trap); `on` → individual + empty Spaces/Displays.

### Current-source/store read check (2027-01-01)

On macOS 27.2.1 (26B131), source revision
`2ec5b10a015b8d4e90a89b8d21104c958638162c` built through the repository's Nix
development shell; `cargo run --locked -p ss2 -- get wallpaper all-spaces`
reported `on`. A read-only parse of the current user Index found
`AllSpacesAndDisplays.Type=individual`, empty `Spaces` and `Displays`, and
present `Desktop` and `Idle` children. This matches the persisted ON shape
established by the 2026-12-05 Settings trap. It is a crate-to-store current
source check only; no Settings AX comparison, write, or host change occurred.
It does not add whole-pane acceptance credit.

XPC (Settings, not our product path):

```
WallpaperSettingsManager.updateDesktopWallpaperUserSettings(_:)
  → AgentXPCMessage.updateDesktopWallpaperUserSettings(WallpaperUserSettings)
  → mach service com.apple.wallpaper.agent
```

Rust should write the **persistence half** (Index.plist shape) + `CFNotification` `com.apple.wallpaper` + `launchctl kickstart gui/$UID/com.apple.wallpaper.agent`.

Turning the toggle **off** previously assumed full `snapshotAllSpaces` (~90 UUIDs).
Live OFF on this host only filled **current** Space + display — that is the write target.

### WallpaperAgent current-build static pass (2026-12-04)

Host: macOS 27.2.1 (26B131). Source binary:
`/System/Library/CoreServices/WallpaperAgent.app/Contents/MacOS/WallpaperAgent`
(universal arm64e + arm64e.x1; arm64e slice analyzed; SHA-256
`3b6291c695d76470f5efbbc409b31cfc65b6dcd3b82864977780bc7a81f803c9`).
GhidraVibe 5.14.2-headless / Semeru 21 health was green.

Headless strings include `snapshotAllSpaces(sender:)`, the `snapshotAllSpaces`
XPC selector, `AgentXPCProtocol.snapshotAllSpaces`, and the
`WallpaperUserSettings.perDisplaySpace` case. The `AgentListener.init` symbol
decompiles to an indirect function-pointer jump; Ghidra did not resolve a
concrete `snapshotAllSpaces` handler or its store reconstruction. This confirms
the existing protocol lead, not a new implementation path; turning the toggle
off remains unsupported in the crate.

### Call-site follow-up (2026-12-05)

GhidraVibe 5.14.2-headless, using the current `WallpaperAgent` arm64e slice,
resolved the `snapshotAllSpaces(sender:)` string reference at `0x10000cf1c`
inside `FUN_10000ce7c`. The decompile constructs an async continuation and
invokes a callback loaded from a context vtable (`(**(code **)(lVar1 + 8))`).
That establishes an async dispatch path around the selector string, but does
not identify the callback implementation or prove that it reconstructs
per-Space records. The protocol handler and OFF write remain unresolved; no
crate behavior changes follow from this call site.

### Wallpaper extension button candidates (2026-12-05)

Host: macOS 27.2.1 (26B131). Artifact:
`/System/Library/ExtensionKit/Extensions/Wallpaper.appex/Contents/MacOS/Wallpaper`;
Info.plist reports `DTPlatformVersion=27.2` and `DTPlatformBuild=26B112`.
Binary SHA-256: `c34c0a557dbdbabed2af6e85c60ae4926ea6b21381489a3ab9a1ad56f5ace44a`;
the binary version string is `WallpaperMac-313.1.14.401`. GhidraVibe
5.14.2-headless analyzed its arm64e slice.

The current `Localizable.loctable` includes **Screen Saver…**
(`SCREEN_SAVER_BUTTON_TITLE`) and **Clock Appearance…** (`CLOCK_APPEARANCE`).
`macho_xref.py` maps them to code references at `0x10004ac5c` and
`0x10004af40`, both inside `FUN_10004a7a4`. The Ghidra decompile shows SwiftUI
button construction with the localized key. The Screen Saver… action
(`FUN_10004ccf4` → `FUN_100006934`) updates
`Controller._showScreenSaverSheet`; the attached sheet content closure resolves
to `FUN_10004b45c`. The Clock Appearance… action (`FUN_10004ccbc` →
`FUN_1000066a0`) updates `Controller._showClockAppearance`; its attached
popover content closure resolves to `FUN_10004b77c`. This establishes the
static button actions and presentation types, but not current live visibility
or the rendered contents of either surface. The
`ON_SCREEN_SAVER_AND_LOCK_SCREEN` string is an additional clock-mode label, not
counted as a new feature because `clock-large` already covers the mode selector.

### Screen-saver timing warning candidate (2026-12-05)

The same `Wallpaper.appex` build includes `ScreenSaverWarningView`,
`ScreenSaverSettingsViewModel._displaySleepInSeconds`, and localized keys
`%@_DISPLAY_SLEEP_TIMING` and `LOCK_SCREEN_SETTINGS`. The warning copy says the
display may sleep before the screen saver starts and names Lock Screen Settings
as the place to manage timing. Treat the separate **Lock Screen Settings…**
label as a navigation candidate; the binary did not yield a direct code xref for
that key, so a live link or its route is not yet proven.

Headless Ghidra decompiles `FUN_1000269a8` as a read of
`IOPMCopyPMPreferences()`: it selects the `AC Power` dictionary, reads the
`Display Sleep Timer` value, converts its numeric minutes to seconds, and uses
1200 seconds when the value is absent or not numeric. Its resolved caller is
`FUN_10006c2d0`, a broader refresh routine that also reloads other settings and
publishes changed view-model properties. That call edge confirms the value is
part of the screen-saver settings model refresh, but it does not reveal a branch
or condition tied to `ScreenSaverWarningView`. Connecting the value to the
warning predicate remains an inference from the view-model field and localized
copy. The exact show/hide condition and current live visibility remain open.
This is read-only timing context; it does not justify a new store write or
changing host power settings.

**Host predicate proven (2026-12-06, no power write):** show when
`0 < displaySleepSeconds < idleTime` (`idleTime` Never/`0` → hidden).

| Probe | displaysleep | idleTime | AX |
| --- | --- | --- | --- |
| Home | 60 min → 3600s | 1200 (After 20 minutes) | warning **absent** |
| Force | same 3600s | 7200 (After 2 hours) | Warning: "Display will sleep before screen saver starts. You can manage the timing in Lock Screen Settings." |
| Restore | same | 1200 | warning **gone** |

Do not flip `pmset` to force the banner — only change ByHost `idleTime` via the
sheet popup (and restore). "Lock Screen Settings" is inline StaticText CTA, not
a separate AXButton. Preference URL
`x-apple.systempreferences:com.apple.Lock-Screen-Settings.extension` opens Lock
Screen pane (proven). Crate `lock-screen-settings run` shells that URL.
Attributed-link click hit-test still open.

The generic REA Ghidra provider could not open this target because it validates
the installed GhidraVibe fork as an upstream Ghidra tree and expects
`support/analyzeHeadless`. The fork's own `ghidra-vibe-mcp-headless` service
loaded the arm64e slice and completed analysis; its stdio bridge then returned
the caller and decompiles. Keep this route headless and do not treat generic
REA-provider unavailability as GhidraVibe being down.

## Image choice

Provider `com.apple.wallpaper.choice.image`. Configuration bplist:

```
{ type = imageFile, url = { relative = file://… } }
```

`EncodedOptionValues` placement `Crop` = UI **Fill Screen**. Scale strings for C ABI: `fill|crop|fit|stretch|center` (`fill`/`crop` = Fill Screen).

Your Photos import copies into:

```
~/Library/Containers/com.apple.wallpaper.extension.image/Data/Library/Caches/<UUID>.<ext>
```

and appends `ChoiceRequests.ImageFiles` on `com.apple.wallpaper.extension.image` prefs.

This host’s current store (2026-09-02): `allDisplays` / `Type=individual`, Desktop + Idle imageFile, placement Crop. **No sqlite in `Store/`** — `Index.plist` is the wallpaper database (WallpaperAgent’s in-memory copy is that file + notify/kickstart).

Desktop image: `…/wallpaper.extension.image/…/Caches/6278B119-….png`. Idle: `~/.cache/dendritic/lutgen/lake/tokyo-night-moon/light.png`.

## Live pane catalog (agent-device, 2026-09-02)

Wallpaper.appex URL `x-apple.systempreferences:com.apple.Wallpaper-Settings.extension`.

Top chrome: **Screen Saver…** (`SCREEN_SAVER_BUTTON_TITLE`), **Clock Appearance…** (`CLOCK_APPEARANCE`). Preview AX was `questionmark.square.dashed` (cache image, not a missing wallpaper).

**Show on all Spaces** is not in the AX tree on this host while `Index.plist` is already `allDisplays` (Spaces/Displays empty). Do not guess a hidden switch; store is ON. OFF needs `snapshotAllSpaces` → crate `Unsupported`.

Gallery groups (scroll): Dynamic Wallpapers (Sequoia, Macintosh, Sonoma), Your Photos (`light` ×2), Landscape (Sequoia Sunrise, Sonoma Horizon, Goa Beaches), Cityscape (Los Angeles Overpass, London Evening, New York Night), Underwater, Earth, Mac (Mac Blue / Pink / Yellow). Each group has **Show All**.

## Golden Gate live pane retest (2026-12-05)

On macOS 27.2.1 (26B131), the live AX tree exposed **Show on all Spaces** as
an `AXSwitch` with value 1 while the current store already reports
`all-spaces=on`. This differs from the Tahoe snapshot above, where the control
was absent from AX in the same all-displays state. The current gallery also
includes a **Golden Gate** tile in Dynamic Wallpapers. The existing setting
was left ON. **OFF trapped 2026-12-05 (later same day):** Settings AXCheckBox
press → `all-spaces=off`. Index changes:

| Key | ON (all-displays) | OFF (per-Space) |
| --- | --- | --- |
| `AllSpacesAndDisplays` | `Type=individual` + Desktop + Idle | `Type=idle` + Idle only |
| `Spaces` | empty `{}` | one Space UUID → `Default` / `Displays` |
| `Displays` | empty `{}` | one display UUID (this host) |

Artifact: `artifacts/re/wallpaper/Index-all-spaces-off.plist`. Restored ON via
Settings. Crate `set_show_on_all_spaces(false)` now rebuilds Spaces/Displays
from the live `com.apple.spaces` Space UUIDs and `ManagedDisplayID` (never a
hardcoded host UUID), and `true` collapses back to `AllSpacesAndDisplays` with
empty Spaces/Displays.

## Choose File / proto picker (live 2026-09-03)

Slint proto `desktop` / `idle` / `import-photo` open the system `choose file` panel, then call `wallpaper::apply_field` (same as `ss2 set wallpaper desktop <png>`).

Probe `/tmp/SS2-FILEPICKER-PROBE.png` (lime 64×64):

1. `import_photo` appended `ChoiceRequests.ImageFiles` (catalog 55→56) with `originalURL=file:///private/tmp/SS2-FILEPICKER-PROBE.png` and cache copy `…/Caches/18d1ee95a38206d8-37859.png`. Record keys match RSE `ImageFile` (`dateAdded`, `originalURL`, `originalURLBookmarkData`, `copyURL`). Bookmark bytes are empty (Settings writes a security-scoped bookmark); Settings still listed the tile.
2. First apply failed because Index still pointed at deleted cache `6278B119-…png`. Crate now treats a missing idle/desktop file as absent and applies the pick to both.
3. After apply: Index `AllSpacesAndDisplays.Type=individual`, Spaces/Displays empty, Desktop+Idle `imageFile` → the cache copy. Live desktop painted lime. Settings → Wallpaper → Your Photos gained button **SS2-FILEPICKER-PROBE**. Clicking it: AX `SelectedDesktop: SS2-FILEPICKER-PROBE`, tile `[selected]`, **Fill Screen**, **Show on all Spaces** switch `1`.
4. Restored `ss2 set wallpaper images` to `~/.cache/dendritic/lutgen/tokyo/tokyo-night-moon/light.png` (originalURL of the missing 6278B119 cache). Artifacts: `artifacts/proof/desktop-after-probe.png`, `settings-wallpaper-probe.png`, `settings-wallpaper-probe-selected.png`.

### Screen Saver sheet (`ScreenSaverSheet`)

| UI | Store (trapped) |
| --- | --- |
| Start Screen Saver… **After 20 minutes** | `defaults -currentHost` `com.apple.screensaver` **`idleTime=1200`** |
| After 10 minutes (probe) | **`idleTime=600`**. Created `~/Library/Preferences/ByHost/com.apple.screensaver.<hostUUID>.plist` |
| **Never** | **`idleTime=0`**. AX label `Never`. Restored 1200 via menu. |
| After 2 hours, 30 minutes | **`idleTime=9000`** (miss-click; restored). Warns display may sleep first. |
| Use Screen Saver | Section header over Automatic / Custom. Not a standalone switch on this host. Same store as mode. `SHOW_AS_WALLPAPER` loctable unused in this AX. |
| **Automatic** | Index `AllSpacesAndDisplays.Type=linked` + `Linked` = previous Desktop node (imageFile). Idle dropped. `SystemDefault` same. Size ~1460 → 891. WallpaperAgent: `useAsDesktopWallpaperAndScreenSaverWallpaper`. |
| **Custom** | `Type=individual` + Desktop + Idle. Home Idle is the dendritic lutgen PNG, not the selected Tahoe Day gallery tile. |

Settings path: `ScreenSaverSettingsViewModel` / `ScreenSaverDefaults.setDelay:`. User-level `defaults read com.apple.screensaver` does **not** show `idleTime` — only current-host / ByHost.

Crate write of `idleTime` updates ByHost immediately; an **open** sheet stayed on the old label until the menu was used again.

Tahoe Day selected in the Custom gallery is the Screen Saver preview (`SelectedScreenSaver: Tahoe Day`); Idle/lock remains the dendritic imageFile until Automatic links them.

### Clock Appearance

Popover `ClockAppearanceView` / `ClockAppearanceViewModel`. Live stores trapped 2026-09-04 (inject host dump + DSC `LUIClockSettings` + Wallpaper.appex AllCases). Same controls on Lock Screen (`ClockDisplayOption`).

| UI | Store |
| --- | --- |
| Six `12` font tiles | `soft` `rounded` `stencil` `newYork` `slab` `rail`. System `/Library/Preferences/com.apple.loginwindow` **`ClockFontIdentifier`**. Per-user `/var/db/Wallpapers/<GeneratedUID>/ClockSettings.plist` **`FontIdentifier`**. `SAWriteClockSettings:toURL:reply:` / writeconfig. |
| Weight slider | loginwindow **`ClockFontWeight`** (int, home **361**). ClockSettings **`FontWeight`** (real, alex file `361.607…`). Range 0…1000 (`_normalizedFontWeight`). Auth: Settings proceeds without SFAuthorization on failure. |
| Show large clock | `ClockDisplayOption` = **`ShowsBigClock`** (ClockSettings, default true) **+** ScreenSaverDefaults **`showClock`** (ByHost `com.apple.screensaver`, `_SSDShowClock`). Home **On Lock Screen** (`ShowsBigClock` implicit true, `showClock` absent/false). **On Screen Saver and Lock Screen** sets `showClock`. **Never** clears `ShowsBigClock`. |

Writes of loginwindow + `/var/db/Wallpapers/…/ClockSettings.plist` need administrator (Wallpaper.appex has `com.apple.private.admin.writeconfig`). `showClock` is a user ByHost write. Notify `com.apple.loginwindow` / `com.apple.screensaver` / `com.apple.wallpaper`. Restore home `soft` / `361` / `on-lock-screen` after probes.

## C ABI to preserve

```c
int wallpaperkit_apply_all_spaces(const char *path, const char *scale, int also_idle);
const char *wallpaperkit_last_error(void);
```

`also_idle` copies the same image into Idle (lock). Export the same symbols from `system-settings-core` (or a thin alias) so dendritic can `dlopen` this crate instead of `libWallpaperKit.dylib`.

## Gallery (live catalog, 2026-09-04)

Settings English sections, assembled from Desktop Pictures + aerials `entries.json` + Solid Colors. Crate `wallpaper::gallery()` / `ss2 get wallpaper gallery`. Apply: `ss2 set wallpaper selection <id>`.

| Section | Count | Source |
| --- | --- | --- |
| Dynamic Wallpapers | host | Tahoe / Sequoia / Macintosh / Sonoma (extension providers) + every `isDynamic` Desktop Picture (Ventura, Monterey, Catalina, Big Sur, The Lake, Solar Gradients, …) |
| Your Photos | host | `ChoiceRequests.ImageFiles` |
| Landscape | 79 | aerials `AerialCategoryLandscapes` |
| Cityscape | 30 | `AerialCategoryCities` |
| Underwater | 21 | `AerialCategoryUnderwater` |
| Earth | 22 | `AerialCategorySpace` (UI **Earth**) |
| Mac | 4 local HEIC + 4 aerial | Desktop Pictures + `AerialCategoryMac` |
| Shuffle Aerials | 5 | Shuffle All / Landscape / Cityscape / Underwater / Earth |
| Pictures | ordered `.heic` / `.madesktop` | `/System/Library/Desktop Pictures` |
| Colors | 19 presets + Colors (shuffle) + Custom Color + Random | Solid Colors + `choice.color` |

**Previews:** aerial thumbs are already PNG (`~/…/aerials/thumbnails/<uuid>.png`). HEIC thumbs rasterize via `sips` into `~/Library/Caches/ss2-wallpaper/`. Undownloaded tiles still have a preview.

**Download + set:** selecting a remote aerial `curl`s `url-4K-SDR-240FPS` into `aerials/videos/`. `.madesktop` stubs download MobileAsset `com.apple.MobileAsset.DesktopPicture` zips into `~/Library/Application Support/com.apple.mobileAssetDesktop/`. WallpaperAgent loads the **flat** file `mobileAssetDesktop/<DesktopPictureID>.heic` (not `AssetData/` inside the zip). The crate copies the unpacked HEIC there. Apply is `choice.dynamic` + `systemDesktopPicture` → the `.madesktop` URL. Extra config keys make the dynamic extension throw and the desktop falls back to Tahoe Day.

**Download progress (crate + clients):** `wallpaper::selection_progress()` while `apply_selection` runs on a background thread from the Slint proto. Phases: `downloading` (curl `.part` size vs `Content-Length`), `unpacking` (MobileAsset zip), `applying` (Index commit). Public: `ss2 get wallpaper download-phase|download-percent|download-id|download-detail`. Proto row shows `phase N%` + bar on the active tile; errors surface in `download-detail`.

The gallery downloader bounds the optional content-length request to 20 seconds
to connect / 30 seconds total, and each video or MobileAsset transfer to 20
seconds to connect / 30 minutes total. A child wait error kills and reaps
`curl`, removes its `.part` file, and returns an error so progress can leave the
active state. These are source-level failure bounds; no network download was
started in the 2027-01-01 review.

**Colors:** public tokens `black` … `yellow` (19), `shuffle` (Settings Colors tile, `{type=shuffle}`), `custom` / `#rrggbb`, `random`. **Random** writes a different preset into each Mission Control space (`com.apple.spaces` UUIDs) and ignores Show on all Spaces.

**Colors shuffle extras** (only when selection is `color:shuffle`; otherwise `—`):

| Settings English | Public key | Tokens |
| --- | --- | --- |
| Shuffle | `shuffle-interval` | `every-5-seconds` `every-1-minute` `every-5-minutes` `every-15-minutes` `every-30-minutes` `every-1-hour` `every-1-day` `on-login` `on-wakeup` |
| Randomly | `shuffle-randomly` | `on` / `off` |
| Gradient | `gradient` | `on` / `off` |

Store: `EncodedOptionValues.values.shuffleFrequency.picker._0.id` (`thirtyMinutes`, …) plus `shuffleRandomly` / `shouldGenerateGradient` as `toggle._0`. Crate write 2026-09-04 (`every-5-minutes` + Gradient on) survived WallpaperAgent notify; `Content.ShuffleFrequency` is not persisted. Settings default: Every 30 Minutes, Randomly on, Gradient off. Applying any extras key selects the Colors tile first if needed. `color:random` is **not** the Randomly checkbox. Desktop/idle restored to dendritic tokyo/lake after the probe.

**Dynamic style:** `automatic` / `light` / `dark`. Apply uses the same WallpaperAgent providers Settings writes — not a still HEIC (that falls back to Tahoe default):

| Tile | Provider |
| --- | --- |
| Tahoe | NeptuneOne `TahoeLight.heic` / `TahoeDark.heic` (`choice.image` / `systemDesktopPicture`) |
| Sequoia | `com.apple.wallpaper.choice.sequoia` + `appearance` |
| Sonoma | `com.apple.wallpaper.choice.sonoma` + `appearance` (movie set under Desktop Pictures/.wallpapers/Sonoma) |
| Macintosh | `com.apple.wallpaper.choice.macintosh` + `appearanceMode` |
| Ventura | `com.apple.wallpaper.choice.ventura` (petal renderer) |
| Monterey | `com.apple.wallpaper.choice.monterey` (canyon renderer) |
| Catalina / Big Sur / Solar Gradients / The Lake / other `isDynamic` | `com.apple.wallpaper.choice.dynamic` + downloaded HEIC URL + `appearance` / `dynamicStyle` |

**Show on all Spaces** is unchanged (ON = `allDisplays`). Gallery apply of a single tile still uses `allDisplays` except `color:random`.

## Binaries

| Path | Role |
| --- | --- |
| `Wallpaper.appex` | Settings pane |
| `Wallpaper.framework` (DSC) | Client + XPC types |
| `WallpaperTypes.framework` | `WallpaperChoiceRequest.image(URL)` |
| `WallpaperAgent.app` | `com.apple.wallpaper.agent` |

## Public token validation (2026-12-28)

Source baseline: `fac3938` (`fix(wallpaper): reject invalid public tokens`).
Static review found that `wallpaper::apply_field` treated every `all-spaces`
value other than `on` as `off`, and sent unrecognized placement values through
the fallback parser as Fill Screen. The crate now accepts `on` / `off` for
Show on all Spaces and the documented `fill` / `crop` / `fit` / `stretch` /
`center` placement tokens; an unknown token returns `Unsupported` before a
store setter runs. The `fill` and `crop` aliases both map to Settings' `Crop`
identifier (Fill Screen), as documented above. The `ss2` and Slint token
surfaces did not change. This source-only correction adds no live acceptance
credit; no build, tests, or host settings were changed.

The same review found that `saver-mode` and `clock-large` also defaulted on
unknown values. They now accept only the tokens their getters publish:
`automatic` / `custom` and `on-saver-and-lock` / `on-lock-screen` / `never`.
The public `set_large_clock` entry point enforces the same clock tokens, so a
direct crate call cannot silently choose `on-lock-screen` either. Choosing
`never` still uses the existing administrator-required write path for
`ShowsBigClock=false`; this pass did not run that path.

Gallery source baseline: `22b3ce6` (`fix(wallpaper): validate clock weight bounds`).
Gallery setters also had looser parsing than their public surfaces: Randomly
and Gradient accepted `true` / `false`, `yes` / `no`, and `1` / `0`, while
dynamic style silently mapped unknown values to `automatic`. The public setters
now accept only `on` / `off` and `automatic` / `light` / `dark`, respectively.
Internal cache readers retain their existing fallback defaults. No wallpaper
store was written during this source review.

Follow-up source baseline: `c8e246f` (`fix(wallpaper): validate gallery option tokens`).
`set_shuffle_interval` previously used its tolerant read-side parser for
public writes, accepting store IDs and shorthand aliases not exposed by
`SHUFFLE_INTERVAL_TOKENS`. It now accepts only the tokens in that public list;
store IDs and legacy forms remain available for decoding the persisted
WallpaperAgent values.

The same source pass traced the `saver-delay` token cycle. `ss2` formats a
delay that is not divisible by a minute as `<seconds>s`, but the apply parser
previously accepted only bare numeric seconds and defaulted an unrecognized
token to 20 minutes. `apply_field` now accepts the getter's `s` form as well
as numeric seconds and the existing minute/hour forms, and rejects malformed,
negative, or overflowing values before the store setter. The legacy
`parse_idle_seconds` helper keeps its `i32` signature for existing callers.
This source-only check did not build or probe the live Settings pane.

## Clock weight token validation (2026-12-29)

Source baseline: `5f22876` (`fix(wallpaper): round-trip screen saver delay tokens`).
The public clock-weight contract in the crate is an integer from 0 through
1000. `apply_field` previously converted malformed input to the home value
361 and clamped out-of-range integers before entering the administrator write
path. It now returns an error for nonnumeric or out-of-range values and only
calls the setter for 0…1000. The existing six Slint cycle options, CLI get
value, and accepted numeric range are unchanged. No build, tests, or live
clock settings were changed.
