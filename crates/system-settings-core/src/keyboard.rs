//! Keyboard — Tahoe 26.5 KeyboardSettings.appex stores.
//!
//! Live pane (this host, inject + AX): Key repeat rate, Delay until repeat,
//! Adjust keyboard brightness in low light, Turn keyboard backlight off after
//! inactivity, Press 🌐︎ key to, Keyboard navigation, Input Sources, Dictation,
//! Text Input / Keyboard Shortcuts nested sheets. See `docs/re/keyboard.md`.

use std::os::raw::c_void;
use std::path::PathBuf;
use std::sync::OnceLock;

use plist::Value;

use crate::{notify, prefs, Error, Result};

const HITOLBOX: &str = "com.apple.HIToolbox";
const SYMBOLIC: &str = "com.apple.symbolichotkeys";
const ASSISTANT: &str = "com.apple.assistant.support";
const SPEECH: &str = "com.apple.speech.recognition.AppleSpeechRecognition.prefs";
const TEXT_INPUT_MENU: &str = "com.apple.TextInputMenu";
const CORE_BRIGHTNESS: &std::ffi::CStr =
    c"/System/Library/PrivateFrameworks/CoreBrightness.framework/CoreBrightness";
const DFR: &std::ffi::CStr =
    c"/System/Library/PrivateFrameworks/DFRFoundation.framework/DFRFoundation";

const KEY_REPEAT: &str = "KeyRepeat";
const INITIAL_KEY_REPEAT: &str = "InitialKeyRepeat";
const FN_STATE: &str = "com.apple.keyboard.fnState";
const KEYBOARD_UI_MODE: &str = "AppleKeyboardUIMode";
const SPELLING: &str = "NSAutomaticSpellingCorrectionEnabled";
const CAPITALIZE: &str = "NSAutomaticCapitalizationEnabled";
const PERIOD: &str = "NSAutomaticPeriodSubstitutionEnabled";
const QUOTES: &str = "NSAutomaticQuoteSubstitutionEnabled";
const DASHES: &str = "NSAutomaticDashSubstitutionEnabled";
const INLINE: &str = "NSAutomaticInlinePredictionEnabled";
const WEB_SPELLING: &str = "WebAutomaticSpellingCorrectionEnabled";

/// Settings English “Key repeat rate” (Slow → Fast, plus Off).
pub const KEY_REPEAT_RATES: &[&str] = &[
    "off",
    "slowest",
    "slower",
    "slow",
    "medium",
    "fast",
    "faster",
    "fastest",
];
const KEY_REPEAT_STORE: &[(&str, i32)] = &[
    ("off", 300000),
    ("slowest", 120),
    ("slower", 90),
    ("slow", 60),
    ("medium", 30),
    ("fast", 12),
    ("faster", 6),
    ("fastest", 2),
];

/// Settings English “Delay until repeat” (Long → Short).
pub const DELAY_UNTIL_REPEAT: &[&str] = &[
    "longest",
    "longer",
    "long",
    "medium",
    "short",
    "shortest",
];
const DELAY_STORE: &[(&str, i32)] = &[
    ("longest", 120),
    ("longer", 94),
    ("long", 68),
    ("medium", 35),
    ("short", 25),
    ("shortest", 15),
];

/// Settings English “Press 🌐︎ key to”. Live FN behavior 1 = Show Emoji & Symbols.
pub const GLOBE_ACTIONS: &[&str] = &[
    "change-input-source",
    "show-emoji-and-symbols",
    "start-dictation",
    "do-nothing",
];
const GLOBE_STORE: &[(&str, i32)] = &[
    ("change-input-source", 0),
    ("show-emoji-and-symbols", 1),
    ("start-dictation", 2),
    ("do-nothing", 3),
];

/// Settings English “Turn keyboard backlight off after inactivity”.
pub const BACKLIGHT_IDLE: &[&str] = &[
    "never",
    "after-5-seconds",
    "after-10-seconds",
    "after-30-seconds",
    "after-1-minute",
    "after-5-minutes",
];
const BACKLIGHT_IDLE_STORE: &[(&str, i32)] = &[
    ("never", 0),
    ("after-5-seconds", 5),
    ("after-10-seconds", 10),
    ("after-30-seconds", 30),
    ("after-1-minute", 60),
    ("after-5-minutes", 300),
];

/// Settings English “Keyboard brightness” slider (0…1).
/// Live this host at first dump: AX **0.315** → `low`.
pub const KEYBOARD_BRIGHTNESS: &[(&str, f32)] = &[
    ("dim", 0.15),
    ("low", 0.32),
    ("medium", 0.55),
    ("high", 0.80),
    ("bright", 1.0),
];
pub const KEYBOARD_BRIGHTNESS_TOKENS: &[&str] = &["dim", "low", "medium", "high", "bright"];

/// Settings English Modifier Keys sources (Keyboard Shortcuts sheet).
pub const MODIFIER_SOURCES: &[&str] = &[
    "caps-lock",
    "control",
    "option",
    "command",
    "globe",
];
/// Settings English Modifier Keys actions (identity when IOHID pairs are empty).
pub const MODIFIER_ACTIONS: &[&str] = &[
    "caps-lock",
    "control",
    "option",
    "command",
    "globe",
    "shift",
    "escape",
    "no-action",
];
const HID_USAGE: &[(&str, u64)] = &[
    ("caps-lock", 0x7000_00039),
    ("control", 0x7000_000E0),
    ("option", 0x7000_000E2),
    ("command", 0x7000_000E3),
    ("shift", 0x7000_000E1),
    ("escape", 0x7000_00029),
    ("globe", 0xFF00_000003),
];

