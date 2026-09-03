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

XPC (Settings, not our product path):

```
WallpaperSettingsManager.updateDesktopWallpaperUserSettings(_:)
  → AgentXPCMessage.updateDesktopWallpaperUserSettings(WallpaperUserSettings)
  → mach service com.apple.wallpaper.agent
```

Rust should write the **persistence half** (Index.plist shape) + `CFNotification` `com.apple.wallpaper` + `launchctl kickstart gui/$UID/com.apple.wallpaper.agent`.

Turning the toggle **off** needs `snapshotAllSpaces` (rebuild ~90 space UUIDs). Not required for wave-1 apply.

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

### Clock Appearance (catalog + read)

Popover `ClockAppearanceView` / `SHOW_LARGE_CLOCK`. AX 2026-09-02:

| UI | Notes |
| --- | --- |
| Show large clock | Popup. Current **On Lock Screen**. Menu: On Screen Saver and Lock Screen / **On Lock Screen** / Never. `_showLargeClock` not in user defaults. Crate write `Unsupported`. |
| Six `12` font tiles | `ClockFont` / `ClockFontIdentifier`. System `/Library/Preferences/com.apple.loginwindow` **`ClockFontIdentifier=soft`** |
| Weight slider | `ClockFontWeight=361`. Writes authenticate (`Failed to authenticate while changing clock font`). Crate read-only. |

Full Lock Screen pane is wave 5 (`com.apple.Lock-Screen-Settings.extension`). Do not write loginwindow from the crate until that wave traps `_showLargeClock`.

## C ABI to preserve

```c
int wallpaperkit_apply_all_spaces(const char *path, const char *scale, int also_idle);
const char *wallpaperkit_last_error(void);
```

`also_idle` copies the same image into Idle (lock). Export the same symbols from `system-settings-core` (or a thin alias) so dendritic can `dlopen` this crate instead of `libWallpaperKit.dylib`.

## Binaries

| Path | Role |
| --- | --- |
| `Wallpaper.appex` | Settings pane |
| `Wallpaper.framework` (DSC) | Client + XPC types |
| `WallpaperTypes.framework` | `WallpaperChoiceRequest.image(URL)` |
| `WallpaperAgent.app` | `com.apple.wallpaper.agent` |
