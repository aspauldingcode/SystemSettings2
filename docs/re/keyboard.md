# Keyboard — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/KeyboardSettings.appex`  
(`com.apple.Keyboard-Settings.extension`).

## Live home pane (inject + AX)

Observed on this MacBook Air (no Touch Bar / Mouse row):

| Settings English | Public key | Tokens / kind | Store |
| --- | --- | --- | --- |
| Key repeat rate | `key-repeat-rate` | `off` … `fastest` | NSGlobalDomain `KeyRepeat` |
| Delay until repeat | `delay-until-repeat` | `longest` … `shortest` | NSGlobalDomain `InitialKeyRepeat` |
| Adjust keyboard brightness in low light | `adjust-keyboard-brightness-in-low-light` | `on` / `off` | CoreBrightness `CBALCSetKeyboardAutoBrightnessEnabled` |
| Keyboard brightness | `keyboard-brightness` | `dim` / `low` / `medium` / `high` / `bright` | `KeyboardBrightnessClient` `brightnessForKeyboard:` / `setBrightness:forKeyboard:` (keyboard id 1). Live AX **0.315** → `low` (0.32) |
| Turn keyboard backlight off after inactivity | `backlight-off-after-inactivity` | `never`, `after-5-seconds` … | CoreBrightness `CBALCSetKeyboardDimTime` (seconds; 0 = Never) |
| Press 🌐︎ key to | `press-globe-key-to` | `change-input-source`, `show-emoji-and-symbols`, `start-dictation`, `do-nothing` | `DFRPresentationModeGet/SetFNBehavior` + `AppleFnUsageType`. Live this host: **Show Emoji & Symbols** (`1`) |
| Keyboard navigation | `keyboard-navigation` | `on` / `off` | `AppleKeyboardUIMode` bit 2. Notify `com.apple.KeyboardUIModeDidChange` |
| Use F1, F2, etc. keys as standard function keys | `fn-state` | `on` / `off` | `com.apple.keyboard.fnState`. Notify `com.apple.keyboard.fnstatedidchange` |
| Input Sources | nested | U.S. on this host | `com.apple.HIToolbox` `AppleEnabledInputSources` |
| Dictation | `dictation` | `on` / `off` | `com.apple.assistant.support` `Dictation Enabled` |
| Languages | `dictation-languages` | read | `DictationIMPreferredLanguageIdentifiers` |
| Microphone source | `microphone-source` | `automatic` | system default input (this host: Automatic / MacBook Air Microphone) |
| Shortcut | `dictation-shortcut` | `press-microphone` … | `DictationIMHotKeyIdentifier`. Live: **Press 🎤︎** |
| Text Input → Edit… | nested | spelling / quotes / … | `NSAutomatic*` in NSGlobalDomain |
| Keyboard Shortcuts… | nested | `shortcut:<id>` `on` / `off` | `com.apple.symbolichotkeys` `AppleSymbolicHotKeys` + `DefaultShortcutsTable.xml` |

Live slider values at first dump: Key repeat rate **6.0**, Delay until repeat **4.0**. `KeyRepeat` / `InitialKeyRepeat` were unset (system default). Unset maps to `faster` / `short`.

## Text Input sheet

| Settings English | key | store |
| --- | --- | --- |
| Correct spelling automatically | `correct-spelling-automatically` | `NSAutomaticSpellingCorrectionEnabled` + `WebAutomaticSpellingCorrectionEnabled` |
| Capitalize words automatically | `capitalize-words-automatically` | `NSAutomaticCapitalizationEnabled` |
| Add period with double-space | `add-period-with-double-space` | `NSAutomaticPeriodSubstitutionEnabled` |
| Use smart quotes and dashes | `use-smart-quotes-and-dashes` | `NSAutomaticQuoteSubstitutionEnabled` + `NSAutomaticDashSubstitutionEnabled` |
| Show inline predictive text | `show-inline-predictive-text` | `NSAutomaticInlinePredictionEnabled` |

This host: all **off**. Replacements live in `NSUserDictionaryReplacementItems` (plus KeyboardServices sqlite).

## Input Sources sheet

| Settings English | key | store |
| --- | --- | --- |
| Show Input menu in menu bar | `show-input-menu-in-menu-bar` | `com.apple.TextInputMenu` `visible` (this host: **off**) |
| Automatically switch to a document’s input source | `automatically-switch-to-documents-input-source` | `AppleGlobalTextInputProperties.TextInputGlobal_PerDocumentInputSource` |

## Symbols (KeyboardSettings + CoreBrightness + DFR)

`KeyboardSettings.KeyboardModel`: `keyRepeat`, `adjustKeyboardBacklight`, `keyboardBrightness`, `fnBehavior` (`DFRPresentationMode`), `fnKeyFunction`.

CoreBrightness: `CBALCGet/SetKeyboardAutoBrightnessEnabled`, `CBALCGet/SetKeyboardDimTime`, `KeyboardBrightnessClient`.

DFRFoundation: `DFRPresentationModeGetFNBehavior` / `SetFNBehavior`. Live get **1** = Show Emoji & Symbols.

## Keyboard Shortcuts sheet (inject 2026-09-04)

Pressed `Keyboard Shortcuts…` on the home pane. Sheet sidebar (AX `desc`):

Dock, Display, Mission Control, Window management, Keyboard, Input Sources,
Screenshots, Presenter Overlay, Services, Spotlight, Accessibility,
Application shortcuts, **Function Keys**, **Modifier Keys**.

First group (Dock) AX: checkbox **on**, “Turn Dock hiding on/off”, combo `⌥⌘D`
(`shortcut:52`). Enable writes `com.apple.symbolichotkeys`
`AppleSymbolicHotKeys.<id>.enabled`. Combo remap writes
`AppleSymbolicHotKeys.<id>.value.parameters` (`option-command-d` =
100/2/1572864). Restore Defaults removes those `value` dicts.

Modifier Keys (inject `select:Modifier Keys`): Select keyboard **Apple
Internal Keyboard / Trackpad**. Caps Lock / Control / Option / Command /
Globe popups are identity. Live IOHID `HIDKeyboardModifierMappingPairs=()`
(VendorID 1452 / ProductID 641). KeyboardSettings names
`HIDKeyboardModifierMappingSrc` / `Dst` / `Pairs`. `hidutil property --set`
does **not** persist; `--get` stays `(null)`. ByHost
`com.apple.keyboard.modifiermapping.1452-641-0` did **not** move Settings
AX. Modifier rows stay GET.

Function Keys (agent-device 2026-09-04): `fn-state` switch (this host **off**)
plus an empty list — Settings English **Add app to show function keys in Touch
Bar instead of app controls.** Add opens an Applications file picker.
`setAllowsHighFunctionKeys:` / DFR — no user mapping plist on this MBA (no
Touch Bar). App-list SET not shipped.

## Not on this host

Customize Control Strip / Function Keys app list still have no mapping plist
(`com.apple.controlstrip` is analytics-only; `PresentationModeFnModes` is
Touch Bar presentation, not a per-app list). Stay GET.
Touch Bar Settings… is an AX button on the home pane; nested body not trapped.