/// Settings English Dictation “Shortcut”.
pub const DICTATION_SHORTCUTS: &[&str] = &[
    "press-microphone",
    "press-globe-twice",
    "press-fn-twice",
    "press-control-twice",
    "press-either-command-twice",
    "press-left-command-twice",
    "press-right-command-twice",
    "off",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputSource {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextReplacement {
    pub shortcut: String,
    pub phrase: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardShortcut {
    pub id: String,
    pub label: String,
    pub section: String,
    pub enabled: bool,
    pub combo: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardStatus {
    pub key_repeat_rate: String,
    pub delay_until_repeat: String,
    pub adjust_keyboard_brightness_in_low_light: bool,
    pub keyboard_brightness: String,
    pub backlight_off_after_inactivity: String,
    pub press_globe_key_to: String,
    pub keyboard_navigation: bool,
    pub fn_state: bool,
    pub correct_spelling_automatically: bool,
    pub capitalize_words_automatically: bool,
    pub add_period_with_double_space: bool,
    pub use_smart_quotes_and_dashes: bool,
    pub show_inline_predictive_text: bool,
    pub show_input_menu_in_menu_bar: bool,
    pub automatically_switch_to_documents_input_source: bool,
    pub dictation: bool,
    pub dictation_languages: String,
    pub dictation_shortcut: String,
    pub microphone_source: String,
    pub input_sources: Vec<InputSource>,
    pub text_replacements: Vec<TextReplacement>,
    pub shortcuts: Vec<KeyboardShortcut>,
    pub modifier_caps_lock: String,
    pub modifier_control: String,
    pub modifier_option: String,
    pub modifier_command: String,
    pub modifier_globe: String,
}

fn nearest_token(store: &[(&str, i32)], value: i32, fallback: &str) -> String {
    store
        .iter()
        .min_by_key(|(_, n)| (*n - value).abs())
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| fallback.to_string())
}

fn token_value(store: &[(&str, i32)], token: &str) -> Result<i32> {
    store
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, n)| *n)
        .ok_or(Error::Unsupported("keyboard token"))
}

fn on_pref(key: &str, default: bool) -> bool {
    prefs::get_bool(key).ok().flatten().unwrap_or(default)
}

fn layout_sources() -> Vec<InputSource> {
    let path = dirs_home().join("Library/Preferences/com.apple.HIToolbox.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(&path) else {
        return Vec::new();
    };
    let Some(Value::Array(items)) = root.get("AppleEnabledInputSources") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(dict) = item.as_dictionary() else {
            continue;
        };
        let kind = dict
            .get("InputSourceKind")
            .and_then(Value::as_string)
            .unwrap_or("");
        if kind != "Keyboard Layout" {
            continue;
        }
        let label = dict
            .get("KeyboardLayout Name")
            .and_then(Value::as_string)
            .unwrap_or("U.S.")
            .to_string();
        let id = dict
            .get("KeyboardLayout ID")
            .and_then(Value::as_signed_integer)
            .map(|n| format!("layout:{n}"))
            .unwrap_or_else(|| format!("layout:{}", kebab(&label)));
        out.push(InputSource { id, label });
    }
    out
}

fn text_replacements() -> Vec<TextReplacement> {
    let Ok(Some(raw)) = prefs_replacement_items() else {
        return Vec::new();
    };
    raw
}

fn prefs_replacement_items() -> Result<Option<Vec<TextReplacement>>> {
    let path = dirs_home().join("Library/Preferences/.GlobalPreferences.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(&path) else {
        return Ok(None);
    };
    let Some(Value::Array(items)) = root.get("NSUserDictionaryReplacementItems") else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for item in items {
        let Some(dict) = item.as_dictionary() else {
            continue;
        };
        let shortcut = dict
            .get("replace")
            .and_then(Value::as_string)
            .unwrap_or("")
            .to_string();
        let phrase = dict
            .get("with")
            .and_then(Value::as_string)
            .unwrap_or("")
            .to_string();
        if shortcut.is_empty() {
            continue;
        }
        let on = dict
            .get("on")
            .and_then(Value::as_signed_integer)
            .map(|n| n != 0)
            .or_else(|| dict.get("on").and_then(Value::as_boolean))
            .unwrap_or(true);
        out.push(TextReplacement {
            shortcut,
            phrase,
            on,
        });
    }
    Ok(Some(out))
}

fn shortcuts() -> Vec<KeyboardShortcut> {
    let table = default_shortcut_table();
    let enabled = symbolic_enabled();
    let combos = symbolic_combos();
    table
        .into_iter()
        .map(|mut row| {
            if let Some(hotkey) = row
                .id
                .strip_prefix("shortcut:")
                .and_then(|s| s.parse::<i64>().ok())
            {
                if let Some(on) = enabled.get(&hotkey) {
                    row.enabled = *on;
                }
                if let Some(combo) = combos.get(&hotkey) {
                    row.combo = combo.clone();
                }
            }
            row
        })
        .collect()
}

fn symbolic_hotkeys() -> plist::Dictionary {
    match prefs::get_app_plist(SYMBOLIC, "AppleSymbolicHotKeys") {
        Ok(Some(Value::Dictionary(d))) => d,
        _ => plist::Dictionary::new(),
    }
}

