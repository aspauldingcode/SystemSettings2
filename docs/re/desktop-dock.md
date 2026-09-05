# Desktop & Dock

Status: **writable** on macOS Tahoe 26.5.1 (25F80). Crate + `ss2` + Slint
share the same tokens. Dock tile/orientation prove: `scripts/prove-desktop-dock.sh`.

appex: `/System/Library/ExtensionKit/Extensions/DesktopSettings.appex`  
bundle: `com.apple.Desktop-Settings.extension`

Host restore: tilesize **40**, orientation **bottom**, autohide **off**, Stage
Manager **off**, hot corners **off**, default browser **safari**.

## Stage Manager enable (2026-09-04)

| Label | Public token | Store |
| --- | --- | --- |
| Stage Manager | `stage-manager` `on`/`off` | `com.apple.WindowManager` `GloballyEnabled` int 0/1 + `PreferenceUpdate`. Enable also forces `com.apple.spaces` `spans-displays` false. |

Probe: `ss2 set desktop-dock stage-manager on` → store `1` → get `on`. Restore
`off` → store `0`. Do **not** leave Stage Manager on.

GET honesty: `ss2 get desktop-dock stage-manager` is `off` and
`GloballyEnabled` is `0`. The Settings AX switch can lag until the pane
is reopened (same class as Date & Time 24-hour).

## Default web browser

| Label | Public token | Store |
| --- | --- | --- |
| Default web browser | `default-browser` `safari`/`chrome`/`firefox`/`edge`/`brave`/`opera` | Launch Services `LSSetDefaultHandlerForURLScheme` for `http`/`https` plus `com.apple.launchservices.secure.plist` `LSHandlers` `LSHandlerRoleAll` |

Host handler is `com.apple.Safari` → public `safari`.

## Shortcuts…

| Label | Token | Store |
| --- | --- | --- |
| Shortcuts… | `shortcuts` `run` | Opens Keyboard Settings (`x-apple.systempreferences:com.apple.Keyboard-Settings.extension`). Hot corners on this pane are the `hot-corner-*` keys. |

## Dock / Windows / Mission Control / Widgets

Unchanged from the earlier prove (tilesize, magnification, orientation,
minimize, autohide, tiling, Spaces, hot corners). See tables below in the
previous revision; tokens are still kebab + `on`/`off`.
