//! Apple Intelligence & Siri — assistant.support plus the home-pane stores
//! trapped on Tahoe 26.5.1 (see `docs/re/siri.md`).

use std::path::PathBuf;

use crate::user_store;
use crate::{notify, prefs, Error, Result};

const SUPPORT: &str = "com.apple.assistant.support";
const BACKED_UP: &str = "com.apple.assistant.backedup";
const VOICE_TRIGGER: &str = "com.apple.voicetrigger";
const SIRI: &str = "com.apple.Siri";
const SUGGESTIONS: &str = "com.apple.suggestions";
const LEARN_BLACKLIST: &str = "SiriCanLearnFromAppBlacklist";
const SHOW_BLACKLIST: &str = "AppCanShowSiriSuggestionsBlacklist";

/// Listen for.
pub const LISTEN_FOR: &[(&str, i32)] = &[("off", 0), ("hey-siri", 1), ("siri", 2)];
/// Siri responses.
pub const SIRI_RESPONSES: &[&str] = &[
    "automatic",
    "prefer-silent-responses",
    "prefer-spoken-responses",
];
/// Keyboard shortcut tokens from SiriUIHotKeyUtilities menu entries.
/// Live host with no custom dict is Hold microphone (`HOLD_MICROPHONE_SYMBOL`).
pub const KEYBOARD_SHORTCUTS: &[&str] = &[
    "hold-microphone",
    "hold-command-space",
    "hold-option-space",
    "globe-space",
    "globe-s",
];
/// Apps named on the Suggestions & Privacy sheet (appex loctable).
pub const SUGGESTION_APPS: &[(&str, &str)] = &[
    ("com.apple.Safari", "Safari"),
    ("com.apple.mail", "Mail"),
    ("com.apple.MobileSMS", "Messages"),
    ("com.apple.FaceTime", "FaceTime"),
    ("com.apple.AddressBook", "Contacts"),
    ("com.apple.iCal", "Calendar"),
    ("com.apple.Notes", "Notes"),
    ("com.apple.Photos", "Photos"),
    ("com.apple.Maps", "Maps"),
    ("com.apple.reminders", "Reminders"),
    ("com.apple.news", "News"),
    ("com.apple.podcasts", "Podcasts"),
    ("com.apple.iBooksX", "Books"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestionApp {
    pub bundle_id: String,
    pub label: String,
    pub learn_from: bool,
    pub show_suggestions: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiriStatus {
    pub assistant_enabled: bool,
    pub dictation_enabled: bool,
    pub allow_explicit_content: bool,
    pub apple_intelligence: bool,
    pub listen_for: String,
    pub language: String,
    pub voice: String,
    pub siri_responses: String,
    pub keyboard_shortcut: String,
    pub suggestion_apps: Vec<SuggestionApp>,
}

fn listen_for_token(raw: i32) -> &'static str {
    LISTEN_FOR
        .iter()
        .find(|(_, value)| *value == raw)
        .map(|(token, _)| *token)
        .unwrap_or("off")
}

fn voice_name() -> String {
    let home = std::env::var_os("HOME");
    let Some(home) = home else {
        return "aaron".into();
    };
    let path = std::path::Path::new(&home)
        .join("Library/Preferences/com.apple.assistant.backedup.plist");
    plist::Value::from_file(path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .and_then(|dictionary| dictionary.get("Output Voice").cloned())
        .and_then(|value| value.as_dictionary().cloned())
        .and_then(|voice| {
            voice
                .get("Name")
                .and_then(plist::Value::as_string)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "aaron".into())
        .to_ascii_lowercase()
}

fn siri_responses_token() -> String {
    match prefs::get_i32_app(SUPPORT, "Voice Feedback").ok().flatten().unwrap_or(0) {
        1 => "prefer-spoken-responses".into(),
        2 => "prefer-silent-responses".into(),
        _ => "automatic".into(),
    }
}

pub fn get() -> Result<SiriStatus> {
    Ok(SiriStatus {
        assistant_enabled: prefs::get_bool_app(SUPPORT, "Assistant Enabled")?.unwrap_or(false),
        dictation_enabled: prefs::get_bool_app(SUPPORT, "Dictation Enabled")?.unwrap_or(false),
        allow_explicit_content: prefs::get_bool_app(SUPPORT, "Allow Explicit Content")?
            .unwrap_or(true),
        apple_intelligence: prefs::get_bool_app(SIRI, "GMSignedUp")?.unwrap_or(false),
        listen_for: listen_for_token(
            prefs::get_i32_app(VOICE_TRIGGER, "UserPreferredVoiceTriggerPhraseType")?
                .unwrap_or(0),
        )
        .into(),
        language: prefs::get_string_app(BACKED_UP, "Session Language")?
            .unwrap_or_else(|| "en-US".into())
            .to_ascii_lowercase(),
        voice: voice_name(),
        siri_responses: siri_responses_token(),
        keyboard_shortcut: keyboard_shortcut_token(),
        suggestion_apps: suggestion_apps(),
    })
}

fn keyboard_shortcut_token() -> String {
    // Custom dict lives in the appex (`setKeyboardShortcutDictionary:saeEnabled:`).
    // No user-defaults row on this host → Settings shows Hold microphone.
    "hold-microphone".into()
}

fn suggestions_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    Ok(PathBuf::from(home).join("Library/Preferences/com.apple.suggestions.plist"))
}

fn string_array(root: &plist::Dictionary, key: &str) -> Vec<String> {
    root.get(key)
        .and_then(plist::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_string().map(str::to_owned))
        .collect()
}

fn suggestions_root() -> plist::Dictionary {
    suggestions_path()
        .ok()
        .and_then(|path| plist::Value::from_file(path).ok())
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default()
}

fn suggestion_apps() -> Vec<SuggestionApp> {
    let root = suggestions_root();
    let learn = string_array(&root, LEARN_BLACKLIST);
    let show = string_array(&root, SHOW_BLACKLIST);
    let mut apps: Vec<SuggestionApp> = SUGGESTION_APPS
        .iter()
        .map(|(bundle, label)| SuggestionApp {
            bundle_id: (*bundle).into(),
            label: (*label).into(),
            learn_from: !learn.iter().any(|id| id == bundle),
            show_suggestions: !show.iter().any(|id| id == bundle),
        })
        .collect();
    for bundle in learn.iter().chain(show.iter()) {
        if apps.iter().any(|app| app.bundle_id == *bundle) {
            continue;
        }
        apps.push(SuggestionApp {
            bundle_id: bundle.clone(),
            label: bundle.clone(),
            learn_from: !learn.iter().any(|id| id == bundle),
            show_suggestions: !show.iter().any(|id| id == bundle),
        });
    }
    apps
}

fn set_blacklist(key: &str, bundle: &str, allowed: bool) -> Result<()> {
    let path = suggestions_path()?;
    let mut root = suggestions_root();
    let mut items = string_array(&root, key);
    let listed = items.iter().any(|id| id == bundle);
    if allowed && listed {
        items.retain(|id| id != bundle);
    } else if !allowed && !listed {
        items.push(bundle.to_string());
    }
    items.sort();
    items.dedup();
    root.insert(
        key.into(),
        plist::Value::Array(items.into_iter().map(plist::Value::String).collect()),
    );
    plist::Value::Dictionary(root)
        .to_file_xml(&path)
        .map_err(|error| Error::Plist(error.to_string()))?;
    user_store::invalidate_home_plist(SUGGESTIONS);
    let _ = notify::post("com.apple.suggestions.settingsChanged");
    Ok(())
}

fn parse_on_off(raw: &str) -> Result<bool> {
    match raw.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_voice(name: &str) -> Result<()> {
    let home = std::env::var_os("HOME").ok_or(Error::Prefs("HOME unavailable"))?;
    let path = std::path::Path::new(&home)
        .join("Library/Preferences/com.apple.assistant.backedup.plist");
    let mut root = plist::Value::from_file(&path)
        .ok()
        .and_then(plist::Value::into_dictionary)
        .unwrap_or_default();
    let mut voice = root
        .get("Output Voice")
        .and_then(plist::Value::as_dictionary)
        .cloned()
        .unwrap_or_default();
    voice.insert("Name".into(), plist::Value::String(name.to_string()));
    voice.insert("Custom".into(), plist::Value::Boolean(true));
    root.insert("Output Voice".into(), plist::Value::Dictionary(voice));
    plist::Value::Dictionary(root)
        .to_file_xml(&path)
        .map_err(|error| Error::Plist(error.to_string()))?;
    user_store::invalidate_home_plist(BACKED_UP);
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "assistant-enabled" => {
            prefs::set_bool_app(SUPPORT, "Assistant Enabled", parse_on_off(next)?)?;
            user_store::invalidate_home_plist(SUPPORT);
            Ok(())
        }
        "dictation-enabled" => {
            prefs::set_bool_app(SUPPORT, "Dictation Enabled", parse_on_off(next)?)?;
            user_store::invalidate_home_plist(SUPPORT);
            Ok(())
        }
        "allow-explicit-content" => {
            prefs::set_bool_app(SUPPORT, "Allow Explicit Content", parse_on_off(next)?)?;
            user_store::invalidate_home_plist(SUPPORT);
            Ok(())
        }
        "apple-intelligence" => {
            prefs::set_bool_app(SIRI, "GMSignedUp", parse_on_off(next)?)?;
            user_store::invalidate_home_plist(SIRI);
            Ok(())
        }
        "listen-for" => {
            let value = LISTEN_FOR
                .iter()
                .find(|(token, _)| *token == next)
                .map(|(_, value)| *value)
                .ok_or(Error::Unsupported("listen-for token"))?;
            prefs::set_i32_app(VOICE_TRIGGER, "UserPreferredVoiceTriggerPhraseType", value)?;
            user_store::invalidate_home_plist(VOICE_TRIGGER);
            Ok(())
        }
        "language" => {
            prefs::set_string_app(BACKED_UP, "Session Language", next)?;
            user_store::invalidate_home_plist(BACKED_UP);
            Ok(())
        }
        "voice" => set_voice(next),
        "siri-responses" => {
            let value = match next {
                "automatic" => 0,
                "prefer-spoken-responses" => 1,
                "prefer-silent-responses" => 2,
                _ => return Err(Error::Unsupported("siri-responses token")),
            };
            prefs::set_i32_app(SUPPORT, "Voice Feedback", value)?;
            user_store::invalidate_home_plist(SUPPORT);
            Ok(())
        }
        "delete-history" => Err(Error::Unsupported(
            "delete-history is a network assistant action (not a local store)",
        )),
        "keyboard-shortcut" => {
            if KEYBOARD_SHORTCUTS.contains(&next) && next == "hold-microphone" {
                // Default / no custom dict. Other tokens need SiriUIHotKeyUtilities write.
                Ok(())
            } else {
                Err(Error::Unsupported(
                    "Siri keyboard shortcut write needs SiriUIHotKeyUtilities (not a defaults key)",
                ))
            }
        }
        key if let Some(bundle) = key.strip_prefix("learn-from:") => {
            set_blacklist(LEARN_BLACKLIST, bundle, parse_on_off(next)?)
        }
        key if let Some(bundle) = key.strip_prefix("show-suggestions:") => {
            set_blacklist(SHOW_BLACKLIST, bundle, parse_on_off(next)?)
        }
        _ => Err(Error::Unsupported("siri field")),
    }
}