fn write_symbolic_hotkeys(map: plist::Dictionary) -> Result<()> {
    prefs::set_app_plist(SYMBOLIC, "AppleSymbolicHotKeys", &Value::Dictionary(map))?;
    notify::post("com.apple.symbolichotkeys.changed")?;
    prefs::set_i32_app(SYMBOLIC, "AppleSymbolicHotKeysSeed", 1)
}

fn symbolic_enabled() -> std::collections::HashMap<i64, bool> {
    let mut map = std::collections::HashMap::new();
    let keys = symbolic_hotkeys();
    for (id, value) in keys {
        let Ok(n) = id.parse::<i64>() else {
            continue;
        };
        let on = value
            .as_dictionary()
            .and_then(|d| d.get("enabled"))
            .and_then(Value::as_boolean)
            .unwrap_or(false);
        map.insert(n, on);
    }
    map
}

const MOD_COMMAND: i64 = 0x10_0000;
const MOD_OPTION: i64 = 0x08_0000;
const MOD_CONTROL: i64 = 0x04_0000;
const MOD_SHIFT: i64 = 0x02_0000;

fn combo_token(char_key: i64, keycode: i64, modifiers: i64) -> String {
    let mut parts = Vec::new();
    if modifiers & MOD_CONTROL != 0 {
        parts.push("control");
    }
    if modifiers & MOD_OPTION != 0 {
        parts.push("option");
    }
    if modifiers & MOD_SHIFT != 0 {
        parts.push("shift");
    }
    if modifiers & MOD_COMMAND != 0 {
        parts.push("command");
    }
    let key = if (32..127).contains(&char_key) {
        let ch = char::from_u32(char_key as u32).unwrap_or('?');
        if ch.is_ascii_alphanumeric() {
            ch.to_ascii_lowercase().to_string()
        } else {
            match ch {
                '/' => "slash".into(),
                '=' => "equal".into(),
                '-' => "minus".into(),
                ',' => "comma".into(),
                '.' => "period".into(),
                ';' => "semicolon".into(),
                '\'' => "quote".into(),
                '[' => "lbracket".into(),
                ']' => "rbracket".into(),
                '\\' => "backslash".into(),
                _ => format!("key-{keycode}"),
            }
        }
    } else if keycode == 65535 {
        "none".into()
    } else {
        format!("key-{keycode}")
    };
    parts.push(key.as_str());
    if parts.len() == 1 && parts[0] == "none" {
        "none".into()
    } else {
        parts.join("-")
    }
}

fn symbolic_combos() -> std::collections::HashMap<i64, String> {
    let mut map = std::collections::HashMap::new();
    let keys = symbolic_hotkeys();
    for (id, value) in keys {
        let Ok(n) = id.parse::<i64>() else {
            continue;
        };
        let Some(params) = value
            .as_dictionary()
            .and_then(|d| d.get("value"))
            .and_then(Value::as_dictionary)
            .and_then(|d| d.get("parameters"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        if params.len() < 3 {
            continue;
        }
        let char_key = params[0].as_signed_integer().unwrap_or(0);
        let keycode = params[1].as_signed_integer().unwrap_or(0);
        let modifiers = params[2].as_signed_integer().unwrap_or(0);
        map.insert(n, combo_token(char_key, keycode, modifiers));
    }
    map
}

fn parse_combo(token: &str) -> Result<(i64, i64, i64)> {
    let mut modifiers = 0_i64;
    let mut key = None;
    for part in token.split('-') {
        match part {
            "control" => modifiers |= MOD_CONTROL,
            "option" => modifiers |= MOD_OPTION,
            "shift" => modifiers |= MOD_SHIFT,
            "command" => modifiers |= MOD_COMMAND,
            "none" => key = Some((65535_i64, 65535_i64)),
            letter if letter.len() == 1 => {
                let ch = letter.chars().next().unwrap();
                if !ch.is_ascii_alphanumeric() {
                    return Err(Error::Unsupported("combo key"));
                }
                let ch = ch.to_ascii_lowercase();
                let keycode = KEYCODES
                    .iter()
                    .find(|(c, _)| *c == ch)
                    .map(|(_, n)| *n)
                    .ok_or(Error::Unsupported("combo keycode"))?;
                key = Some((ch as i64, keycode));
            }
            _ => return Err(Error::Unsupported("combo token")),
        }
    }
    let (char_key, keycode) = key.ok_or(Error::Unsupported("combo needs a key"))?;
    Ok((char_key, keycode, modifiers))
}

/// US ANSI virtual keycodes for letters used in Settings combos.
const KEYCODES: &[(char, i64)] = &[
    ('a', 0),
    ('s', 1),
    ('d', 2),
    ('f', 3),
    ('h', 4),
    ('g', 5),
    ('z', 6),
    ('x', 7),
    ('c', 8),
    ('v', 9),
    ('b', 11),
    ('q', 12),
    ('w', 13),
    ('e', 14),
    ('r', 15),
    ('y', 16),
    ('t', 17),
    ('o', 31),
    ('u', 32),
    ('i', 34),
    ('p', 35),
    ('l', 37),
    ('j', 38),
    ('k', 40),
    ('n', 45),
    ('m', 46),
];

fn set_shortcut_combo(id: &str, token: &str) -> Result<()> {
    let hotkey = id
        .strip_prefix("combo:")
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(Error::Unsupported("keyboard combo id"))?;
    let (char_key, keycode, modifiers) = parse_combo(token)?;
    let mut map = symbolic_hotkeys();
    let mut entry = map
        .get(&hotkey.to_string())
        .and_then(Value::as_dictionary)
        .cloned()
        .unwrap_or_default();
    let mut value = plist::Dictionary::new();
    value.insert("type".into(), Value::String("standard".into()));
    value.insert(
        "parameters".into(),
        Value::Array(vec![
            Value::Integer(char_key.into()),
            Value::Integer(keycode.into()),
            Value::Integer(modifiers.into()),
        ]),
    );
    entry.insert("value".into(), Value::Dictionary(value));
    if !entry.contains_key("enabled") {
        entry.insert("enabled".into(), Value::Boolean(true));
    }
    map.insert(hotkey.to_string(), Value::Dictionary(entry));
    write_symbolic_hotkeys(map)
}

fn restore_shortcut_defaults() -> Result<()> {
    let mut map = symbolic_hotkeys();
    if map.is_empty() {
        return Ok(());
    }
    for (_id, value) in map.iter_mut() {
        if let Value::Dictionary(entry) = value {
            entry.remove("value");
        }
    }
    write_symbolic_hotkeys(map)
}

fn hid_usage(token: &str) -> Result<u64> {
    HID_USAGE
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, n)| *n)
        .ok_or(Error::Unsupported("modifier action"))
}

