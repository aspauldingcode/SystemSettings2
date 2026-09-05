# Apple Intelligence & Siri — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/SiriPreferenceExtension.appex`  
(`com.apple.Siri-Settings.extension`, sidebar `siri-sae` when SAE is present).

Sidebar inventory is **done**. Shortcut write and delete-history stay GET.
Live pane has a full control tree; crate owns the writable stores.
Verified 2026-09-04: inject + host AX (`artifacts/view-dumps/siri-host-ax.txt`)
+ screenshot (`artifacts/proof/siri-pane-now.png`) + crate write probe.

Ghidra analysis HTTP was down; strings / AX / prefs traps used.

## Live home pane

Siri is **off** on this host (`Assistant Enabled=0`). Language / Voice /
History / Responses stay disabled in that state.

| Settings English | Public key | Tokens / kind | Store | State |
| --- | --- | --- | --- | --- |
| Turn on Apple Intelligence | — | action (`gm_turn_on_button`) | `com.apple.Siri` `GMSignedUp`; `CloudSubscriptionFeatures.optIn` (`opted_out_buddy=1` here). ChatGPT UI gated (`generativepartnerservicesettings` `unavailable=1`) | identified |
| Siri | `assistant-enabled` | `on` / `off` | `com.apple.assistant.support` `Assistant Enabled` | **verified write** |
| Listen for | `listen-for` | `off`, `hey-siri`, `siri` (binary: `VOICE_ACTIVATION_PHRASE_*`) | `com.apple.voicetrigger` `UserPreferredVoiceTriggerPhraseType` 0/1/2 | crate |
| Keyboard shortcut | `keyboard-shortcut` | `hold-microphone`, `hold-command-space`, `hold-option-space`, `globe-space`, `globe-s` | SiriUIHotKeyUtilities (`HOLD_MICROPHONE_SYMBOL` default). Write needs `setKeyboardShortcutDictionary:saeEnabled:` | GET |
| Language | `language` | locale menu | `com.apple.assistant.backedup` `Session Language` (`en-US`) | crate |
| Voice / Select… | `voice` | voice sheet | `com.apple.assistant.backedup` `Output Voice` (`Name=aaron`, `Language=en-US`) — AX **American (Voice 1)** | crate |
| Delete Siri & Dictation History… | `delete-history` | action | network / assistant history delete (`DELETE_HISTORY_*`) | GET |
| Siri responses | `siri-responses` | `automatic`, `prefer-silent-responses`, `prefer-spoken-responses` (`VOICE_FEEDBACK_*`) | `com.apple.assistant.support` `Voice Feedback` 0/1/2 | crate |
| Siri Suggestions & Privacy… | `learn-from:<bundle>` / `show-suggestions:<bundle>` | `on` / `off` | `com.apple.suggestions` `SiriCanLearnFromAppBlacklist` / `AppCanShowSiriSuggestionsBlacklist` (absent = allowed) | verified write |

Dictation is **Keyboard**, not this pane (`docs/re/keyboard.md`).
`Allow Explicit Content` exists on `assistant.support` but is not a home-pane
row here.

## Crate / clients (2026-09-04)

| Surface | What it exposes |
| --- | --- |
| Crate `siri::get` / `apply_field` | `assistant-enabled`, `dictation-enabled`, `allow-explicit-content`, `apple-intelligence` (`GMSignedUp`), `listen-for` (`UserPreferredVoiceTriggerPhraseType` 0/1/2), `language` (`Session Language`), `voice` (`Output Voice.Name`), `siri-responses` (`Voice Feedback` 0/1/2), `keyboard-shortcut` GET (`hold-microphone`), `learn-from:` / `show-suggestions:` blacklists |
| Catalog / `ss2` / Slint | Same kebab keys. Keyboard shortcut + delete-history are GET. Dictation is Keyboard. |

## 1:1 probe (restore off)

`ss2 set siri assistant-enabled` stays **off** on this host.
`listen-for` off → `hey-siri` restored. Do not leave Siri on.

Stay GET: Keyboard shortcut **write** (SiriUIHotKeyUtilities / appex
dictionary), Delete history (network). Same class as other gated panes.

## Nested (dump)

`press:Siri Suggestions & Privacy…` → sheet with an app outline and
**Learn from this application** switch + **About Siri, Dictation & Privacy…**
(`artifacts/view-dumps/press-Siri_Suggestions___Privacy_-1788570428-swiftui.txt`).
Per-app matrix: `learn-from:<bundle>` / `show-suggestions:<bundle>` write
the two `com.apple.suggestions` blacklists. Empty list = all on.
