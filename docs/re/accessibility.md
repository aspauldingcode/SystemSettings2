# Accessibility

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.Accessibility-Settings.extension`.

Writes go to `com.apple.universalaccess` and `com.apple.Accessibility`,
then UA / Accessibility notifications.

| Label | Token | Store |
| --- | --- | --- |
| VoiceOver | `voiceover` | `voiceOverOnOffKey` + VoiceOver.app |
| Invert colors | `invert-colors` | `whiteOnBlack` / `InvertColorsEnabled` |
| Grayscale | `grayscale` | `grayscale` / `GrayscaleDisplay` |
| Differentiate without color | `differentiate-without-color` | `DifferentiateWithoutColor` |
| Reduce transparency / motion / contrast | existing keys | UA + Accessibility |
| Button shapes | `button-shapes` | `ButtonShapesEnabled` |
| Darken colors | `darken-colors` | `DarkenSystemColors` |
| Zoom | `zoom` `off`/`small`/`medium`/`large` | `closeViewZoomFactor` 1/2/5/10 |
| Use keyboard shortcuts to zoom | `zoom-hotkeys` | `closeViewHotkeysEnabled` |
| Hover Text | `hover-text` | `hoverTextEnabled` |
| Pointer size | `cursor-size` `normal`/`medium`/`large` | `mouseDriverCursorSize` |
| Flash the screen | `flash-screen` | `flashScreen` |

Probe: invert-colors on → off. Do not leave VoiceOver on.

## VoiceOver activation path source audit (2026-12-30)

Source inspection only; no Accessibility API or host setting was invoked. In
`crates/system-settings-core/src/accessibility.rs`, `set_voiceover(true)` writes
`voiceOverOnOffKey` and runs `open -a VoiceOver`; `set_voiceover(false)` writes
the flag and asks `killall VoiceOver` to stop it. The call is reached through
`accessibility::apply_field("voiceover", value)`. `apply_field` now accepts
only the public `on` and `off` values for boolean controls; malformed values
return before the write or app launch. This establishes the repo-side trigger
path, but does not identify which external caller (if any) sent an `on` value.
A repository-wide literal search found no script or CLI command that invokes
`ss2 set accessibility voiceover on`; the search cannot rule out runtime UI
events or a system keyboard shortcut, and does not establish that CLion sent
the request.