fn set_modifier(key: &str, next: &str) -> Result<()> {
    let source = key
        .strip_prefix("modifier-")
        .ok_or(Error::Unsupported("modifier key"))?;
    if !MODIFIER_SOURCES.contains(&source) || !MODIFIER_ACTIONS.contains(&next) {
        return Err(Error::Unsupported("modifier token"));
    }
    let mut current = modifier_map();
    match source {
        "caps-lock" => current.caps_lock = next.into(),
        "control" => current.control = next.into(),
        "option" => current.option = next.into(),
        "command" => current.command = next.into(),
        "globe" => current.globe = next.into(),
        _ => {}
    }
    let pairs = [
        ("caps-lock", current.caps_lock.as_str()),
        ("control", current.control.as_str()),
        ("option", current.option.as_str()),
        ("command", current.command.as_str()),
        ("globe", current.globe.as_str()),
    ];
    let mut objs = Vec::new();
    for (src, dst) in pairs {
        if src != dst {
            objs.push(format!(
                "{{\"HIDKeyboardModifierMappingSrc\":{},\"HIDKeyboardModifierMappingDst\":{}}}",
                hid_usage(src)?,
                hid_usage(dst)?
            ));
        }
    }
    let json = format!("{{\"HIDKeyboardModifierMappingPairs\":[{}]}}", objs.join(","));
    let status = std::process::Command::new("/usr/bin/hidutil")
        .args(["property", "--set", &json])
        .status()
        .map_err(Error::Io)?;
    if !status.success() {
        return Err(Error::Unsupported("hidutil modifier set failed"));
    }
    Ok(())
}

fn default_shortcut_table() -> Vec<KeyboardShortcut> {
    static TABLE: std::sync::OnceLock<Vec<KeyboardShortcut>> = std::sync::OnceLock::new();
    TABLE.get_or_init(load_default_shortcut_table).clone()
}

