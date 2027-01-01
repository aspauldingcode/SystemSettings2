//! Wallpaper store contract ported from macos-wallpaper-daemon-rse.
//! See `docs/re/wallpaper.md`. No AppleScript.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use plist::{Dictionary, Value};

use crate::notify;
use crate::prefs;
use crate::{Error, Result};

const SCREENSAVER_APP: &str = "com.apple.screensaver";
const SCREENSAVER_IDLE_TIME: &str = "idleTime";
const SCREENSAVER_SHOW_CLOCK: &str = "showClock";
const LOGINWINDOW_PLIST: &str = "/Library/Preferences/com.apple.loginwindow.plist";
const LOGINWINDOW_NOTIFY: &str = "com.apple.loginwindow";
const WALLPAPERS_DB: &str = "/var/db/Wallpapers";

/// Wallpaper `ClockFont` / `ClockAppearanceView` AllCases.
pub const CLOCK_FONTS: &[&str] = &["soft", "rounded", "stencil", "newYork", "slab", "rail"];
/// Weight slider is 0…1000 (`ClockSettings.plist` `FontWeight` is a real).
pub const CLOCK_WEIGHTS: &[&str] = &["200", "300", "361", "400", "500", "700"];

mod gallery;
pub use gallery::{
    apply_custom_color, apply_selection, gallery, preview_png, selection_in_progress,
    selection_progress, set_dynamic_style, ColorShuffle, GalleryItem, GalleryKind, GallerySection,
    SelectionProgress, COLOR_PRESETS, DYNAMIC_STYLES, SHUFFLE_INTERVALS, SHUFFLE_INTERVAL_TOKENS,
};

pub(crate) const PROVIDER_IMAGE: &str = "com.apple.wallpaper.choice.image";
pub(crate) const PROVIDER_COLOR: &str = "com.apple.wallpaper.choice.color";
pub(crate) const PROVIDER_DYNAMIC: &str = "com.apple.wallpaper.choice.dynamic";
pub(crate) const PROVIDER_SEQUOIA: &str = "com.apple.wallpaper.choice.sequoia";
pub(crate) const PROVIDER_SONOMA: &str = "com.apple.wallpaper.choice.sonoma";
pub(crate) const PROVIDER_MACINTOSH: &str = "com.apple.wallpaper.choice.macintosh";
pub(crate) const PROVIDER_VENTURA: &str = "com.apple.wallpaper.choice.ventura";
pub(crate) const PROVIDER_MONTEREY: &str = "com.apple.wallpaper.choice.monterey";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenSaverMode {
    /// Settings → Use Screen Saver → Automatic. Index `Type=linked`.
    Automatic,
    /// Custom gallery. Index `Type=individual` + Desktop + Idle.
    Custom,
}

impl ScreenSaverMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Custom => "custom",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "automatic" | "auto" | "linked" | "on" => Self::Automatic,
            _ => Self::Custom,
        }
    }
}

/// Settings → Clock Appearance… → Show large clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LargeClock {
    /// `ON_SCREEN_SAVER_AND_LOCK_SCREEN` — `ShowsBigClock` + screensaver `showClock`.
    ScreenSaverAndLock,
    /// `ON_LOCK_SCREEN` — `ShowsBigClock` only. Home default.
    LockScreen,
    /// `SHOW_CLOCK_NEVER`.
    Never,
}

