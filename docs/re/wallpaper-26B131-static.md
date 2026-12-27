# Wallpaper static recheck on 26B131

Source: macOS 27.2.1 (26B131),
`/System/Library/ExtensionKit/Extensions/Wallpaper.appex/Contents/MacOS/Wallpaper`.
The universal Mach-O SHA-256 is
`c34c0a557dbdbabed2af6e85c60ae4926ea6b21381489a3ab9a1ad56f5ace44a`.
The `lipo -thin arm64e` slice SHA-256 is
`44999d54a7313afbe493febde1ed16c5df0c35e53dfcc71aa8fddb774bcc8ed0`.

Headless GhidraVibe 5.14.2 loaded the slice. `strings` found the type name
`ScreenSaverWarningView`; `scripts/macho_xref.py` found no direct ADRP/ADD
reference to that string. No plain string matched the Lock Screen Settings
URL. Creating a function at `0x10004b45c`, the previously identified sheet
candidate, allowed decompilation of its construction code. It did not establish
the inline link's action. The analysis save failed with “Location does not
exist for a save operation”; the source and address above allow a repeat.

The link hit test remains open. See [Wallpaper evidence](wallpaper.md) for the
separately verified destination URL and timing warning behavior.

## Artifact provenance and localization recheck (2026-12-19)

Host `sw_vers`: macOS 27.2.1 (26B131). The current
`/System/Library/ExtensionKit/Extensions/Wallpaper.appex/Contents/MacOS/Wallpaper`
has the same universal SHA-256 recorded above:
`c34c0a557dbdbabed2af6e85c60ae4926ea6b21381489a3ab9a1ad56f5ace44a`.
Current `Info.plist` reports `CFBundleVersion=313.1.14.401`,
`DTPlatformVersion=27.2`, and `DTPlatformBuild=26B112`. Read-only parsing of
`Resources/Localizable.loctable` confirms English
`LOCK_SCREEN_SETTINGS = “Lock Screen Settings…”` and
`%@_DISPLAY_SLEEP_TIMING = “%@ Display will sleep before screen saver starts.
You can manage the timing in Lock Screen Settings.”`

These observations confirm the shipped artifact and text only; they do not
prove that the attributed link is actionable. The headless Ghidra health check
could not connect (`127.0.0.1:8089` refused), so this recheck used only
`sw_vers`, `shasum`, `plutil`, `strings`, and `plistlib`; no decompilation or UI
interaction occurred. Keep `lock-screen-settings-link` partial until its live
hit test is established.

## Headless call-path follow-up (2026-12-21)

GhidraVibe health recovered (`5.14.2-headless`). The Wallpaper appex arm64e
slice loaded into the service, and the existing candidate at `0x10004b45c`
decompiled to generic Screen Saver settings view construction; it did not name
the attributed link action. `otool -L` shows the view dependency is
`/System/Library/PrivateFrameworks/WallpaperSettingsUI.framework/Versions/A/WallpaperSettingsUI`,
but that framework Mach-O is DSC-resident and absent from the on-disk framework
path. `ghidra-vibe-dyld import --image WallpaperSettingsUI ... --no-analyze`
resolved the cache image but stopped with `Cannot locate Ghidra support/ (set
GHIDRA_INSTALL_DIR)`. The failed import gives no decompile evidence. The inline
link remains partial pending a supported DSC import or live hit test.

## Supported DSC import follow-up (2026-12-27)

The existing Ghidra 12.1.2 package was present in the local Nix store at
`/nix/store/b83amxwi7m0j2mnx5h4rjhfgz1yfjx5s-ghidra-12.1.2`. Its support tree is
under `lib/ghidra`, so setting `GHIDRA_INSTALL_DIR` to that directory let
`ghidra-vibe-dyld import --image WallpaperSettingsUI --project
/tmp/ss2-wallpaper-project --project-name SS2Wallpaper --program
WallpaperSettingsUI --no-analyze` import the cache image successfully. Opening
`/tmp/ss2-wallpaper-project/SS2Wallpaper.gpr` in the running headless engine and
running analysis completed in about 108 seconds with 934 functions.

Function searches for `ScreenSaver`, `Warning`, and `URL` found no named
handler. The exact `LOCK_SCREEN_SETTINGS` string search returned no matches.
Broader `openURL` and `NSWorkspace` string searches timed out after 20 seconds
while the service health endpoint remained responsive. The appex candidate at
`0x10004b45c` still only shows view construction. These results leave the
attributed link's action unresolved. Keep the feature partial pending a
successful link call path or live hit test.
