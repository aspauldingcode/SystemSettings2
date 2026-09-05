# Trackpad — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/TrackpadExtension.appex`  
(`com.apple.Trackpad-Settings.extension`). Legacy `Trackpad.prefPane` is gone.

Sources: `TrackpadPointClick.swift`, `TrackpadMoreGestures.swift`,
`GesturesVideo.swift` / `VideoConfig.swift`, loctable, live plist + HID,
inject AX dumps (`artifacts/view-dumps/trackpad-1788553511-swiftui.txt`,
`activate-Scroll___Zoom-1788553978-swiftui.txt`, Quiet Click trap).

## Live home pane (this MacBook Air)

Three tabs. Quiet Click is live on this MBA (`SilentClickToggle`).
Three finger drag is in the loctable / `TrackpadThreeFingerDrag` but **not**
on the Trackpad pane here (Accessibility). No Bluetooth battery row.

### Point & Click

| Settings English | Public key | Tokens | Store |
| --- | --- | --- | --- |
| Tracking speed | `tracking-speed` | `slowest` … `fastest` | NSGlobalDomain `com.apple.trackpad.scaling` (float). Unset → `medium` (HID `HIDTrackpadAcceleration` 45056 on this host) |
| Click | `click` | `light` / `medium` / `firm` | `FirstClickThreshold` + `SecondClickThreshold` 0/1/2. Live: **medium** |
| Quiet Click | `quiet-click` | `on` / `off` | `ActuationStrength` 0 = on (trapped: unset → on write 0). Live: **off** |
| Force Click and haptic feedback | `force-click` | `on` / `off` | `ForceSuppressed` inverted + `ActuateDetents` + NSGlobal `com.apple.trackpad.forceClick`. Live: **on** |
| Look up & data detectors | `look-up` | `off`, `force-click-with-one-finger`, `tap-with-three-fingers` | `TrackpadThreeFingerTapGesture` 0 vs 2. When 0 and Force Click is on → force-click. Live: **Force Click with One Finger** |
| Secondary click | `secondary-click` | `click-with-two-fingers`, `click-in-bottom-left-corner`, `click-in-bottom-right-corner` | `TrackpadRightClick` + `TrackpadCornerSecondaryClick` (0/1/2). Live: **Click with Two Fingers** |
| Tap to click | `tap-to-click` | `on` / `off` | `Clicking` + NSGlobal `com.apple.mouse.tapBehavior`. Live: **off** |

### Scroll & Zoom

| Settings English | Public key | Tokens | Store |
| --- | --- | --- | --- |
| Natural scrolling | `natural-scrolling` | `on` / `off` | NSGlobal `com.apple.swipescrolldirection`. Unset → **on** |
| Zoom in or out | `zoom-in-or-out` | `on` / `off` | `TrackpadPinch`. Live: **on** |
| Smart zoom | `smart-zoom` | `on` / `off` | `TrackpadTwoFingerDoubleTapGesture`. Live: **on** |
| Rotate | `rotate` | `on` / `off` | `TrackpadRotate`. Live: **on** |

`TrackpadMomentumScroll` is a HID flag (this host 1) and is **not** a Settings row.

### More Gestures

| Settings English | Public key | Tokens | Store |
| --- | --- | --- | --- |
| Swipe between pages | `swipe-between-pages` | `off`, `scroll-left-or-right-with-two-fingers`, `swipe-with-three-fingers`, `swipe-with-two-or-three-fingers` | `AppleEnableSwipeNavigateWithScrolls` + `TrackpadThreeFingerHorizSwipeGesture` (`1` = pages). Live: **Scroll Left or Right with Two Fingers** |
| Swipe between full-screen applications | `swipe-between-full-screen-applications` | `off`, `swipe-left-or-right-with-three-fingers`, `swipe-left-or-right-with-four-fingers` | 3F/4F horiz (`2` = on). 4F wins when both are 2. Live: **four fingers** |
| Notification Center | `notification-center` | `on` / `off` | `TrackpadTwoFingerFromRightEdgeSwipeGesture` 3 / 0. Live: **on** |
| Mission Control | `mission-control` | `off`, `swipe-up-with-three-fingers`, `swipe-up-with-four-fingers` | 3F/4F vert. Live: **four fingers** |
| App Exposé | `app-expose` | `off`, `swipe-down-with-three-fingers`, `swipe-down-with-four-fingers` | Same vert ints as Mission Control |
| Launchpad | `launchpad` | `on` / `off` | `TrackpadFiveFingerPinchGesture` 2 / 0. Live: **on** |
| Show Desktop | `show-desktop` | `on` / `off` | `TrackpadFourFingerPinchGesture` 2 / 0. Live: **on** |

Writes go to both `com.apple.AppleMultitouchTrackpad` and
`com.apple.driver.AppleBluetoothMultitouch.trackpad`, then the Trackpad
extension’s Darwin / distributed notifications (`*DidChangeNotification`,
`com.apple.AppleMultitouchTrackpadDomainDidChangeNotification`,
`com.apple.IOTrackpadPropertyDidChangeNotification`).

## Gesture demo movie

Settings does **not** ship one GIF per row. `GesturesVideoView` plays
**chapters of one movie**:

| File | Role |
| --- | --- |
| `…/Resources/Trackpad.mov` | Light LTR (160.4s, 25 chapters) |
| `Trackpad-dark.mov` | Dark |
| `Trackpad-rtl.mov` / `Trackpad-rtl-dark.mov` | RTL |

Chapter titles (AVFoundation, locale `en`):

| t (s) | Chapter |
| --- | --- |
| 0.000 | `Exposé-3F` |
| 7.017 | `Exposé-4F` |
| 14.033 | `Launchpad` |
| 21.050 | `LookUp_DataDetector-1F` |
| 25.067 | `LookUp_DataDetector-3F` |
| 29.083 | `MissionControl-3F` |
| 36.100 | `MissionControl-4F` |
| 43.117 | `NotificationCenter` |
| 50.133 | `Rotate` |
| 57.150 | `Scroll` |
| 62.667 | `Scroll-Natural` |
| 68.183 | `SecondaryClick-1F-L` |
| 72.200 | `SecondaryClick-1F-R` |
| 76.217 | `SecondaryClick-2F` |
| 80.233 | `ShowDesktop` |
| 87.250 | `SmartZoom` |
| 93.250 | `SwipeBetweenFullScreen-3F` |
| 100.267 | `SwipeBetweenFullScreen-3F-Natural` |
| 107.283 | `SwipeBetweenFullScreen-4F` |
| 114.300 | `SwipeBetweenFullScreen-4F-Natural` |
| 121.317 | `SwipeBetweenPages-2F` |
| 128.333 | `SwipeBetweenPages-2F-Natural` |
| 135.350 | `SwipeBetweenPages-3F` |
| 142.367 | `TapToClick` |
| 146.383 | `ZoomIn_Out` |

Crate API: `trackpad::demo_for(key, value)` → chapter + JPEG frames under
`~/Library/Caches/ss2-trackpad/<chapter>/`. Extractor:
`crates/system-settings-core/native/trackpad-demo.rs`
(`target/debug/ss2-trackpad-demo`). Slint proto cycles those frames when
the selected row/option changes. Natural-scroll chapters swap in when
`com.apple.swipescrolldirection` is on. Tracking speed / Click / Three
finger drag have no chapter — proto shows `TapToClick`.

## Not on this host’s Trackpad pane

Three finger drag (`TrackpadThreeFingerDrag` — Accessibility), Screen Zoom
(Accessibility), Set Up Bluetooth Trackpad… (action, no store).