fn load_default_shortcut_table() -> Vec<KeyboardShortcut> {
    let path = PathBuf::from(
        "/System/Library/ExtensionKit/Extensions/KeyboardSettings.appex/Contents/Resources/en.lproj/DefaultShortcutsTable.xml",
    );
    let names = shortcut_loctable();
    let Ok(Value::Array(sections)) = Value::from_file(&path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for section in sections {
        let Some(dict) = section.as_dictionary() else {
            continue;
        };
        let section_raw = dict.get("name").and_then(Value::as_string).unwrap_or("");
        let section_label = localize(&names, section_raw);
        let Some(Value::Array(elements)) = dict.get("elements") else {
            continue;
        };
        for element in elements {
            let Some(el) = element.as_dictionary() else {
                continue;
            };
            let Some(hotkey) = el
                .get("sybmolichotkey")
                .and_then(Value::as_signed_integer)
            else {
                continue;
            };
            let raw = el.get("name").and_then(Value::as_string).unwrap_or("");
            let keycode = el.get("key").and_then(Value::as_signed_integer).unwrap_or(0);
            let modifiers = el
                .get("modifier")
                .and_then(Value::as_signed_integer)
                .unwrap_or(0);
            let char_key = el
                .get("charKey")
                .and_then(Value::as_signed_integer)
                .unwrap_or(0);
            out.push(KeyboardShortcut {
                id: format!("shortcut:{hotkey}"),
                label: localize(&names, raw),
                section: section_label.clone(),
                enabled: true,
                combo: combo_token(char_key, keycode, modifiers),
            });
        }
    }
    out
}

fn shortcut_loctable() -> plist::Dictionary {
    static NAMES: std::sync::OnceLock<plist::Dictionary> = std::sync::OnceLock::new();
    NAMES.get_or_init(load_shortcut_loctable).clone()
}

fn load_shortcut_loctable() -> plist::Dictionary {
    let path = PathBuf::from(
        "/System/Library/ExtensionKit/Extensions/KeyboardSettings.appex/Contents/Resources/DefaultShortcutsTable.loctable",
    );
    match Value::from_file(&path) {
        Ok(Value::Dictionary(root)) => root
            .get("en")
            .and_then(Value::as_dictionary)
            .cloned()
            .unwrap_or_default(),
        _ => plist::Dictionary::new(),
    }
}

fn localize(names: &plist::Dictionary, raw: &str) -> String {
    let key = raw
        .strip_prefix("DO_NOT_LOCALIZE: ")
        .unwrap_or(raw);
    names
        .get(key)
        .and_then(Value::as_string)
        .or_else(|| names.get(raw).and_then(Value::as_string))
        .unwrap_or(key)
        .to_string()
}

fn dictation_enabled() -> bool {
    prefs::get_bool_app(ASSISTANT, "Dictation Enabled")
        .ok()
        .flatten()
        .unwrap_or(false)
}

fn dictation_languages() -> String {
    let path = dirs_home()
        .join("Library/Preferences/com.apple.speech.recognition.AppleSpeechRecognition.prefs.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(&path) else {
        return "—".into();
    };
    let Some(Value::Array(langs)) = root.get("DictationIMPreferredLanguageIdentifiers") else {
        return "—".into();
    };
    let labels: Vec<String> = langs
        .iter()
        .filter_map(Value::as_string)
        .map(dictation_language_label)
        .collect();
    if labels.is_empty() {
        "—".into()
    } else {
        labels.join(", ")
    }
}

fn dictation_language_label(id: &str) -> String {
    match id {
        "en_US" | "en-US" => "English (United States)".into(),
        other => other.replace('_', "-"),
    }
}

fn dictation_shortcut() -> String {
    let path = dirs_home()
        .join("Library/Preferences/com.apple.speech.recognition.AppleSpeechRecognition.prefs.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(&path) else {
        return "press-microphone".into();
    };
    if let Some(tag) = root
        .get("DictationIMHotKeyIdentifier")
        .and_then(Value::as_string)
    {
        return match tag {
            "Microphone" | "PressMicrophone" => "press-microphone",
            "GlobeTwice" | "DoubleTapGlobe" => "press-globe-twice",
            "FnTwice" | "DoubleTapFn" => "press-fn-twice",
            "ControlTwice" => "press-control-twice",
            "CommandTwice" => "press-either-command-twice",
            "LeftCommandTwice" => "press-left-command-twice",
            "RightCommandTwice" => "press-right-command-twice",
            "Off" | "None" => "off",
            _ => "press-microphone",
        }
        .into();
    }
    if let Some(n) = root
        .get("DictationIMHotKeyModifierFlags")
        .and_then(Value::as_signed_integer)
    {
        return match n {
            0 => "press-microphone",
            _ => "press-globe-twice",
        }
        .into();
    }
    "press-microphone".into()
}

fn per_document_input() -> bool {
    let path = dirs_home().join("Library/Preferences/com.apple.HIToolbox.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(&path) else {
        return false;
    };
    root.get("AppleGlobalTextInputProperties")
        .and_then(Value::as_dictionary)
        .and_then(|d| {
            d.get("TextInputGlobal_PerDocumentInputSource")
                .or_else(|| d.get("TSMDocumentPerDocumentInputSource"))
        })
        .and_then(|v| v.as_boolean().or_else(|| v.as_signed_integer().map(|n| n != 0)))
        .unwrap_or(false)
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn kebab(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() {
                vec![c.to_ascii_lowercase()]
            } else {
                vec!['-']
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

unsafe fn dlsym<T: Copy>(path: &std::ffi::CStr, name: &std::ffi::CStr) -> Option<T> {
    let handle = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
    if handle.is_null() {
        return None;
    }
    let symbol = libc::dlsym(handle, name.as_ptr());
    (!symbol.is_null()).then(|| std::mem::transmute_copy(&symbol))
}

type ObjcId = *mut c_void;
type Sel = *mut c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const i8) -> ObjcId;
    fn sel_registerName(name: *const i8) -> Sel;
    fn class_getInstanceMethod(cls: ObjcId, name: Sel) -> *mut c_void;
    fn objc_msgSend();
}

fn load_core_brightness_objc() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| unsafe {
        let _ = libc::dlopen(CORE_BRIGHTNESS.as_ptr(), libc::RTLD_LAZY);
    });
}

fn with_brightness_client<T>(f: impl FnOnce(ObjcId, ObjcId) -> Option<T>) -> Option<T> {
    load_core_brightness_objc();
    unsafe {
        let cls = objc_getClass(b"KeyboardBrightnessClient\0".as_ptr() as *const i8);
        if cls.is_null() {
            return None;
        }
        let alloc: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
            std::mem::transmute(objc_msgSend as *const ());
        let init: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
            std::mem::transmute(objc_msgSend as *const ());
        let obj = init(
            alloc(cls, sel_registerName(b"alloc\0".as_ptr() as *const i8)),
            sel_registerName(b"init\0".as_ptr() as *const i8),
        );
        if obj.is_null() {
            return None;
        }
        let out = f(cls, obj);
        let rel: unsafe extern "C" fn(ObjcId, Sel) = std::mem::transmute(objc_msgSend as *const ());
        rel(obj, sel_registerName(b"release\0".as_ptr() as *const i8));
        out
    }
}

fn keyboard_id() -> u64 {
    1
}

