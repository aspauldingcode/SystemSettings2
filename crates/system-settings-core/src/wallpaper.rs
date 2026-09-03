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

const PROVIDER_IMAGE: &str = "com.apple.wallpaper.choice.image";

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockAppearance {
    pub font: String,
    pub weight: i32,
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
}

fn index_path() -> PathBuf {
    dirs_home().join("Library/Application Support/com.apple.wallpaper/Store/Index.plist")
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn load_index() -> Result<Dictionary> {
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

fn save_index(root: &Dictionary) -> Result<()> {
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

fn decode_nested(data: &[u8]) -> Result<Dictionary> {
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
    let node = all.and_then(content_node);
    Ok(WallpaperStatus {
        show_on_all_spaces: has_content && empty_spaces,
        desktop: node.and_then(image_url_from_desktop),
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
    })
}

/// `/Library/Preferences/com.apple.loginwindow` — read-only (writes authenticate).
pub fn clock_appearance() -> ClockAppearance {
    let path = Path::new("/Library/Preferences/com.apple.loginwindow.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(path) else {
        return ClockAppearance {
            font: String::new(),
            weight: 0,
        };
    };
    ClockAppearance {
        font: root
            .get("ClockFontIdentifier")
            .and_then(Value::as_string)
            .unwrap_or_default()
            .to_string(),
        weight: root
            .get("ClockFontWeight")
            .and_then(Value::as_signed_integer)
            .unwrap_or(0) as i32,
    }
}

/// `_showLargeClock` is not in user defaults. Font writes need auth.
pub fn set_clock_appearance(_font: &str, _weight: i32) -> Result<()> {
    Err(Error::Unsupported(
        "Clock Appearance writes authenticate via loginwindow — Lock Screen wave 5",
    ))
}

pub fn set_large_clock(_choice: &str) -> Result<()> {
    Err(Error::Unsupported(
        "_showLargeClock store not in user defaults; use Settings (auth)",
    ))
}

/// Settings writes this via `ScreenSaverDefaults.setDelay:` into ByHost `com.apple.screensaver`.
pub fn screen_saver_idle_seconds() -> Result<i32> {
    Ok(prefs::get_i32_app_current_host(SCREENSAVER_APP, SCREENSAVER_IDLE_TIME)?.unwrap_or(0))
}

pub fn set_screen_saver_idle_seconds(seconds: i32) -> Result<()> {
    prefs::set_i32_app_current_host(SCREENSAVER_APP, SCREENSAVER_IDLE_TIME, seconds)?;
    notify::post(notify::SCREENSAVER)
}

fn now_plist() -> Value {
    Value::Date(plist::Date::from(SystemTime::now()))
}

fn encode_configuration(file_url: &str) -> Result<Value> {
    let mut url = Dictionary::new();
    url.insert("relative".into(), Value::String(file_url.to_string()));
    let mut obj = Dictionary::new();
    obj.insert("type".into(), Value::String("imageFile".into()));
    obj.insert("url".into(), Value::Dictionary(url));
    let mut buf = Vec::new();
    Value::Dictionary(obj)
        .to_writer_binary(&mut buf)
        .map_err(|e| Error::Plist(e.to_string()))?;
    Ok(Value::Data(buf))
}

fn encode_options(placement: Placement) -> Result<Value> {
    let mut id = Dictionary::new();
    id.insert("id".into(), Value::String(placement.picker_id().into()));
    let mut picker0 = Dictionary::new();
    picker0.insert("_0".into(), Value::Dictionary(id));
    let mut picker = Dictionary::new();
    picker.insert("picker".into(), Value::Dictionary(picker0));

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
    let mut root = Dictionary::new();
    root.insert("values".into(), Value::Dictionary(values));
    let mut buf = Vec::new();
    Value::Dictionary(root)
        .to_writer_binary(&mut buf)
        .map_err(|e| Error::Plist(e.to_string()))?;
    Ok(Value::Data(buf))
}

fn image_node(file_url: &str, placement: Placement) -> Result<Dictionary> {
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

fn enable_all_displays(root: &mut Dictionary, desktop: Dictionary, idle: Option<Dictionary>) {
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

fn clone_content_node(root: &Dictionary) -> Option<Dictionary> {
    let all = all_spaces(root)?;
    content_node(all).cloned()
}

fn clone_idle_node(root: &Dictionary) -> Option<Dictionary> {
    all_spaces(root)?
        .get("Idle")
        .and_then(Value::as_dictionary)
        .cloned()
}

fn notify_agent() -> Result<()> {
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
    if !on {
        return Err(Error::Unsupported(
            "Show on all Spaces OFF needs WallpaperAgent.snapshotAllSpaces — use Settings",
        ));
    }
    let st = status()?;
    let path = st
        .desktop
        .as_deref()
        .and_then(|u| u.strip_prefix("file://"))
        .map(PathBuf::from)
        .ok_or_else(|| Error::Wallpaper("no current desktop image".into()))?;
    apply_all_spaces(&path, st.placement.as_str(), false)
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
        other => {
            if let Some(h) = other.strip_suffix('h') {
                h.parse::<i32>().map(|n| n * 3600).unwrap_or(1200)
            } else if let Some(m) = other.strip_suffix('m') {
                m.parse::<i32>().map(|n| n * 60).unwrap_or(1200)
            } else {
                other.parse().unwrap_or(1200)
            }
        }
    }
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "all-spaces" => set_show_on_all_spaces(next == "on"),
        "placement" => set_placement(Placement::parse(next)),
        "saver-delay" => set_screen_saver_idle_seconds(parse_idle_seconds(next)),
        "saver-mode" | "use-screen-saver" => set_screen_saver_mode(ScreenSaverMode::parse(next)),
        "clock-large" | "clock-font" => set_large_clock(next),
        _ => Err(Error::Unsupported("wallpaper field")),
    }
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
