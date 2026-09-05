# Menu Bar

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.ControlCenter-Settings.extension`.

## Hide menu bar

| Label | Token | Store |
| --- | --- | --- |
| Automatically hide and show the menu bar | `hide-menu-bar` `never` / `desktop-only` / `fullscreen-only` / `always` | `_HIHideMenuBar` + `AppleMenuBarVisibleInFullscreen` |

Probe: `desktop-only` then restore `never` (`_HIHideMenuBar=0`).

## Clock

`com.apple.menuextra.clock`: `ShowAMPM`, `ShowDate`, `ShowDayOfWeek` →
`clock-show-am-pm` / `clock-show-date` / `clock-show-day` `on`/`off`.

Host restore: AM/PM **on**, date **off**, day **on**.

## Control Center module matrix

Each module writes the integer key (`always` 18 / `when-active` 8 / `never` 0)
and `NSStatusItem VisibleCC *`.

Keys: `wifi-visible`, `bluetooth-visible`, `airdrop-visible`, `focus-visible`,
`stage-manager-visible`, `screen-mirroring-visible`, `display-visible`,
`sound-visible`, `now-playing-visible`, `battery-visible`, `clock-visible`.

Host restore: Wi-Fi / Battery / Clock `always`.