fn keyboard_brightness_value() -> Option<f32> {
    with_brightness_client(|cls, obj| unsafe {
        let getter = sel_registerName(b"brightnessForKeyboard:\0".as_ptr() as *const i8);
        if class_getInstanceMethod(cls, getter).is_null() {
            return None;
        }
        let get: unsafe extern "C" fn(ObjcId, Sel, u64) -> f32 =
            std::mem::transmute(objc_msgSend as *const ());
        let value = get(obj, getter, keyboard_id());
        (value.is_finite() && (0.0..=1.0).contains(&value)).then_some(value)
    })
}

fn set_keyboard_brightness_value(value: f32) -> Result<()> {
    let ok = with_brightness_client(|cls, obj| unsafe {
        let setter = sel_registerName(b"setBrightness:forKeyboard:\0".as_ptr() as *const i8);
        if class_getInstanceMethod(cls, setter).is_null() {
            return Some(false);
        }
        let set: unsafe extern "C" fn(ObjcId, Sel, f32, u64) =
            std::mem::transmute(objc_msgSend as *const ());
        set(obj, setter, value, keyboard_id());
        Some(true)
    })
    .unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(Error::Unsupported("KeyboardBrightnessClient"))
    }
}

fn keyboard_brightness_token(value: f32) -> &'static str {
    KEYBOARD_BRIGHTNESS
        .iter()
        .min_by(|(_, left), (_, right)| {
            (left - value)
                .abs()
                .partial_cmp(&(right - value).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(token, _)| *token)
        .unwrap_or("low")
}

fn keyboard_brightness() -> String {
    keyboard_brightness_token(keyboard_brightness_value().unwrap_or(0.32)).into()
}

fn set_keyboard_brightness(token: &str) -> Result<()> {
    let value = KEYBOARD_BRIGHTNESS
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, value)| *value)
        .ok_or(Error::Unsupported("keyboard-brightness"))?;
    set_keyboard_brightness_value(value)
}

fn backlight_auto() -> bool {
    unsafe {
        type Get = unsafe extern "C" fn() -> u8;
        dlsym::<Get>(CORE_BRIGHTNESS, c"CBALCGetKeyboardAutoBrightnessEnabled")
            .map(|f| f() != 0)
            .unwrap_or(false)
    }
}

fn backlight_auto_set(on: bool) -> Result<()> {
    unsafe {
        type Set = unsafe extern "C" fn(u8);
        let set: Set = dlsym(CORE_BRIGHTNESS, c"CBALCSetKeyboardAutoBrightnessEnabled")
            .ok_or(Error::Unsupported("keyboard backlight auto"))?;
        set(u8::from(on));
    }
    Ok(())
}

fn backlight_idle() -> String {
    let seconds = unsafe {
        type Get = unsafe extern "C" fn() -> i32;
        dlsym::<Get>(CORE_BRIGHTNESS, c"CBALCGetKeyboardDimTime")
            .map(|f| f())
            .unwrap_or(0)
    };
    nearest_token(BACKLIGHT_IDLE_STORE, seconds, "never")
}

fn backlight_idle_set(token: &str) -> Result<()> {
    let seconds = token_value(BACKLIGHT_IDLE_STORE, token)?;
    unsafe {
        type Set = unsafe extern "C" fn(i32);
        let set: Set = dlsym(CORE_BRIGHTNESS, c"CBALCSetKeyboardDimTime")
            .ok_or(Error::Unsupported("keyboard backlight idle"))?;
        set(seconds);
    }
    Ok(())
}

fn globe_action() -> String {
    let mode = unsafe {
        type Get = unsafe extern "C" fn() -> i32;
        dlsym::<Get>(DFR, c"DFRPresentationModeGetFNBehavior")
            .map(|f| f())
            .unwrap_or(1)
    };
    nearest_token(GLOBE_STORE, mode, "show-emoji-and-symbols")
}

fn globe_action_set(token: &str) -> Result<()> {
    let mode = token_value(GLOBE_STORE, token)?;
    unsafe {
        type Set = unsafe extern "C" fn(i32);
        let set: Set = dlsym(DFR, c"DFRPresentationModeSetFNBehavior")
            .ok_or(Error::Unsupported("press-globe-key-to"))?;
        set(mode);
    }
    prefs::set_i32_app(HITOLBOX, "AppleFnUsageType", mode)?;
    notify::post("DFRPresentationModeConfigurationChangedNotification")?;
    Ok(())
}

fn keyboard_navigation() -> bool {
    prefs::get_i32(KEYBOARD_UI_MODE)
        .ok()
        .flatten()
        .is_some_and(|mode| mode & 2 != 0)
}

fn keyboard_navigation_set(on: bool) -> Result<()> {
    prefs::set_i32(KEYBOARD_UI_MODE, if on { 2 } else { 0 })?;
    notify::post("com.apple.KeyboardUIModeDidChange")
}

fn key_repeat_rate() -> String {
    match prefs::get_i32(KEY_REPEAT).ok().flatten() {
        Some(n) => nearest_token(KEY_REPEAT_STORE, n, "faster"),
        None => "faster".into(),
    }
}

fn delay_until_repeat() -> String {
    match prefs::get_i32(INITIAL_KEY_REPEAT).ok().flatten() {
        Some(n) => nearest_token(DELAY_STORE, n, "short"),
        None => "short".into(),
    }
}

