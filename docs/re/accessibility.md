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
