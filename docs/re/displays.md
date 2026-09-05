# Displays

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.Displays-Settings.extension`.

| Label | Token | Store |
| --- | --- | --- |
| Display / Resolution | `name` / `resolution` `1680x1050` | `CGDisplayCopyDisplayMode` GET; `CGDisplaySetDisplayMode` write (HiDPI preferred) |
| Automatically adjust brightness | `auto-brightness` `on`/`off` | ByHost `com.apple.BezelServices` `dAuto` |
| Brightness | `brightness` `dim`/`medium`/`bright` | DisplayServicesGet/SetBrightness (0.25 / 0.55 / 0.85) |
| Night Shift | `night-shift` `off` / `sunset-to-sunrise` | CoreBrightness `CBBlueLightClient` |
| True Tone | `true-tone` `on`/`off` | CoreBrightness `CBTrueToneClient` |

Resolution write uses `CGBeginDisplayConfiguration` +
`CGConfigureDisplayWithDisplayMode` + `CGCompleteDisplayConfiguration`
(`kCGConfigurePermanently`). `CGDisplaySetDisplayMode` is process-local
and reverts when `ss2` exits. HiDPI modes need
`kCGDisplayShowDuplicateLowResolutionModes`. Probe 1680×1050 ↔ 1440×900
stuck both ways; restored 1680×1050.

## GET honesty (2026-09-04)

`ss2 get displays` on this host: `name=Color LCD`, `resolution=1680x1050`
(same kebab token the pane apply accepts), `auto-brightness=on`, live
brightness token (`dim`/`medium`/`bright` from DisplayServices),
`night-shift=off`, `true-tone=on`. Resolution GET uses the configured
mode, not the process-local `CGDisplaySetDisplayMode` path.