pub fn get() -> Result<KeyboardStatus> {
    let modifiers = modifier_map();
    Ok(KeyboardStatus {
        key_repeat_rate: key_repeat_rate(),
        delay_until_repeat: delay_until_repeat(),
        adjust_keyboard_brightness_in_low_light: backlight_auto(),
        keyboard_brightness: keyboard_brightness(),
        backlight_off_after_inactivity: backlight_idle(),
        press_globe_key_to: globe_action(),
        keyboard_navigation: keyboard_navigation(),
        fn_state: on_pref(FN_STATE, false),
        correct_spelling_automatically: on_pref(SPELLING, false),
        capitalize_words_automatically: on_pref(CAPITALIZE, false),
        add_period_with_double_space: on_pref(PERIOD, false),
        use_smart_quotes_and_dashes: on_pref(QUOTES, false) && on_pref(DASHES, false),
        show_inline_predictive_text: on_pref(INLINE, false),
        show_input_menu_in_menu_bar: prefs::get_i32_app(TEXT_INPUT_MENU, "visible")
            .ok()
            .flatten()
            .is_some_and(|n| n != 0),
        automatically_switch_to_documents_input_source: per_document_input(),
        dictation: dictation_enabled(),
        dictation_languages: dictation_languages(),
        dictation_shortcut: dictation_shortcut(),
        microphone_source: "automatic".into(),
        input_sources: layout_sources(),
        text_replacements: text_replacements(),
        shortcuts: shortcuts(),
        modifier_caps_lock: modifiers.caps_lock,
        modifier_control: modifiers.control,
        modifier_option: modifiers.option,
        modifier_command: modifiers.command,
        modifier_globe: modifiers.globe,
    })
}

struct ModifierMap {
    caps_lock: String,
    control: String,
    option: String,
    command: String,
    globe: String,
}

fn hid_token(usage: u64) -> String {
    HID_USAGE
        .iter()
        .find(|(_, n)| *n == usage)
        .map(|(token, _)| (*token).to_string())
        .unwrap_or_else(|| "no-action".into())
}

fn modifier_map() -> ModifierMap {
    let mut caps_lock = "caps-lock".to_string();
    let mut control = "control".to_string();
    let mut option = "option".to_string();
    let mut command = "command".to_string();
    let mut globe = "globe".to_string();
    let Some(raw) = crate::user_store::output(
        "/usr/bin/hidutil",
        &["property", "--get", "HIDKeyboardModifierMappingPairs"],
    ) else {
        return ModifierMap {
            caps_lock,
            control,
            option,
            command,
            globe,
        };
    };
    // Empty IOHID array = Settings identity map (live AX on this host).
    if raw.contains("(null)") || raw.contains("=()") || raw.contains("=(\n)") {
        return ModifierMap {
            caps_lock,
            control,
            option,
            command,
            globe,
        };
    }
    let mut src = None::<u64>;
    let mut dst = None::<u64>;
    for line in raw.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("HIDKeyboardModifierMappingSrc = ") {
            src = rest.trim_end_matches(';').parse().ok();
        } else if let Some(rest) = line.strip_prefix("HIDKeyboardModifierMappingDst = ") {
            dst = rest.trim_end_matches(';').parse().ok();
        }
        if let (Some(from), Some(to)) = (src, dst) {
            let action = hid_token(to);
            match hid_token(from).as_str() {
                "caps-lock" => caps_lock = action,
                "control" => control = action,
                "option" => option = action,
                "command" => command = action,
                "globe" => globe = action,
                _ => {}
            }
            src = None;
            dst = None;
        }
    }
    ModifierMap {
        caps_lock,
        control,
        option,
        command,
        globe,
    }
}

fn set_bool_global(key: &str, on: bool) -> Result<()> {
    prefs::set_bool(key, on)
}

fn set_on(next: &str) -> Result<bool> {
    match next {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("keyboard expects on/off")),
    }
}

fn set_shortcut_enabled(id: &str, on: bool) -> Result<()> {
    let hotkey = id
        .strip_prefix("shortcut:")
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(Error::Unsupported("keyboard shortcut id"))?;
    let mut map = symbolic_hotkeys();
    let mut entry = map
        .get(&hotkey.to_string())
        .and_then(Value::as_dictionary)
        .cloned()
        .unwrap_or_default();
    entry.insert("enabled".into(), Value::Boolean(on));
    map.insert(hotkey.to_string(), Value::Dictionary(entry));
    write_symbolic_hotkeys(map)
}

fn set_dictation(on: bool) -> Result<()> {
    prefs::set_bool_app(ASSISTANT, "Dictation Enabled", on)?;
    notify::post("DictationIMNotificationEnabledStateChanged")
}

fn set_dictation_shortcut(token: &str) -> Result<()> {
    if !DICTATION_SHORTCUTS.contains(&token) {
        return Err(Error::Unsupported("dictation-shortcut"));
    }
    let ident = match token {
        "press-microphone" => "Microphone",
        "press-globe-twice" => "GlobeTwice",
        "press-fn-twice" => "FnTwice",
        "press-control-twice" => "ControlTwice",
        "press-either-command-twice" => "CommandTwice",
        "press-left-command-twice" => "LeftCommandTwice",
        "press-right-command-twice" => "RightCommandTwice",
        "off" => "Off",
        _ => return Err(Error::Unsupported("dictation-shortcut")),
    };
    prefs::set_string_app(SPEECH, "DictationIMHotKeyIdentifier", ident)?;
    notify::post("com.apple.speech.recognition.AppleSpeechRecognition.prefs")
}