impl LargeClock {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ScreenSaverAndLock => "on-saver-and-lock",
            Self::LockScreen => "on-lock-screen",
            Self::Never => "never",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "on-saver-and-lock" | "screensaver-and-lock" | "on screen saver and lock screen" => {
                Self::ScreenSaverAndLock
            }
            "never" | "off" | "hidden" => Self::Never,
            _ => Self::LockScreen,
        }
    }

    fn shows_big_clock(self) -> bool {
        !matches!(self, Self::Never)
    }

    fn show_on_screen_saver(self) -> bool {
        matches!(self, Self::ScreenSaverAndLock)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockAppearance {
    pub font: String,
    pub weight: i32,
    pub large: LargeClock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Crop,
    Fit,
    Fill,
    Stretch,
    Center,
}

impl Placement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Crop => "crop",
            Self::Fit => "fit",
            Self::Fill => "fill",
            Self::Stretch => "stretch",
            Self::Center => "center",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "fill" | "crop" | "scale-to-fill" | "scaletofill" => Self::Crop,
            "fit" | "scale-to-fit" => Self::Fit,
            "stretch" => Self::Stretch,
            "center" => Self::Center,
            _ => Self::Crop,
        }
    }

    fn picker_id(self) -> &'static str {
        match self {
            Self::Crop | Self::Fill => "Crop",
            Self::Fit => "Fit",
            Self::Stretch => "Stretch",
            Self::Center => "Center",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallpaperStatus {
    pub show_on_all_spaces: bool,
    pub desktop: Option<String>,
    pub idle: Option<String>,
    pub placement: Placement,
    /// Screen Saver → Start Screen Saver… delay. Seconds. `0` = Never.
    pub screen_saver_idle_seconds: i32,
    pub screen_saver_mode: ScreenSaverMode,
    pub clock: ClockAppearance,
    /// Public gallery token (`color:black`, `dynamic:tahoe`, `picture:mac-blue`, …).
    pub selection: String,
    /// Slint-readable PNG/JPEG of the current desktop.
    pub preview: Option<String>,
    /// `automatic` / `light` / `dark` for dynamic tiles.
    pub dynamic_style: String,
    /// Colors shuffle interval. `—` when Colors shuffle is not selected.
    pub shuffle_interval: String,
    /// Settings → Randomly. `on` / `off` / `—`.
    pub shuffle_randomly: String,
    /// Settings → Gradient. `on` / `off` / `—`.
    pub gradient: String,
}

pub(crate) fn index_path() -> PathBuf {
    dirs_home().join("Library/Application Support/com.apple.wallpaper/Store/Index.plist")
}

pub(crate) fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub(crate) fn load_index() -> Result<Dictionary> {
    let path = index_path();
    if !path.exists() {
        return Err(Error::Wallpaper(format!(
            "missing {} — open System Settings → Wallpaper once",
            path.display()
        )));
    }
    match Value::from_file(&path).map_err(|e| Error::Plist(e.to_string()))? {
        Value::Dictionary(d) => Ok(d),
        _ => Err(Error::Plist("Index.plist root is not a dictionary".into())),
    }
}

pub(crate) fn save_index(root: &Dictionary) -> Result<()> {
    let path = index_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("plist.tmp");
    Value::Dictionary(root.clone())
        .to_file_binary(&tmp)
        .map_err(|e| Error::Plist(e.to_string()))?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

pub(crate) fn decode_nested(data: &[u8]) -> Result<Dictionary> {
    match Value::from_reader(std::io::Cursor::new(data)).map_err(|e| Error::Plist(e.to_string()))? {
        Value::Dictionary(d) => Ok(d),
        _ => Err(Error::Plist("nested bplist is not a dictionary".into())),
    }
}

fn image_url_from_desktop(desktop: &Dictionary) -> Option<String> {
    let content = desktop.get("Content")?.as_dictionary()?;
    let choices = content.get("Choices")?.as_array()?;
    let choice = choices.first()?.as_dictionary()?;
    let cfg = choice.get("Configuration")?.as_data()?;
    let inner = decode_nested(cfg).ok()?;
    let url = inner.get("url")?.as_dictionary()?;
    url.get("relative")?.as_string().map(|s| s.to_string())
}

fn placement_from_desktop(desktop: &Dictionary) -> Placement {
    let Some(content) = desktop.get("Content").and_then(Value::as_dictionary) else {
        return Placement::Crop;
    };
    let Some(data) = content.get("EncodedOptionValues").and_then(Value::as_data) else {
        return Placement::Crop;
    };
    let Ok(eov) = decode_nested(data) else {
        return Placement::Crop;
    };
    let id = eov
        .get("values")
        .and_then(Value::as_dictionary)
        .and_then(|v| v.get("placement"))
        .and_then(Value::as_dictionary)
        .and_then(|v| v.get("picker"))
        .and_then(Value::as_dictionary)
        .and_then(|v| v.get("_0"))
        .and_then(Value::as_dictionary)
        .and_then(|v| v.get("id"))
        .and_then(Value::as_string)
        .unwrap_or("Crop");
    Placement::parse(id)
}

fn all_spaces(root: &Dictionary) -> Option<&Dictionary> {
    root.get("AllSpacesAndDisplays")
        .and_then(Value::as_dictionary)
}

fn content_node(all: &Dictionary) -> Option<&Dictionary> {
    all.get("Desktop")
        .and_then(Value::as_dictionary)
        .or_else(|| all.get("Linked").and_then(Value::as_dictionary))
}

pub fn status() -> Result<WallpaperStatus> {
    let root = load_index()?;
    let all = all_spaces(&root);
    let spaces = root.get("Spaces").and_then(Value::as_dictionary);
    let empty_spaces = spaces.map(|s| s.is_empty()).unwrap_or(true);
    let linked = all
        .map(|a| a.get("Type").and_then(Value::as_string) == Some("linked"))
        .unwrap_or(false);
    let has_content = all
        .map(|a| a.contains_key("Desktop") || a.contains_key("Linked"))
        .unwrap_or(false);
    let fallback_node = per_space_desktop_node(&root);
    let node = all.and_then(content_node).or(fallback_node.as_ref());
    let desktop = node.and_then(image_url_from_desktop);
    let selection = gallery::selection_from_index(&root);
    let preview = gallery::preview_for_status(&selection, desktop.as_deref());
    let shuffle = gallery::color_shuffle_from_index(&root, &selection);
    Ok(WallpaperStatus {
        show_on_all_spaces: has_content && empty_spaces,
        desktop,
        idle: all
            .and_then(|a| a.get("Idle"))
            .and_then(Value::as_dictionary)
            .and_then(image_url_from_desktop),
        placement: node.map(placement_from_desktop).unwrap_or(Placement::Crop),
        screen_saver_idle_seconds: screen_saver_idle_seconds()?,
        screen_saver_mode: if linked {
            ScreenSaverMode::Automatic
        } else {
            ScreenSaverMode::Custom
        },
        clock: clock_appearance(),
        selection: selection.clone(),
        preview,
        dynamic_style: gallery::dynamic_style_from_index(&root),
        shuffle_interval: shuffle.interval,
        shuffle_randomly: shuffle.randomly,
        gradient: shuffle.gradient,
    })
}

/// LoginUIKit `LUIClockSettings` + loginwindow `ClockFont*` + screensaver `showClock`.
pub fn clock_appearance() -> ClockAppearance {
    let login = loginwindow_clock();
    let file = user_clock_settings();
    let font = file
        .as_ref()
        .and_then(|d| d.font.clone())
        .filter(|s| !s.is_empty())
        .or(login.font)
        .unwrap_or_else(|| "soft".into());
    let weight = file
        .as_ref()
        .and_then(|d| d.weight)
        .or(login.weight)
        .unwrap_or(361);
    let shows_big = file
        .as_ref()
        .and_then(|d| d.shows_big_clock)
        .unwrap_or(true);
    let show_saver = screensaver_show_clock();
    ClockAppearance {
        font,
        weight,
        large: if !shows_big {
            LargeClock::Never
        } else if show_saver {
            LargeClock::ScreenSaverAndLock
        } else {
            LargeClock::LockScreen
        },
    }
}

/// `ClockFontIdentifier` / `ClockFontWeight` plus `/var/db/Wallpapers/<guid>/ClockSettings.plist`.
pub fn set_clock_appearance(font: &str, weight: i32) -> Result<()> {
    let font = parse_clock_font(font)?;
    let weight = weight.clamp(0, 1000);
    let current = clock_appearance();
    write_clock_stores(font, weight, current.large.shows_big_clock(), None)?;
    notify_clock()
}

pub fn set_large_clock(choice: &str) -> Result<()> {
    let large = match choice {
        "on-saver-and-lock" => LargeClock::ScreenSaverAndLock,
        "on-lock-screen" => LargeClock::LockScreen,
        "never" => LargeClock::Never,
        _ => return Err(Error::Unsupported("clock-large")),
    };
    let current = clock_appearance();
    prefs::set_bool_app_current_host(
        SCREENSAVER_APP,
        SCREENSAVER_SHOW_CLOCK,
        large.show_on_screen_saver(),
    )?;
    if current.large.shows_big_clock() != large.shows_big_clock() {
        write_clock_stores(&current.font, current.weight, large.shows_big_clock(), None)?;
    }
    notify_clock()
}

fn parse_clock_font(font: &str) -> Result<&'static str> {
    CLOCK_FONTS
        .iter()
        .copied()
        .find(|id| id.eq_ignore_ascii_case(font))
        .ok_or(Error::Unsupported("clock font"))
}

struct LoginwindowClock {
    font: Option<String>,
    weight: Option<i32>,
}

fn loginwindow_clock() -> LoginwindowClock {
    let Ok(Value::Dictionary(root)) = Value::from_file(LOGINWINDOW_PLIST) else {
        return LoginwindowClock {
            font: None,
            weight: None,
        };
    };
    LoginwindowClock {
        font: root
            .get("ClockFontIdentifier")
            .and_then(Value::as_string)
            .map(str::to_string)
            .filter(|s| !s.is_empty()),
        weight: plist_i32(root.get("ClockFontWeight")),
    }
}

struct ClockSettingsFile {
    font: Option<String>,
    weight: Option<i32>,
    shows_big_clock: Option<bool>,
    numbering: Option<String>,
    shows_24h: Option<bool>,
}

fn user_clock_settings() -> Option<ClockSettingsFile> {
    let path = clock_settings_path()?;
    let Value::Dictionary(root) = Value::from_file(&path).ok()? else {
        return None;
    };
    Some(ClockSettingsFile {
        font: root
            .get("FontIdentifier")
            .and_then(Value::as_string)
            .map(str::to_string)
            .filter(|s| !s.is_empty()),
        weight: plist_i32(root.get("FontWeight")),
        shows_big_clock: root.get("ShowsBigClock").and_then(plist_bool),
        numbering: root
            .get("NumberingSystem")
            .and_then(Value::as_string)
            .map(str::to_string),
        shows_24h: root.get("shows24HourTime").and_then(plist_bool),
    })
}

fn clock_settings_path() -> Option<PathBuf> {
    Some(
        PathBuf::from(WALLPAPERS_DB)
            .join(user_guid()?)
            .join("ClockSettings.plist"),
    )
}

fn user_guid() -> Option<String> {
    let user = std::env::var("USER").ok()?;
    let out = Command::new("/usr/bin/dscl")
        .args([".", "-read", &format!("/Users/{user}"), "GeneratedUID"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout)
        .ok()?
        .split_whitespace()
        .nth(1)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn plist_i32(value: Option<&Value>) -> Option<i32> {
    let value = value?;
    value
        .as_signed_integer()
        .map(|n| n as i32)
        .or_else(|| value.as_real().map(|f| f as i32))
}

fn plist_bool(value: &Value) -> Option<bool> {
    value.as_boolean().or_else(|| {
        value
            .as_signed_integer()
            .map(|n| n != 0)
            .or_else(|| value.as_real().map(|f| f != 0.0))
    })
}

fn screensaver_show_clock() -> bool {
    prefs::get_bool_app_current_host(SCREENSAVER_APP, SCREENSAVER_SHOW_CLOCK)
        .ok()
        .flatten()
        .unwrap_or(false)
}

fn write_clock_stores(
    font: &str,
    weight: i32,
    shows_big: bool,
    file: Option<ClockSettingsFile>,
) -> Result<()> {
    let existing = file.or_else(user_clock_settings);
    let numbering = existing
        .as_ref()
        .and_then(|d| d.numbering.clone())
        .unwrap_or_else(|| "latn".into());
    let shows_24h = existing.as_ref().and_then(|d| d.shows_24h).unwrap_or(false);
    let guid = user_guid().ok_or(Error::Unsupported("clock settings user GUID"))?;
    let dest = PathBuf::from(WALLPAPERS_DB)
        .join(&guid)
        .join("ClockSettings.plist");
    let tmp = std::env::temp_dir().join(format!("ss2-clock-settings-{guid}.plist"));
    write_clock_settings_plist(&tmp, font, weight, shows_big, &numbering, shows_24h)?;
    let dest_s = dest.display().to_string();
    let tmp_s = tmp.display().to_string();
    let dir_s = dest
        .parent()
        .ok_or(Error::Unsupported("clock settings path"))?
        .display()
        .to_string();
    let script = format!(
        "/usr/bin/defaults write /Library/Preferences/com.apple.loginwindow ClockFontIdentifier -string {font} && \
         /usr/bin/defaults write /Library/Preferences/com.apple.loginwindow ClockFontWeight -int {weight} && \
         /bin/mkdir -p {dir_s} && \
         /bin/cp {tmp_s} {dest_s} && \
         /usr/sbin/chown root:wheel {dest_s} && \
         /bin/chmod 644 {dest_s}"
    );
    privileged_shell(&script)
}

fn write_clock_settings_plist(
    path: &Path,
    font: &str,
    weight: i32,
    shows_big: bool,
    numbering: &str,
    shows_24h: bool,
) -> Result<()> {
    let mut root = Dictionary::new();
    root.insert("FontIdentifier".into(), Value::String(font.into()));
    root.insert("FontWeight".into(), Value::Real(weight as f64));
    root.insert("NumberingSystem".into(), Value::String(numbering.into()));
    root.insert("ShowsBigClock".into(), Value::Boolean(shows_big));
    root.insert("shows24HourTime".into(), Value::Boolean(shows_24h));
    Value::Dictionary(root)
        .to_file_xml(path)
        .map_err(|e| Error::Plist(e.to_string()))
}

fn privileged_shell(command: &str) -> Result<()> {
    crate::privileged::sh(command)
}

fn notify_clock() -> Result<()> {
    notify::post(LOGINWINDOW_NOTIFY)?;
    notify::post(notify::SCREENSAVER)?;
    notify::post(notify::WALLPAPER)
}

/// Settings writes this via `ScreenSaverDefaults.setDelay:` into ByHost `com.apple.screensaver`.
pub fn screen_saver_idle_seconds() -> Result<i32> {
    Ok(prefs::get_i32_app_current_host(SCREENSAVER_APP, SCREENSAVER_IDLE_TIME)?.unwrap_or(0))
}

pub fn set_screen_saver_idle_seconds(seconds: i32) -> Result<()> {
    prefs::set_i32_app_current_host(SCREENSAVER_APP, SCREENSAVER_IDLE_TIME, seconds)?;
    notify::post(notify::SCREENSAVER)
}

pub(crate) fn now_plist() -> Value {
    Value::Date(plist::Date::from(SystemTime::now()))
}

pub(crate) fn encode_bplist(obj: Dictionary) -> Result<Value> {
    let mut buf = Vec::new();
    Value::Dictionary(obj)
        .to_writer_binary(&mut buf)
        .map_err(|e| Error::Plist(e.to_string()))?;
    Ok(Value::Data(buf))
}

fn encode_configuration(file_url: &str) -> Result<Value> {
    encode_typed_file("imageFile", file_url)
}

pub(crate) fn encode_typed_file(kind: &str, file_url: &str) -> Result<Value> {
    let mut url = Dictionary::new();
    url.insert("relative".into(), Value::String(file_url.to_string()));
    let mut obj = Dictionary::new();
    obj.insert("type".into(), Value::String(kind.into()));
    obj.insert("url".into(), Value::Dictionary(url));
    encode_bplist(obj)
}

pub(crate) fn choice_node(
    provider: &str,
    configuration: Value,
    placement: Placement,
) -> Result<Dictionary> {
    choice_node_with_options(provider, configuration, placement, None)
}

/// `extras`: store frequency id (`thirtyMinutes`), randomly, gradient.
pub(crate) fn choice_node_with_options(
    provider: &str,
    configuration: Value,
    placement: Placement,
    extras: Option<(&str, bool, bool)>,
) -> Result<Dictionary> {
    let mut choice = Dictionary::new();
    choice.insert("Provider".into(), Value::String(provider.into()));
    choice.insert("Files".into(), Value::Array(vec![]));
    choice.insert("Configuration".into(), configuration);

    let mut content = Dictionary::new();
    content.insert(
        "Choices".into(),
        Value::Array(vec![Value::Dictionary(choice)]),
    );
    content.insert("Shuffle".into(), Value::String("$null".into()));
    content.insert(
        "EncodedOptionValues".into(),
        encode_options_full(placement, extras)?,
    );

    let mut node = Dictionary::new();
    node.insert("LastSet".into(), now_plist());
    node.insert("LastUse".into(), now_plist());
    node.insert("Content".into(), Value::Dictionary(content));
    Ok(node)
}

pub(crate) fn encode_options(placement: Placement) -> Result<Value> {
    encode_options_full(placement, None)
}

/// `extras`: store frequency id (`thirtyMinutes`), randomly, gradient.
pub(crate) fn encode_options_full(
    placement: Placement,
    extras: Option<(&str, bool, bool)>,
) -> Result<Value> {
    let picker = encode_picker(placement.picker_id());

    let mut color_inner = Dictionary::new();
    color_inner.insert(
        "components".into(),
        Value::Array(vec![
            Value::Real(0.25),
            Value::Real(0.41),
            Value::Real(0.67),
            Value::Real(1.0),
        ]),
    );
    color_inner.insert(
        "colorSpace".into(),
        Value::String("kCGColorSpaceGenericRGB".into()),
    );
    let mut color_wrap = Dictionary::new();
    color_wrap.insert("color".into(), Value::Dictionary(color_inner));
    let mut color0 = Dictionary::new();
    color0.insert("_0".into(), Value::Dictionary(color_wrap));
    let mut color = Dictionary::new();
    color.insert("color".into(), Value::Dictionary(color0));

    let mut values = Dictionary::new();
    values.insert("color".into(), Value::Dictionary(color));
    values.insert("placement".into(), Value::Dictionary(picker));
    if let Some((frequency, randomly, gradient)) = extras {
        values.insert(
            "shuffleFrequency".into(),
            Value::Dictionary(encode_picker(frequency)),
        );
        values.insert(
            "shuffleRandomly".into(),
            Value::Dictionary(encode_toggle(randomly)),
        );
        values.insert(
            "shouldGenerateGradient".into(),
            Value::Dictionary(encode_toggle(gradient)),
        );
    }
    let mut root = Dictionary::new();
    root.insert("values".into(), Value::Dictionary(values));
    let mut buf = Vec::new();
    Value::Dictionary(root)
        .to_writer_binary(&mut buf)
        .map_err(|e| Error::Plist(e.to_string()))?;
    Ok(Value::Data(buf))
}

fn encode_picker(id: &str) -> Dictionary {
    let mut ident = Dictionary::new();
    ident.insert("id".into(), Value::String(id.into()));
    let mut picker0 = Dictionary::new();
    picker0.insert("_0".into(), Value::Dictionary(ident));
    let mut picker = Dictionary::new();
    picker.insert("picker".into(), Value::Dictionary(picker0));
    picker
}

fn encode_toggle(on: bool) -> Dictionary {
    let mut inner = Dictionary::new();
    inner.insert("_0".into(), Value::Boolean(on));
    let mut toggle = Dictionary::new();
    toggle.insert("toggle".into(), Value::Dictionary(inner));
    toggle
}

pub(crate) fn image_node(file_url: &str, placement: Placement) -> Result<Dictionary> {
    let mut choice = Dictionary::new();
    choice.insert("Provider".into(), Value::String(PROVIDER_IMAGE.into()));
    choice.insert("Files".into(), Value::Array(vec![]));
    choice.insert("Configuration".into(), encode_configuration(file_url)?);

    let mut content = Dictionary::new();
    content.insert(
        "Choices".into(),
        Value::Array(vec![Value::Dictionary(choice)]),
    );
    content.insert("Shuffle".into(), Value::String("$null".into()));
    content.insert("EncodedOptionValues".into(), encode_options(placement)?);

    let mut node = Dictionary::new();
    node.insert("LastSet".into(), now_plist());
    node.insert("LastUse".into(), now_plist());
    node.insert("Content".into(), Value::Dictionary(content));
    Ok(node)
}

pub(crate) fn enable_all_displays(root: &mut Dictionary, desktop: Dictionary, idle: Option<Dictionary>) {
    let idle = idle.unwrap_or_else(|| desktop.clone());
    let mut all = Dictionary::new();
    all.insert("Type".into(), Value::String("individual".into()));
    all.insert("Desktop".into(), Value::Dictionary(desktop.clone()));
    all.insert("Idle".into(), Value::Dictionary(idle.clone()));
    root.insert("AllSpacesAndDisplays".into(), Value::Dictionary(all));

    let mut system = Dictionary::new();
    system.insert("Type".into(), Value::String("individual".into()));
    system.insert("Desktop".into(), Value::Dictionary(desktop));
    system.insert("Idle".into(), Value::Dictionary(idle));
    root.insert("SystemDefault".into(), Value::Dictionary(system));
    root.insert("Spaces".into(), Value::Dictionary(Dictionary::new()));
    root.insert("Displays".into(), Value::Dictionary(Dictionary::new()));
}

/// Settings → Use Screen Saver → Automatic. Desktop and screensaver share one Linked node.
fn enable_linked(root: &mut Dictionary, linked: Dictionary) {
    let mut all = Dictionary::new();
    all.insert("Type".into(), Value::String("linked".into()));
    all.insert("Linked".into(), Value::Dictionary(linked.clone()));
    root.insert("AllSpacesAndDisplays".into(), Value::Dictionary(all));

    let mut system = Dictionary::new();
    system.insert("Type".into(), Value::String("linked".into()));
    system.insert("Linked".into(), Value::Dictionary(linked));
    root.insert("SystemDefault".into(), Value::Dictionary(system));
    root.insert("Spaces".into(), Value::Dictionary(Dictionary::new()));
    root.insert("Displays".into(), Value::Dictionary(Dictionary::new()));
}

/// Desktop node when Show on all Spaces is OFF (lives under Spaces/Displays).
fn per_space_desktop_node(root: &Dictionary) -> Option<Dictionary> {
    if let Some(spaces) = root.get("Spaces").and_then(Value::as_dictionary) {
        for space in spaces.values() {
            let Some(space) = space.as_dictionary() else { continue };
            if let Some(desk) = space
                .get("Default")
                .and_then(Value::as_dictionary)
                .and_then(|d| d.get("Desktop"))
                .and_then(Value::as_dictionary)
            {
                return Some(desk.clone());
            }
            if let Some(disps) = space.get("Displays").and_then(Value::as_dictionary) {
                for disp in disps.values() {
                    if let Some(desk) = disp
                        .as_dictionary()
                        .and_then(|d| d.get("Desktop"))
                        .and_then(Value::as_dictionary)
                    {
                        return Some(desk.clone());
                    }
                }
            }
        }
    }
    if let Some(disps) = root.get("Displays").and_then(Value::as_dictionary) {
        for disp in disps.values() {
            if let Some(desk) = disp
                .as_dictionary()
                .and_then(|d| d.get("Desktop"))
                .and_then(Value::as_dictionary)
            {
                return Some(desk.clone());
            }
        }
    }
    root.get("SystemDefault")
        .and_then(Value::as_dictionary)
        .and_then(|s| s.get("Desktop"))
        .and_then(Value::as_dictionary)
        .cloned()
}

fn clone_content_node(root: &Dictionary) -> Option<Dictionary> {
    all_spaces(root)
        .and_then(content_node)
        .cloned()
        .or_else(|| per_space_desktop_node(root))
}

/// Settings → Show on all Spaces OFF: Index `perDisplaySpace` shape trapped
/// 2026-12-05 (`artifacts/re/wallpaper/Index-all-spaces-off.plist`).
fn enable_per_space_displays(
    root: &mut Dictionary,
    desktop: Dictionary,
    idle: Dictionary,
    spaces: &[String],
    displays: &[String],
) {
    let mut unit = Dictionary::new();
    unit.insert("Type".into(), Value::String("individual".into()));
    unit.insert("Desktop".into(), Value::Dictionary(desktop.clone()));
    unit.insert("Idle".into(), Value::Dictionary(idle.clone()));

    let mut spaces_dict = Dictionary::new();
    for space_uuid in spaces {
        let mut displays_dict = Dictionary::new();
        for display_uuid in displays {
            displays_dict.insert(display_uuid.clone(), Value::Dictionary(unit.clone()));
        }
        let mut space = Dictionary::new();
        space.insert("Default".into(), Value::Dictionary(unit.clone()));
        space.insert("Displays".into(), Value::Dictionary(displays_dict));
        spaces_dict.insert(space_uuid.clone(), Value::Dictionary(space));
    }

    let mut top_displays = Dictionary::new();
    for display_uuid in displays {
        top_displays.insert(display_uuid.clone(), Value::Dictionary(unit.clone()));
    }

    let mut all = Dictionary::new();
    all.insert("Type".into(), Value::String("idle".into()));
    all.insert("Idle".into(), Value::Dictionary(idle.clone()));
    root.insert("AllSpacesAndDisplays".into(), Value::Dictionary(all));

    let mut system = Dictionary::new();
    system.insert("Type".into(), Value::String("individual".into()));
    system.insert("Desktop".into(), Value::Dictionary(desktop));
    system.insert("Idle".into(), Value::Dictionary(idle));
    root.insert("SystemDefault".into(), Value::Dictionary(system));
    root.insert("Spaces".into(), Value::Dictionary(spaces_dict));
    root.insert("Displays".into(), Value::Dictionary(top_displays));
}

pub(crate) fn clone_idle_node(root: &Dictionary) -> Option<Dictionary> {
    all_spaces(root)?
        .get("Idle")
        .and_then(Value::as_dictionary)
        .cloned()
}

pub(crate) fn notify_agent() -> Result<()> {
    notify::post(notify::WALLPAPER)?;
    let uid = unsafe { libc::getuid() };
    let status = Command::new("/bin/launchctl")
        .args([
            "kickstart",
            "-k",
            &format!("gui/{uid}/com.apple.wallpaper.agent"),
        ])
        .status()?;
    if !status.success() {
        let _ = Command::new("/usr/bin/killall")
            .arg("WallpaperAgent")
            .status();
    }
    Ok(())
}

/// Persistence half of Settings → Show on all Spaces ON + set desktop image.
pub fn apply_all_spaces(path: &Path, scale: &str, also_idle: bool) -> Result<()> {
    if !path.is_file() {
        return Err(Error::Wallpaper(format!(
            "image not found: {}",
            path.display()
        )));
    }
    let file_url = format!("file://{}", path.canonicalize()?.display());
    let placement = Placement::parse(scale);
    let desktop = image_node(&file_url, placement)?;
    let idle = if also_idle {
        Some(desktop.clone())
    } else {
        load_index().ok().and_then(|root| {
            root.get("AllSpacesAndDisplays")
                .and_then(Value::as_dictionary)
                .and_then(|a| a.get("Idle"))
                .and_then(Value::as_dictionary)
                .cloned()
        })
    };
    let mut root = load_index()?;
    enable_all_displays(&mut root, desktop, idle);
    save_index(&root)?;
    notify_agent()
}

pub fn set_show_on_all_spaces(on: bool) -> Result<()> {
    if on {
        let mut root = load_index()?;
        let desktop = clone_content_node(&root)
            .ok_or_else(|| Error::Wallpaper("no current desktop image".into()))?;
        let idle = clone_idle_node(&root).unwrap_or_else(|| desktop.clone());
        enable_all_displays(&mut root, desktop, Some(idle));
        save_index(&root)?;
        return notify_agent();
    }

    let spaces = gallery::space_uuids();
    let displays = gallery::active_display_uuids();
    if spaces.is_empty() {
        return Err(Error::Wallpaper(
            "no live Mission Control space UUID (com.apple.spaces)".into(),
        ));
    }
    if displays.is_empty() {
        return Err(Error::Wallpaper(
            "no live display UUID (com.apple.spaces / windowserver)".into(),
        ));
    }
    let mut root = load_index()?;
    let desktop = clone_content_node(&root)
        .ok_or_else(|| Error::Wallpaper("no current desktop image".into()))?;
    let idle = clone_idle_node(&root).unwrap_or_else(|| desktop.clone());
    enable_per_space_displays(&mut root, desktop, idle, &spaces, &displays);
    save_index(&root)?;
    notify_agent()
}

pub fn set_placement(placement: Placement) -> Result<()> {
    let st = status()?;
    let path = st
        .desktop
        .as_deref()
        .and_then(|u| u.strip_prefix("file://"))
        .map(PathBuf::from)
        .ok_or_else(|| Error::Wallpaper("no current desktop image".into()))?;
    apply_all_spaces(&path, placement.as_str(), false)
}

/// Automatic = Type linked (trapped). Custom restores Desktop+Idle; Idle falls back to desktop.
pub fn set_screen_saver_mode(mode: ScreenSaverMode) -> Result<()> {
    let mut root = load_index()?;
    let node = clone_content_node(&root)
        .ok_or_else(|| Error::Wallpaper("no Desktop/Linked node".into()))?;
    match mode {
        ScreenSaverMode::Automatic => enable_linked(&mut root, node),
        ScreenSaverMode::Custom => {
            let idle = clone_idle_node(&root);
            enable_all_displays(&mut root, node, idle);
        }
    }
    save_index(&root)?;
    notify_agent()
}

/// Restore Desktop + Idle imageFiles (home after Automatic probe).
pub fn apply_desktop_and_idle(desktop: &Path, idle: &Path, scale: &str) -> Result<()> {
    if !desktop.is_file() {
        return Err(Error::Wallpaper(format!(
            "image not found: {}",
            desktop.display()
        )));
    }
    if !idle.is_file() {
        return Err(Error::Wallpaper(format!(
            "image not found: {}",
            idle.display()
        )));
    }
    let d_url = format!("file://{}", desktop.canonicalize()?.display());
    let i_url = format!("file://{}", idle.canonicalize()?.display());
    let placement = Placement::parse(scale);
    let desktop_node = image_node(&d_url, placement)?;
    let idle_node = image_node(&i_url, placement)?;
    let mut root = load_index()?;
    enable_all_displays(&mut root, desktop_node, Some(idle_node));
    save_index(&root)?;
    notify_agent()
}

fn image_prefs_path() -> PathBuf {
    dirs_home().join(
        "Library/Containers/com.apple.wallpaper.extension.image/Data/Library/Preferences/com.apple.wallpaper.extension.image.plist",
    )
}

fn image_cache_dir() -> PathBuf {
    dirs_home().join("Library/Containers/com.apple.wallpaper.extension.image/Data/Library/Caches")
}

/// Settings → Add Photo… → Choose File… catalog write (RSE Import.swift).
pub fn import_photo(src: &Path) -> Result<PathBuf> {
    if !src.is_file() {
        return Err(Error::Wallpaper(format!(
            "image not found: {}",
            src.display()
        )));
    }
    let src = src.canonicalize()?;
    let file_url = format!("file://{}", src.display());
    let prefs_path = image_prefs_path();
    if prefs_path.exists() {
        if let Ok(Value::Dictionary(root)) =
            Value::from_file(&prefs_path).map_err(|e| Error::Plist(e.to_string()))
        {
            if let Some(arr) = root
                .get("ChoiceRequests.ImageFiles")
                .and_then(Value::as_array)
            {
                for item in arr {
                    if let Some(data) = item.as_data() {
                        if let Ok(rec) = decode_nested(data) {
                            let orig = rec
                                .get("originalURL")
                                .and_then(Value::as_dictionary)
                                .and_then(|u| u.get("relative"))
                                .and_then(Value::as_string);
                            let copy = rec
                                .get("copyURL")
                                .and_then(Value::as_dictionary)
                                .and_then(|u| u.get("relative"))
                                .and_then(Value::as_string);
                            if orig == Some(file_url.as_str()) {
                                if let Some(c) = copy.and_then(|u| u.strip_prefix("file://")) {
                                    let p = PathBuf::from(c);
                                    if p.is_file() {
                                        return Ok(p);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let cache = image_cache_dir();
    std::fs::create_dir_all(&cache)?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or("png");
    let copy = cache.join(format!(
        "{:x}-{}.{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        std::process::id(),
        ext
    ));
    std::fs::copy(&src, &copy)?;
    let _ = gallery::preview_png(&copy);
    let copy_url = format!("file://{}", copy.display());

    let mut rec = Dictionary::new();
    rec.insert("dateAdded".into(), now_plist());
    let mut orig = Dictionary::new();
    orig.insert("relative".into(), Value::String(file_url));
    rec.insert("originalURL".into(), Value::Dictionary(orig));
    rec.insert("originalURLBookmarkData".into(), Value::Data(Vec::new()));
    let mut cu = Dictionary::new();
    cu.insert("relative".into(), Value::String(copy_url));
    rec.insert("copyURL".into(), Value::Dictionary(cu));
    let mut buf = Vec::new();
    Value::Dictionary(rec)
        .to_writer_binary(&mut buf)
        .map_err(|e| Error::Plist(e.to_string()))?;

    let mut root = if prefs_path.exists() {
        match Value::from_file(&prefs_path).map_err(|e| Error::Plist(e.to_string()))? {
            Value::Dictionary(d) => d,
            _ => Dictionary::new(),
        }
    } else {
        Dictionary::new()
    };
    let mut files = root
        .get("ChoiceRequests.ImageFiles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    files.push(Value::Data(buf));
    root.insert("ChoiceRequests.ImageFiles".into(), Value::Array(files));
    if let Some(parent) = prefs_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = prefs_path.with_extension("plist.tmp");
    Value::Dictionary(root)
        .to_file_binary(&tmp)
        .map_err(|e| Error::Plist(e.to_string()))?;
    std::fs::rename(&tmp, &prefs_path)?;
    let _ = Command::new("/usr/bin/killall")
        .args(["-u", &std::env::var("USER").unwrap_or_default(), "cfprefsd"])
        .status();
    Ok(copy)
}

pub fn parse_idle_seconds(next: &str) -> i32 {
    match next {
        "never" => 0,
        "1m" => 60,
        "2m" => 120,
        "5m" => 300,
        "10m" => 600,
        "20m" => 1200,
        "30m" => 1800,
        "1h" => 3600,
        "2h" => 7200,
        other => parse_idle_seconds_token(other).unwrap_or(1200),
    }
}

fn parse_idle_seconds_token(next: &str) -> Result<i32> {
    if next == "never" {
        return Ok(0);
    }

    let (amount, multiplier) = if let Some(hours) = next.strip_suffix('h') {
        (hours, 3600)
    } else if let Some(minutes) = next.strip_suffix('m') {
        (minutes, 60)
    } else if let Some(seconds) = next.strip_suffix('s') {
        (seconds, 1)
    } else {
        (next, 1)
    };

    let amount = amount
        .parse::<i32>()
        .map_err(|_| Error::Unsupported("saver-delay"))?;
    if amount < 0 {
        return Err(Error::Unsupported("saver-delay"));
    }
    amount
        .checked_mul(multiplier)
        .ok_or(Error::Unsupported("saver-delay"))
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "all-spaces" => match next {
            "on" => set_show_on_all_spaces(true),
            "off" => set_show_on_all_spaces(false),
            _ => Err(Error::Unsupported("all-spaces expects on/off")),
        },
        "placement" => match next {
            "fill" | "crop" => set_placement(Placement::Crop),
            "fit" => set_placement(Placement::Fit),
            "stretch" => set_placement(Placement::Stretch),
            "center" => set_placement(Placement::Center),
            _ => Err(Error::Unsupported("placement")),
        },
        "saver-delay" => set_screen_saver_idle_seconds(parse_idle_seconds_token(next)?),
        "saver-mode" | "use-screen-saver" => match next {
            "automatic" => set_screen_saver_mode(ScreenSaverMode::Automatic),
            "custom" => set_screen_saver_mode(ScreenSaverMode::Custom),
            _ => Err(Error::Unsupported("saver-mode")),
        },
        "clock-large" => set_large_clock(next),
        "clock-font" => {
            let weight = clock_appearance().weight;
            set_clock_appearance(next, weight)
        }
        "clock-weight" => {
            let font = clock_appearance().font;
            let weight = next
                .parse::<i32>()
                .map_err(|_| Error::Unsupported("clock-weight"))?;
            if !(0..=1000).contains(&weight) {
                return Err(Error::Unsupported("clock-weight"));
            }
            set_clock_appearance(&font, weight)
        }
        "desktop" | "idle" | "import-photo" => apply_picked_image(key, Path::new(next)),
        "selection" | "gallery" => apply_selection(next),
        "color" => apply_selection(&gallery::color_token(next)),
        "custom-color" => apply_custom_color(next),
        "dynamic-style" => set_dynamic_style(next),
        "shuffle-interval" => gallery::set_shuffle_interval(next),
        "shuffle-randomly" => gallery::set_shuffle_randomly(next),
        "gradient" => gallery::set_gradient(next),
        "lock-screen-settings" => {
            if next != "run" {
                return Err(Error::Unsupported("lock-screen-settings expects run"));
            }
            open_lock_screen_settings()
        }
        _ => Err(Error::Unsupported("wallpaper field")),
    }
}

/// Screen Saver warning CTA → Lock Screen pane (same URL Settings opens).
fn open_lock_screen_settings() -> Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.Lock-Screen-Settings.extension")
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Unsupported("could not open Lock Screen Settings"))
    }
}

/// Settings → Add Photo… / Choose File… then apply as Desktop or Idle.
fn apply_picked_image(key: &str, src: &Path) -> Result<()> {
    let imported = import_photo(src)?;
    if key == "import-photo" {
        return Ok(());
    }
    let snap = status()?;
    let scale = snap.placement.as_str();
    let imported_s = imported.to_string_lossy().into_owned();
    match key {
        "desktop" => match existing_image_path(snap.idle.as_deref()) {
            Some(idle) => apply_images(&imported_s, &idle, scale),
            None => apply_all_spaces(&imported, scale, true),
        },
        "idle" => match existing_image_path(snap.desktop.as_deref()) {
            Some(desktop) => apply_images(&desktop, &imported_s, scale),
            None => apply_all_spaces(&imported, scale, true),
        },
        _ => Ok(()),
    }
}

fn existing_image_path(url: Option<&str>) -> Option<String> {
    let path = strip_file_url(url?);
    Path::new(&path).is_file().then_some(path)
}

/// Apply desktop + idle image paths (file URLs or absolute paths) with placement.
pub fn apply_images(desktop: &str, idle: &str, scale: &str) -> Result<()> {
    let desk = strip_file_url(desktop);
    let idle_p = strip_file_url(idle);
    apply_desktop_and_idle(Path::new(&desk), Path::new(&idle_p), scale)
}

fn strip_file_url(s: &str) -> String {
    s.strip_prefix("file://").unwrap_or(s).to_string()
}

#[cfg(test)]
mod clock_parse_tests {
    use super::{parse_clock_font, LargeClock};

    #[test]
    fn large_clock_parse_matches_settings_labels() {
        assert_eq!(
            LargeClock::parse("On Screen Saver and Lock Screen"),
            LargeClock::ScreenSaverAndLock
        );
        assert_eq!(LargeClock::parse("on-lock-screen"), LargeClock::LockScreen);
        assert_eq!(LargeClock::parse("Never"), LargeClock::Never);
        assert_eq!(LargeClock::LockScreen.as_str(), "on-lock-screen");
    }

    #[test]
    fn clock_fonts_are_the_six_tiles() {
        assert_eq!(parse_clock_font("soft").unwrap(), "soft");
        assert_eq!(parse_clock_font("NewYork").unwrap(), "newYork");
        assert!(parse_clock_font("comic-sans").is_err());
    }

    #[test]
    fn color_shuffle_options_roundtrip_in_eov() {
        let data = super::encode_options_full(
            super::Placement::Crop,
            Some(("thirtyMinutes", true, false)),
        )
        .expect("eov");
        let bytes = data.as_data().expect("data");
        let eov = super::decode_nested(bytes).expect("decode");
        let values = eov
            .get("values")
            .and_then(plist::Value::as_dictionary)
            .expect("values");
        let freq = values
            .get("shuffleFrequency")
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("picker"))
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("_0"))
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("id"))
            .and_then(plist::Value::as_string);
        assert_eq!(freq, Some("thirtyMinutes"));
        let randomly = values
            .get("shuffleRandomly")
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("toggle"))
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("_0"))
            .and_then(plist::Value::as_boolean);
        assert_eq!(randomly, Some(true));
        let gradient = values
            .get("shouldGenerateGradient")
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("toggle"))
            .and_then(plist::Value::as_dictionary)
            .and_then(|d| d.get("_0"))
            .and_then(plist::Value::as_boolean);
        assert_eq!(gradient, Some(false));
    }
}
