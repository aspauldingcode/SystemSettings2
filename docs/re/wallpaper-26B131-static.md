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