fn set_per_document(on: bool) -> Result<()> {
    let path = dirs_home().join("Library/Preferences/com.apple.HIToolbox.plist");
    let mut root = match Value::from_file(&path) {
        Ok(Value::Dictionary(d)) => d,
        _ => plist::Dictionary::new(),
    };
    let mut props = root
        .get("AppleGlobalTextInputProperties")
        .and_then(Value::as_dictionary)
        .cloned()
        .unwrap_or_default();
    props.insert(
        "TextInputGlobal_PerDocumentInputSource".into(),
        Value::Boolean(on),
    );
    root.insert(
        "AppleGlobalTextInputProperties".into(),
        Value::Dictionary(props),
    );
    Value::Dictionary(root)
        .to_file_xml(&path)
        .map_err(|e| Error::Plist(e.to_string()))?;
    notify::post("AppleEnabledInputSourcesChangedNotification")
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "key-repeat-rate" => {
            prefs::set_i32(KEY_REPEAT, token_value(KEY_REPEAT_STORE, next)?)?;
            notify::post("AppleKeyRepeatChanged")
        }
        "delay-until-repeat" => {
            prefs::set_i32(INITIAL_KEY_REPEAT, token_value(DELAY_STORE, next)?)?;
            notify::post("AppleInitialKeyRepeatChanged")
        }
        "adjust-keyboard-brightness-in-low-light" => backlight_auto_set(set_on(next)?),
        "keyboard-brightness" => set_keyboard_brightness(next),
        "backlight-off-after-inactivity" => backlight_idle_set(next),
        "press-globe-key-to" => globe_action_set(next),
        "keyboard-navigation" => keyboard_navigation_set(set_on(next)?),
        "fn-state" => {
            prefs::set_bool(FN_STATE, set_on(next)?)?;
            notify::post("com.apple.keyboard.fnstatedidchange")
        }
        "correct-spelling-automatically" => {
            let on = set_on(next)?;
            set_bool_global(SPELLING, on)?;
            set_bool_global(WEB_SPELLING, on)
        }
        "capitalize-words-automatically" => set_bool_global(CAPITALIZE, set_on(next)?),
        "add-period-with-double-space" => set_bool_global(PERIOD, set_on(next)?),
        "use-smart-quotes-and-dashes" => {
            let on = set_on(next)?;
            set_bool_global(QUOTES, on)?;
            set_bool_global(DASHES, on)
        }
        "show-inline-predictive-text" => set_bool_global(INLINE, set_on(next)?),
        "show-input-menu-in-menu-bar" => {
            prefs::set_i32_app(TEXT_INPUT_MENU, "visible", i32::from(set_on(next)?))
        }
        "automatically-switch-to-documents-input-source" => set_per_document(set_on(next)?),
        "dictation" => set_dictation(set_on(next)?),
        "dictation-shortcut" => set_dictation_shortcut(next),
        "microphone-source" => Err(Error::Unsupported(
            "microphone-source follows the system default input",
        )),
        key if key.starts_with("shortcut:") => set_shortcut_enabled(key, set_on(next)?),
        key if key.starts_with("combo:") => set_shortcut_combo(key, next),
        "restore-defaults" if next == "run" => restore_shortcut_defaults(),
        "modifier-caps-lock"
        | "modifier-control"
        | "modifier-option"
        | "modifier-command"
        | "modifier-globe" => Err(Error::Unsupported(
            "modifier keys IOHID write does not persist; Settings AX stays identity",
        )),
        _ => Err(Error::Unsupported("keyboard field")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_tokens_are_kebab() {
        for token in KEY_REPEAT_RATES
            .iter()
            .chain(DELAY_UNTIL_REPEAT)
            .chain(GLOBE_ACTIONS)
            .chain(BACKLIGHT_IDLE)
            .chain(DICTATION_SHORTCUTS)
            .chain(MODIFIER_SOURCES)
            .chain(MODIFIER_ACTIONS)
        {
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{token}"
            );
        }
        for (token, _) in KEYBOARD_BRIGHTNESS {
            assert!(
                token
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{token}"
            );
        }
    }

    #[test]
    fn globe_live_host_maps_show_emoji() {
        assert_eq!(
            nearest_token(GLOBE_STORE, 1, "show-emoji-and-symbols"),
            "show-emoji-and-symbols"
        );
    }

    #[test]
    fn backlight_never_is_zero() {
        assert_eq!(token_value(BACKLIGHT_IDLE_STORE, "never").unwrap(), 0);
    }

    #[test]
    fn keyboard_brightness_ax_maps_low() {
        assert_eq!(keyboard_brightness_token(0.31506), "low");
        assert_eq!(keyboard_brightness_token(0.55), "medium");
    }

    #[test]
    fn host_modifier_keys_are_identity() {
        let status = get().expect("keyboard get");
        assert_eq!(status.modifier_caps_lock, "caps-lock");
        assert_eq!(status.modifier_control, "control");
        assert_eq!(status.modifier_option, "option");
        assert_eq!(status.modifier_command, "command");
        assert_eq!(status.modifier_globe, "globe");
    }

    #[test]
    fn dock_hide_combo_is_option_command_d() {
        assert_eq!(combo_token(100, 2, 1572864), "option-command-d");
        let (ch, key, mods) = parse_combo("option-command-d").unwrap();
        assert_eq!(ch, b'd' as i64);
        assert_eq!(key, 2);
        assert_eq!(mods, 1572864);
    }
}
