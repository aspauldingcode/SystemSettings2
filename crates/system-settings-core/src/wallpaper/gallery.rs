//! Built-in Wallpaper gallery: sections, previews, download, apply.
//! Catalog is assembled from Desktop Pictures, aerials `entries.json`, and Solid Colors.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use plist::{Dictionary, Value};
use serde_json::Value as Json;

use super::{
    choice_node, choice_node_with_options, clone_idle_node, decode_nested, dirs_home,
    enable_all_displays, encode_bplist, encode_typed_file, load_index, notify_agent, save_index,
    Placement, PROVIDER_COLOR, PROVIDER_DYNAMIC, PROVIDER_IMAGE, PROVIDER_MACINTOSH,
    PROVIDER_MONTEREY, PROVIDER_SEQUOIA, PROVIDER_SONOMA, PROVIDER_VENTURA,
};
use crate::{Error, Result};

const DESKTOP_PICTURES: &str = "/System/Library/Desktop Pictures";
const SOLID_COLORS: &str = "/System/Library/Desktop Pictures/Solid Colors";
const AERIAL_LANDSCAPE: &str = "A33A55D9-EDEA-4596-A850-6C10B54FBBB5";
const AERIAL_CITIES: &str = "5EF41171-4862-4F93-800C-AD86CE5E6891";
const AERIAL_UNDERWATER: &str = "8BE8B524-6EAE-43F5-A3E8-01DCFA1BCD4B";
const AERIAL_EARTH: &str = "55B7C95D-CEAF-4FD8-ADEF-F5BC657D8F6D";
const AERIAL_MAC: &str = "8048287A-39E6-4093-87EC-B0DCE7CB4A29";
const MOBILEASSET_XML: &str =
    "/System/Library/AssetsV2/com_apple_MobileAsset_DesktopPicture/com_apple_MobileAsset_DesktopPicture.xml";
const CURL_CONNECT_TIMEOUT_SECONDS: &str = "20";
const CURL_METADATA_TIMEOUT_SECONDS: &str = "30";
const CURL_REQUEST_TIMEOUT_SECONDS: &str = "1800";
const CURL_REQUEST_TIMEOUT: Duration = Duration::from_secs(1800);

/// Live progress while `apply_selection` downloads remote gallery tiles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionProgress {
    pub active: bool,
    pub id: String,
    /// `downloading` | `unpacking` | `applying` | `done` | `error`
    pub phase: String,
    pub percent: u8,
    pub detail: String,
}

fn selection_progress_mutex() -> &'static Mutex<SelectionProgress> {
    static PROGRESS: OnceLock<Mutex<SelectionProgress>> = OnceLock::new();
    PROGRESS.get_or_init(|| Mutex::new(SelectionProgress::default()))
}

pub fn selection_progress() -> SelectionProgress {
    selection_progress_mutex()
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

pub fn selection_in_progress() -> bool {
    selection_progress().active
}

fn progress_start(id: &str, needs_download: bool) {
    if let Ok(mut guard) = selection_progress_mutex().lock() {
        *guard = SelectionProgress {
            active: true,
            id: id.to_string(),
            phase: if needs_download {
                "downloading".into()
            } else {
                "applying".into()
            },
            percent: if needs_download { 0 } else { 80 },
            detail: String::new(),
        };
    }
}

fn progress_phase(phase: &str, percent: u8) {
    if let Ok(mut guard) = selection_progress_mutex().lock() {
        if guard.active {
            guard.phase = phase.to_string();
            guard.percent = percent.min(100);
        }
    }
}

fn progress_finish(result: &Result<()>) {
    if let Ok(mut guard) = selection_progress_mutex().lock() {
        match result {
            Ok(()) => {
                guard.phase = "done".into();
                guard.percent = 100;
                guard.active = false;
                guard.detail.clear();
            }
            Err(error) => {
                guard.phase = "error".into();
                guard.active = false;
                guard.detail = error.to_string();
            }
        }
    }
}

fn gallery_item_needs_download(id: &str) -> bool {
    find_item(id)
        .map(|item| !item.downloaded)
        .unwrap_or(false)
}

fn head_content_length(url: &str) -> u64 {
    let Ok(output) = Command::new("/usr/bin/curl")
        .args([
            "-fsSIL",
            "--connect-timeout",
            CURL_CONNECT_TIMEOUT_SECONDS,
            "--max-time",
            CURL_METADATA_TIMEOUT_SECONDS,
            url,
        ])
        .output()
    else {
        return 0;
    };
    if !output.status.success() {
        return 0;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let rest = line
            .strip_prefix("Content-Length:")
            .or_else(|| line.strip_prefix("content-length:"));
        if let Some(rest) = rest {
            if let Ok(bytes) = rest.trim().parse::<u64>() {
                return bytes;
            }
        }
    }
    0
}

fn wait_curl_download(
    child: &mut Child,
    partial: &Path,
    total_bytes: u64,
    start_pct: u8,
    end_pct: u8,
) -> Result<()> {
    let span = (end_pct.saturating_sub(start_pct)) as u64;
    let deadline = Instant::now() + CURL_REQUEST_TIMEOUT;
    loop {
        if Instant::now() >= deadline {
            return Err(Error::Wallpaper(
                "download timed out after 1800 seconds".into(),
            ));
        }
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => {
                let done = partial.metadata().map(|meta| meta.len()).unwrap_or(0);
                let pct = if total_bytes > 0 {
                    start_pct as u64 + (done.saturating_mul(span) / total_bytes)
                } else {
                    start_pct as u64
                };
                progress_phase("downloading", pct.min(end_pct as u64) as u8);
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(error) => {
                return Err(Error::Wallpaper(format!("download status failed: {error}")));
            }
        }
    }
}

fn curl_to_path(url: &str, dest: &Path, start_pct: u8, end_pct: u8) -> Result<()> {
    let partial = dest.with_extension(
        dest.extension()
            .map(|ext| format!("{}.part", ext.to_string_lossy()))
            .unwrap_or_else(|| "part".into()),
    );
    let _ = std::fs::remove_file(&partial);
    let total = head_content_length(url);
    progress_phase("downloading", start_pct);
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-fsSL",
            "--retry",
            "2",
            "--connect-timeout",
            CURL_CONNECT_TIMEOUT_SECONDS,
            "--max-time",
            CURL_REQUEST_TIMEOUT_SECONDS,
            "-o",
            partial.to_str().unwrap_or(""),
            url,
        ])
        .spawn()
        .map_err(|e| Error::Wallpaper(e.to_string()))?;
    if let Err(error) = wait_curl_download(&mut child, &partial, total, start_pct, end_pct) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    let status = child.wait().map_err(|e| Error::Wallpaper(e.to_string()))?;
    if !status.success() || !partial.is_file() {
        let _ = std::fs::remove_file(&partial);
        return Err(Error::Wallpaper(format!("download failed for {url}")));
    }
    if dest.is_file() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&partial, dest).map_err(|e| Error::Wallpaper(e.to_string()))?;
    progress_phase("downloading", end_pct);
    Ok(())
}

/// Settings → Colors presets (loctable + Solid Colors PNGs). RGB 0–255.
pub const COLOR_PRESETS: &[(&str, &str, u8, u8, u8)] = &[
    ("black", "Black", 0, 0, 0),
    ("blue-violet", "Blue Violet", 104, 103, 175),
    ("cyan", "Cyan", 20, 175, 208),
    ("dusty-rose", "Dusty Rose", 225, 110, 121),
    ("electric-blue", "Electric Blue", 65, 84, 214),
    ("gold", "Gold", 242, 222, 201),
    ("gold-2", "Gold 2", 253, 219, 202),
    ("ocher", "Ocher", 212, 166, 86),
    ("plum", "Plum", 205, 75, 147),
    ("red-orange", "Red Orange", 234, 62, 36),
    ("rose-gold", "Rose Gold", 246, 211, 206),
    ("silver", "Silver", 227, 228, 229),
    ("soft-pink", "Soft Pink", 252, 221, 229),
    ("space-gray", "Space Gray", 190, 191, 196),
    ("space-gray-pro", "Space Gray Pro", 122, 123, 128),
    ("stone", "Stone", 84, 85, 84),
    ("teal", "Teal", 0, 121, 115),
    ("turquoise-green", "Turquoise Green", 106, 196, 162),
    ("yellow", "Yellow", 253, 184, 19),
];

/// Dynamic Wallpapers appearance / time-of-day style.
pub const DYNAMIC_STYLES: &[&str] = &["automatic", "light", "dark"];

/// Settings → Colors shuffle interval. Public token → `WallpaperTypes.ShuffleFrequency`.
pub const SHUFFLE_INTERVALS: &[(&str, &str)] = &[
    ("every-5-seconds", "fiveSeconds"),
    ("every-1-minute", "oneMinute"),
    ("every-5-minutes", "fiveMinutes"),
    ("every-15-minutes", "fifteenMinutes"),
    ("every-30-minutes", "thirtyMinutes"),
    ("every-1-hour", "oneHour"),
    ("every-1-day", "oneDay"),
    ("on-login", "onLogin"),
    ("on-wakeup", "onWakeup"),
];

pub const SHUFFLE_INTERVAL_TOKENS: &[&str] = &[
    "every-5-seconds",
    "every-1-minute",
    "every-5-minutes",
    "every-15-minutes",
    "every-30-minutes",
    "every-1-hour",
    "every-1-day",
    "on-login",
    "on-wakeup",
];

/// Colors tile extras. Absent (`—`) unless selection is `color:shuffle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorShuffle {
    pub interval: String,
    pub randomly: String,
    pub gradient: String,
}

impl ColorShuffle {
    pub fn absent() -> Self {
        Self {
            interval: "—".into(),
            randomly: "—".into(),
            gradient: "—".into(),
        }
    }

    pub fn defaults() -> Self {
        Self {
            interval: "every-30-minutes".into(),
            randomly: "on".into(),
            gradient: "off".into(),
        }
    }

    fn store_frequency(&self) -> &'static str {
        shuffle_store_id(&self.interval).unwrap_or("thirtyMinutes")
    }

    fn randomly_on(&self) -> bool {
        self.randomly == "on"
    }

    fn gradient_on(&self) -> bool {
        self.gradient == "on"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GalleryKind {
    Dynamic,
    Photo,
    Aerial,
    Picture,
    Color,
    ShuffleAerials,
}

#[derive(Clone, Debug)]
pub struct GalleryItem {
    pub id: String,
    pub label: String,
    pub section: String,
    pub kind: GalleryKind,
    pub preview_path: String,
    pub downloaded: bool,
}

#[derive(Clone, Debug)]
pub struct GallerySection {
    pub id: String,
    pub label: String,
    pub items: Vec<GalleryItem>,
}

struct AerialAsset {
    id: String,
    label: String,
    category: String,
    preview_url: String,
    video_url: String,
    top_level: bool,
}

pub fn color_token(raw: &str) -> String {
    let t = raw.trim().to_ascii_lowercase();
    if t.starts_with("custom:") || t.starts_with('#') {
        return format!("color:{}", normalize_hex(&t).unwrap_or_else(|| t.trim_start_matches("color:").into()));
    }
    if let Some(rest) = t.strip_prefix("color:") {
        return format!("color:{rest}");
    }
    format!("color:{t}")
}

pub fn apply_custom_color(raw: &str) -> Result<()> {
    apply_selection(&color_token(raw))
}

pub fn parse_shuffle_interval(raw: &str) -> Option<&'static str> {
    let t = raw.trim();
    if t.is_empty() || t == "—" {
        return None;
    }
    let compact = t
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    for (token, store) in SHUFFLE_INTERVALS {
        let token_c = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>();
        let store_c = store.to_ascii_lowercase();
        if compact == token_c || compact == store_c {
            return Some(*token);
        }
    }
    match compact.as_str() {
        "every5seconds" | "5s" | "5sec" | "5secs" => Some("every-5-seconds"),
        "everyminute" | "everyminutes" | "1m" | "1min" => Some("every-1-minute"),
        "every5minutes" | "5m" | "5min" => Some("every-5-minutes"),
        "every15minutes" | "15m" | "15min" => Some("every-15-minutes"),
        "every30minutes" | "30m" | "30min" => Some("every-30-minutes"),
        "everyhour" | "every1hour" | "1h" | "1hr" => Some("every-1-hour"),
        "everyday" | "every1day" | "1d" => Some("every-1-day"),
        "login" | "onlogin" => Some("on-login"),
        "wakeup" | "wake" | "onwake" | "onwakeup" => Some("on-wakeup"),
        _ => None,
    }
}

pub fn color_shuffle_from_index(root: &Dictionary, selection: &str) -> ColorShuffle {
    if selection != "color:shuffle" {
        return ColorShuffle::absent();
    }
    let mut out = load_shuffle_cache();
    if let Some(token) = first_content(root)
        .and_then(|c| c.get("ShuffleFrequency"))
        .and_then(Value::as_string)
        .and_then(parse_shuffle_interval)
    {
        out.interval = token.into();
    }
    if let Some(eov) = first_encoded_values(root) {
        if let Some(token) = eov_picker_id(&eov, "shuffleFrequency").and_then(parse_shuffle_interval)
        {
            out.interval = token.into();
        }
        if let Some(on) = eov_toggle(&eov, "shuffleRandomly") {
            out.randomly = if on { "on" } else { "off" }.into();
        }
        if let Some(on) = eov_toggle(&eov, "shouldGenerateGradient") {
            out.gradient = if on { "on" } else { "off" }.into();
        }
    }
    out
}

pub fn set_shuffle_interval(raw: &str) -> Result<()> {
    let token = SHUFFLE_INTERVAL_TOKENS
        .iter()
        .copied()
        .find(|token| *token == raw)
        .ok_or(Error::Unsupported("shuffle-interval"))?;
    let mut shuffle = load_effective_shuffle()?;
    shuffle.interval = token.into();
    apply_color_shuffle(&shuffle)
}

pub fn set_shuffle_randomly(raw: &str) -> Result<()> {
    let mut shuffle = load_effective_shuffle()?;
    shuffle.randomly = parse_on_off(raw)?;
    apply_color_shuffle(&shuffle)
}

pub fn set_gradient(raw: &str) -> Result<()> {
    let mut shuffle = load_effective_shuffle()?;
    shuffle.gradient = parse_on_off(raw)?;
    apply_color_shuffle(&shuffle)
}

fn shuffle_store_id(token: &str) -> Option<&'static str> {
    SHUFFLE_INTERVALS
        .iter()
        .find(|(pub_tok, _)| *pub_tok == token)
        .map(|(_, store)| *store)
}

fn parse_on_off(raw: &str) -> Result<String> {
    match raw {
        "on" => Ok("on".into()),
        "off" => Ok("off".into()),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn load_effective_shuffle() -> Result<ColorShuffle> {
    let root = load_index()?;
    let selection = selection_from_index(&root);
    if selection == "color:shuffle" {
        let live = color_shuffle_from_index(&root, &selection);
        if live.interval == "—" {
            Ok(load_shuffle_cache())
        } else {
            Ok(live)
        }
    } else {
        Ok(load_shuffle_cache())
    }
}

fn apply_color_shuffle(shuffle: &ColorShuffle) -> Result<()> {
    save_shuffle_cache(shuffle);
    commit_desktop(color_node_typed("shuffle", None, Some(shuffle))?, true)
}

fn load_shuffle_cache() -> ColorShuffle {
    let Ok(text) = std::fs::read_to_string(cache_dir().join("color-shuffle")) else {
        return ColorShuffle::defaults();
    };
    let mut lines = text.lines();
    let interval = lines
        .next()
        .and_then(parse_shuffle_interval)
        .unwrap_or("every-30-minutes");
    let randomly = match parse_on_off(lines.next().unwrap_or("on")) {
        Ok(v) => v,
        Err(_) => "on".into(),
    };
    let gradient = match parse_on_off(lines.next().unwrap_or("off")) {
        Ok(v) => v,
        Err(_) => "off".into(),
    };
    ColorShuffle {
        interval: interval.into(),
        randomly,
        gradient,
    }
}

fn save_shuffle_cache(shuffle: &ColorShuffle) {
    let _ = std::fs::create_dir_all(cache_dir());
    let _ = std::fs::write(
        cache_dir().join("color-shuffle"),
        format!(
            "{}\n{}\n{}\n",
            shuffle.interval, shuffle.randomly, shuffle.gradient
        ),
    );
}

fn first_content(root: &Dictionary) -> Option<&Dictionary> {
    let all = root.get("AllSpacesAndDisplays")?.as_dictionary()?;
    let node = all
        .get("Desktop")
        .and_then(Value::as_dictionary)
        .or_else(|| all.get("Linked").and_then(Value::as_dictionary))?;
    node.get("Content")?.as_dictionary()
}

fn first_encoded_values(root: &Dictionary) -> Option<Dictionary> {
    let data = first_content(root)?
        .get("EncodedOptionValues")?
        .as_data()?;
    decode_nested(data).ok()
}

fn eov_values(eov: &Dictionary) -> Option<&Dictionary> {
    eov.get("values").and_then(Value::as_dictionary)
}

fn eov_picker_id<'a>(eov: &'a Dictionary, key: &str) -> Option<&'a str> {
    eov_values(eov)?
        .get(key)?
        .as_dictionary()?
        .get("picker")?
        .as_dictionary()?
        .get("_0")?
        .as_dictionary()?
        .get("id")?
        .as_string()
}

fn eov_toggle(eov: &Dictionary, key: &str) -> Option<bool> {
    let inner = eov_values(eov)?
        .get(key)?
        .as_dictionary()?
        .get("toggle")?
        .as_dictionary()?
        .get("_0")?;
    match inner {
        Value::Boolean(b) => Some(*b),
        Value::Integer(n) => Some(n.as_signed()? != 0),
        Value::Dictionary(d) => d.get("value").and_then(Value::as_boolean),
        _ => None,
    }
}

pub fn set_dynamic_style(raw: &str) -> Result<()> {
    let style = DYNAMIC_STYLES
        .iter()
        .copied()
        .find(|style| *style == raw)
        .ok_or(Error::Unsupported("dynamic-style"))?;
    std::fs::create_dir_all(cache_dir())?;
    std::fs::write(cache_dir().join("dynamic-style"), style)?;
    let st = super::status()?;
    if st.selection.starts_with("dynamic:") {
        apply_selection(&st.selection)
    } else {
        Ok(())
    }
}

pub fn dynamic_style_from_index(root: &Dictionary) -> String {
    if let Some(cfg) = first_choice_config(root) {
        if let Some(s) = cfg
            .get("appearance")
            .and_then(Value::as_string)
            .or_else(|| cfg.get("dynamicStyle").and_then(Value::as_string))
        {
            return parse_dynamic_style(s).into();
        }
    }
    stored_dynamic_style()
}

pub fn selection_from_index(root: &Dictionary) -> String {
    let Some((provider, cfg)) = first_choice(root) else {
        return "—".into();
    };
    if provider == PROVIDER_COLOR {
        let kind = cfg
            .get("type")
            .and_then(Value::as_string)
            .unwrap_or("color");
        if kind == "shuffle" {
            return "color:shuffle".into();
        }
        if let Some(name) = cfg.get("name").and_then(Value::as_string) {
            if let Some((id, _, _, _, _)) = COLOR_PRESETS
                .iter()
                .find(|(_, label, _, _, _)| label.eq_ignore_ascii_case(name))
            {
                return format!("color:{id}");
            }
        }
        if let Some((r, g, b)) = rgb_from_config(&cfg) {
            if let Some((id, _, _, _, _)) = COLOR_PRESETS.iter().find(|(_, _, pr, pg, pb)| {
                color_close(*pr, *pg, *pb, r, g, b)
            }) {
                return format!("color:{id}");
            }
            return format!("color:#{r:02x}{g:02x}{b:02x}");
        }
        return "color:custom".into();
    }
    if let Some(url) = cfg
        .get("url")
        .and_then(Value::as_dictionary)
        .and_then(|u| u.get("relative"))
        .and_then(Value::as_string)
    {
        let path = url.strip_prefix("file://").unwrap_or(url);
        if let Some(id) = id_for_picture_path(path) {
            return id;
        }
        if path.contains("aerials/thumbnails/") || path.contains("aerials/videos/") {
            if let Some(stem) = Path::new(path).file_stem().and_then(|s| s.to_str()) {
                return format!("aerial:{stem}");
            }
        }
        return format!("picture:{}", Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("custom"));
    }
    if let Some(asset) = cfg
        .get("assetID")
        .and_then(Value::as_string)
        .or_else(|| cfg.get("id").and_then(Value::as_string))
    {
        return format!("aerial:{asset}");
    }
    if provider == PROVIDER_SEQUOIA {
        return "dynamic:sequoia".into();
    }
    if provider == PROVIDER_SONOMA {
        return "dynamic:sonoma".into();
    }
    if provider == PROVIDER_MACINTOSH {
        return "dynamic:macintosh".into();
    }
    if provider == PROVIDER_VENTURA {
        return "dynamic:ventura".into();
    }
    if provider == PROVIDER_MONTEREY {
        return "dynamic:monterey".into();
    }
    if provider == PROVIDER_DYNAMIC {
        if let Some(name) = cfg.get("name").and_then(Value::as_string) {
            return format!("dynamic:{}", kebab(name));
        }
        if let Some(url) = cfg
            .get("url")
            .and_then(Value::as_dictionary)
            .and_then(|u| u.get("relative"))
            .and_then(Value::as_string)
        {
            if let Some(id) = id_for_picture_path(url) {
                return id;
            }
        }
        return "dynamic:catalina".into();
    }
    "—".into()
}

pub fn preview_for_status(selection: &str, desktop: Option<&str>) -> Option<String> {
    if let Some(url) = desktop {
        let path = url.strip_prefix("file://").unwrap_or(url);
        if let Ok(p) = preview_png(Path::new(path)) {
            return Some(p);
        }
    }
    if let Some(hex) = selection.strip_prefix("color:") {
        if let Some((r, g, b)) = parse_rgb(hex) {
            return Some(color_preview_path(r, g, b));
        }
        if hex == "shuffle" || hex == "random" || hex == "custom" {
            return Some(color_preview_path(190, 191, 196));
        }
    }
    None
}

/// Longest edge for Slint tiles / hero. Full-res photos stay on disk for apply.
const PREVIEW_EDGE: u32 = 512;

pub fn preview_png(src: &Path) -> Result<String> {
    if !src.is_file() {
        return Err(Error::Wallpaper(format!("preview missing: {}", src.display())));
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg")
        && raster_max_edge(src).is_some_and(|edge| edge <= PREVIEW_EDGE)
    {
        return Ok(src.to_string_lossy().into_owned());
    }
    let mtime = src
        .metadata()
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = cache_dir().join(format!(
        "{:x}-{mtime}.jpg",
        simple_hash(&src.to_string_lossy())
    ));
    if dest.is_file() {
        return Ok(dest.to_string_lossy().into_owned());
    }
    std::fs::create_dir_all(cache_dir())?;
    let status = Command::new("/usr/bin/sips")
        .args([
            "-s",
            "format",
            "jpeg",
            "-Z",
            "512",
            src.to_str().unwrap_or(""),
            "--out",
            dest.to_str().unwrap_or(""),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    if status.success() && dest.is_file() {
        return Ok(dest.to_string_lossy().into_owned());
    }
    Err(Error::Wallpaper(format!(
        "could not rasterize {}",
        src.display()
    )))
}

fn raster_max_edge(src: &Path) -> Option<u32> {
    use std::io::Read;
    let mut file = std::fs::File::open(src).ok()?;
    let mut buf = [0u8; 65_536];
    let n = file.read(&mut buf).ok()?;
    let bytes = &buf[..n];
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some(w.max(h));
    }
    if bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xff {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if marker == 0xd8 || marker == 0xd9 || (0xd0..=0xd7).contains(&marker) {
                i += 2;
                continue;
            }
            let len = u16::from_be_bytes(bytes[i + 2..i + 4].try_into().ok()?) as usize;
            if matches!(marker, 0xc0 | 0xc1 | 0xc2) && i + 9 < bytes.len() {
                let h = u16::from_be_bytes(bytes[i + 5..i + 7].try_into().ok()?) as u32;
                let w = u16::from_be_bytes(bytes[i + 7..i + 9].try_into().ok()?) as u32;
                return Some(w.max(h));
            }
            i = i.saturating_add(2).saturating_add(len);
        }
    }
    None
}

pub fn gallery() -> Result<Vec<GallerySection>> {
    let aerials = load_aerials();
    let mut sections = Vec::new();
    sections.push(section(
        "dynamic-wallpapers",
        "Dynamic Wallpapers",
        dynamic_items(),
    ));
    sections.push(section("your-photos", "Your Photos", photo_items()));
    sections.push(section(
        "landscape",
        "Landscape",
        aerial_items(&aerials, AERIAL_LANDSCAPE),
    ));
    sections.push(section(
        "cityscape",
        "Cityscape",
        aerial_items(&aerials, AERIAL_CITIES),
    ));
    sections.push(section(
        "underwater",
        "Underwater",
        aerial_items(&aerials, AERIAL_UNDERWATER),
    ));
    sections.push(section("earth", "Earth", aerial_items(&aerials, AERIAL_EARTH)));
    sections.push(section("mac", "Mac", mac_items(&aerials)));
    sections.push(section(
        "shuffle-aerials",
        "Shuffle Aerials",
        shuffle_aerial_items(),
    ));
    sections.push(section("pictures", "Pictures", picture_items()));
    sections.push(section("colors", "Colors", color_items()));
    Ok(sections)
}

pub fn apply_selection(id: &str) -> Result<()> {
    let id = id.trim();
    if id.is_empty() || id == "—" {
        return Err(Error::Unsupported("wallpaper selection"));
    }
    let needs_download = gallery_item_needs_download(id);
    progress_start(id, needs_download);
    let result = apply_selection_inner(id);
    if needs_download || result.is_err() {
        progress_finish(&result);
    } else if let Ok(mut guard) = selection_progress_mutex().lock() {
        if guard.active && guard.id == id {
            guard.active = false;
            guard.phase.clear();
            guard.percent = 0;
        }
    }
    result
}

fn apply_selection_inner(id: &str) -> Result<()> {
    if let Some(color) = id.strip_prefix("color:") {
        return apply_color(color);
    }
    if let Some(dyn_id) = id.strip_prefix("dynamic:") {
        return apply_dynamic(dyn_id);
    }
    if let Some(asset) = id.strip_prefix("aerial:") {
        return apply_aerial(asset);
    }
    if let Some(name) = id.strip_prefix("picture:") {
        return apply_picture(name);
    }
    if let Some(path) = id.strip_prefix("photo:") {
        return apply_local_image(Path::new(path));
    }
    if let Some(kind) = id.strip_prefix("shuffle:") {
        return apply_aerial_shuffle(kind);
    }
    if Path::new(id).is_file() {
        return apply_local_image(Path::new(id));
    }
    if let Some(item) = find_item(id) {
        return apply_selection_inner(&item.id);
    }
    Err(Error::Unsupported("wallpaper selection"))
}

fn apply_color(token: &str) -> Result<()> {
    let token = token.trim().to_ascii_lowercase();
    if token == "shuffle" || token == "colors" {
        return apply_color_shuffle(&load_shuffle_cache());
    }
    if token == "random" {
        return apply_random_per_space();
    }
    if token == "custom" {
        return Err(Error::Wallpaper(
            "custom color needs hex — set wallpaper custom-color #rrggbb".into(),
        ));
    }
    if let Some((r, g, b)) = parse_rgb(&token) {
        let _ = ensure_color_png(r, g, b);
        return commit_desktop(color_node_typed("color", Some((r, g, b)), None)?, true);
    }
    Err(Error::Unsupported("color"))
}

fn apply_random_per_space() -> Result<()> {
    let spaces = space_uuids();
    if spaces.is_empty() {
        return apply_color_shuffle(&load_shuffle_cache());
    }
    let displays = active_display_uuids();
    let Some(display) = displays.first().cloned() else {
        return Err(Error::Wallpaper(
            "no live display UUID (spaces.plist / windowserver)".into(),
        ));
    };
    let mut root = load_index()?;
    let idle = clone_idle_node(&root);
    let mut spaces_dict = Dictionary::new();
    let mut top_displays = Dictionary::new();
    for (i, uuid) in spaces.iter().enumerate() {
        let (_, _, r, g, b) = COLOR_PRESETS[i % COLOR_PRESETS.len()];
        let desktop = solid_color_node(r, g, b)?;
        let mut one = Dictionary::new();
        one.insert("Type".into(), Value::String("individual".into()));
        one.insert("Desktop".into(), Value::Dictionary(desktop.clone()));
        if let Some(ref idle) = idle {
            one.insert("Idle".into(), Value::Dictionary(idle.clone()));
        }
        let mut displays_dict = Dictionary::new();
        displays_dict.insert(display.clone(), Value::Dictionary(one.clone()));
        top_displays.insert(display.clone(), Value::Dictionary(one));
        let mut space = Dictionary::new();
        space.insert("Displays".into(), Value::Dictionary(displays_dict));
        let mut default = Dictionary::new();
        default.insert("Type".into(), Value::String("individual".into()));
        default.insert("Desktop".into(), Value::Dictionary(desktop));
        if let Some(ref idle) = idle {
            default.insert("Idle".into(), Value::Dictionary(idle.clone()));
        }
        space.insert("Default".into(), Value::Dictionary(default));
        spaces_dict.insert(uuid.clone(), Value::Dictionary(space));
    }
    let mut all = Dictionary::new();
    all.insert("Type".into(), Value::String("idle".into()));
    if let Some(idle) = idle {
        all.insert("Idle".into(), Value::Dictionary(idle));
    }
    root.insert("AllSpacesAndDisplays".into(), Value::Dictionary(all));
    root.insert("Spaces".into(), Value::Dictionary(spaces_dict));
    root.insert("Displays".into(), Value::Dictionary(top_displays));
    save_index(&root)?;
    notify_agent()
}

fn apply_dynamic(name: &str) -> Result<()> {
    let style = stored_dynamic_style();
    match name {
        "tahoe" => {
            let file = if style == "dark" {
                "/System/Library/ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/TahoeDark.heic"
            } else {
                "/System/Library/ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/TahoeLight.heic"
            };
            apply_system_picture(Path::new(file))
        }
        "sequoia" => apply_named_provider(PROVIDER_SEQUOIA, &[("appearance", style.as_str())]),
        "sonoma" => apply_named_provider(PROVIDER_SONOMA, &[("appearance", style.as_str())]),
        "macintosh" => apply_named_provider(
            PROVIDER_MACINTOSH,
            &[("appearance", style.as_str()), ("appearanceMode", style.as_str())],
        ),
        "ventura" | "ventura-graphic" => apply_dynamic_desktop_picture("Ventura Graphic"),
        "monterey" | "monterey-graphic" => apply_dynamic_desktop_picture("Monterey Graphic"),
        other => {
            let picture = match other {
                "big-sur" => "Big Sur",
                "catalina" => "Catalina",
                _ => other,
            };
            apply_dynamic_desktop_picture(picture)
        }
    }
}

fn apply_named_provider(provider: &str, keys: &[(&str, &str)]) -> Result<()> {
    let mut cfg = Dictionary::new();
    for (key, value) in keys {
        cfg.insert((*key).into(), Value::String((*value).into()));
    }
    let node = choice_node(provider, encode_bplist(cfg)?, Placement::Crop)?;
    commit_desktop(node, false)
}

fn apply_dynamic_desktop_picture(name: &str) -> Result<()> {
    let pretty = if name.contains('-') {
        unkebab(name)
    } else {
        name.to_string()
    };
    let made = PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.madesktop"));
    let made = if made.is_file() {
        made
    } else {
        PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.madesktop"))
    };
    let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.heic"));
    let heic = if heic.is_file() {
        heic
    } else {
        PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.heic"))
    };
    if made.is_file() {
        if let Ok(downloaded) = download_mobile_asset(&pretty) {
            return apply_dynamic_system_picture(&downloaded);
        }
        return apply_dynamic_system_picture(&made);
    }
    if heic.is_file() {
        return apply_dynamic_system_picture(&heic);
    }
    let downloaded = resolve_dynamic_heic(name)?;
    apply_dynamic_system_picture(&downloaded)
}

/// `WallpaperTypes.DynamicChoiceConfiguration.systemDesktopPicture(URL)` —
/// extra keys make WallpaperAgent throw `DynamicWallpaperError` and fall back
/// to Tahoe Day.
fn apply_dynamic_system_picture(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(Error::Wallpaper(format!("missing {}", path.display())));
    }
    let url = file_url(path)?;
    let node = choice_node(
        PROVIDER_DYNAMIC,
        encode_typed_file("systemDesktopPicture", &url)?,
        Placement::Crop,
    )?;
    commit_desktop(node, false)
}

fn file_url(path: &Path) -> Result<String> {
    let canon = if path.exists() {
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    let raw = canon.to_string_lossy();
    let encoded = raw.replace(" ", "%20");
    Ok(format!("file://{encoded}"))
}

fn resolve_dynamic_heic(name: &str) -> Result<PathBuf> {
    let pretty = if name.contains('-') {
        unkebab(name)
    } else {
        name.to_string()
    };
    for candidate in [
        PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.heic")),
        PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.heic")),
    ] {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Some(found) = find_downloaded_asset(
        &dirs_home().join("Library/Application Support/com.apple.mobileAssetDesktop"),
        &pretty,
    )
    .or_else(|| {
        find_downloaded_asset(
            &dirs_home().join("Library/Application Support/com.apple.mobileAssetDesktop"),
            name,
        )
    }) {
        return Ok(found);
    }
    let made = PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.madesktop"));
    let made = if made.is_file() {
        made
    } else {
        PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.madesktop"))
    };
    if made.is_file() {
        return download_mobile_asset(&pretty);
    }
    Err(Error::Wallpaper(format!("unknown dynamic wallpaper {name}")))
}

fn apply_picture(name: &str) -> Result<()> {
    let name = name.trim();
    if desktop_picture_is_dynamic(name) {
        return apply_dynamic_desktop_picture(name);
    }
    let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.heic"));
    if heic.is_file() {
        return apply_system_picture(&heic);
    }
    let pretty = unkebab(name);
    if desktop_picture_is_dynamic(&pretty) {
        return apply_dynamic_desktop_picture(&pretty);
    }
    let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.heic"));
    if heic.is_file() {
        return apply_system_picture(&heic);
    }
    let made = PathBuf::from(DESKTOP_PICTURES).join(format!("{pretty}.madesktop"));
    let made = if made.is_file() {
        made
    } else {
        PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.madesktop"))
    };
    if made.is_file() {
        progress_phase("applying", 96);
        let dest = download_mobile_asset(&pretty)?;
        return apply_local_image(&dest);
    }
    Err(Error::Wallpaper(format!("unknown picture {name}")))
}

fn apply_aerial(asset_id: &str) -> Result<()> {
    progress_phase("applying", 96);
    let video = download_aerial(asset_id)?;
    if video.extension().and_then(|e| e.to_str()) == Some("mov") {
        if let Ok(still) = raster_still(&video) {
            return apply_local_image(&still);
        }
    }
    apply_local_image(&video)
}

fn apply_aerial_shuffle(kind: &str) -> Result<()> {
    let aerials = load_aerials();
    let cat = match kind {
        "landscape" => Some(AERIAL_LANDSCAPE),
        "cityscape" => Some(AERIAL_CITIES),
        "underwater" => Some(AERIAL_UNDERWATER),
        "earth" => Some(AERIAL_EARTH),
        _ => None,
    };
    let pick = aerials
        .into_iter()
        .find(|a| match cat {
            Some(c) => a.category == c && a.top_level,
            None => a.top_level,
        })
        .ok_or(Error::Unsupported("shuffle aerials"))?;
    apply_aerial(&pick.id)
}

fn apply_system_picture(path: &Path) -> Result<()> {
    if !path.is_file() {
        return Err(Error::Wallpaper(format!("missing {}", path.display())));
    }
    let url = format!("file://{}", path.canonicalize()?.display());
    let node = choice_node(
        PROVIDER_IMAGE,
        encode_typed_file("systemDesktopPicture", &url)?,
        Placement::Crop,
    )?;
    commit_desktop(node, true)
}

fn apply_local_image(path: &Path) -> Result<()> {
    if !path.is_file() {
        return Err(Error::Wallpaper(format!("missing {}", path.display())));
    }
    let url = format!("file://{}", path.canonicalize()?.display());
    let node = choice_node(
        PROVIDER_IMAGE,
        encode_typed_file("imageFile", &url)?,
        Placement::Crop,
    )?;
    commit_desktop(node, true)
}

fn commit_desktop(desktop: Dictionary, keep_idle: bool) -> Result<()> {
    let mut root = load_index()?;
    let idle = if keep_idle {
        clone_idle_node(&root)
    } else {
        None
    };
    enable_all_displays(&mut root, desktop, idle);
    save_index(&root)?;
    notify_agent()
}

fn solid_color_node(r: u8, g: u8, b: u8) -> Result<Dictionary> {
    let png = ensure_color_png(r, g, b)?;
    let url = format!("file://{}", png.display());
    let mut cfg = Dictionary::new();
    cfg.insert("type".into(), Value::String("color".into()));
    cfg.insert("name".into(), Value::String(format!("#{r:02x}{g:02x}{b:02x}")));
    let mut color = Dictionary::new();
    color.insert(
        "components".into(),
        Value::Array(vec![
            Value::Real(r as f64 / 255.0),
            Value::Real(g as f64 / 255.0),
            Value::Real(b as f64 / 255.0),
            Value::Real(1.0),
        ]),
    );
    color.insert(
        "colorSpace".into(),
        Value::String("kCGColorSpaceGenericRGB".into()),
    );
    cfg.insert("color".into(), Value::Dictionary(color));
    let _ = encode_bplist(cfg);
    choice_node(
        PROVIDER_IMAGE,
        encode_typed_file("imageFile", &url)?,
        Placement::Crop,
    )
}

fn color_node_typed(
    kind: &str,
    rgb: Option<(u8, u8, u8)>,
    shuffle: Option<&ColorShuffle>,
) -> Result<Dictionary> {
    let mut cfg = Dictionary::new();
    cfg.insert("type".into(), Value::String(kind.into()));
    if let Some((r, g, b)) = rgb {
        let mut color = Dictionary::new();
        color.insert(
            "components".into(),
            Value::Array(vec![
                Value::Real(r as f64 / 255.0),
                Value::Real(g as f64 / 255.0),
                Value::Real(b as f64 / 255.0),
                Value::Real(1.0),
            ]),
        );
        color.insert(
            "colorSpace".into(),
            Value::String("kCGColorSpaceGenericRGB".into()),
        );
        cfg.insert("color".into(), Value::Dictionary(color));
    }
    let extras = shuffle.map(|s| (s.store_frequency(), s.randomly_on(), s.gradient_on()));
    choice_node_with_options(
        PROVIDER_COLOR,
        encode_bplist(cfg)?,
        Placement::Crop,
        extras,
    )
}

fn download_aerial(asset_id: &str) -> Result<PathBuf> {
    let videos = aerials_dir().join("videos");
    let dest = videos.join(format!("{asset_id}.mov"));
    if dest.is_file() {
        return Ok(dest);
    }
    let tahoe = PathBuf::from("/System/Library/Desktop Pictures/.wallpapers/Tahoe Day/Tahoe Day.mov");
    if asset_id.eq_ignore_ascii_case("4C108785-A7BA-422E-9C79-B0129F1D5550") && tahoe.is_file() {
        return Ok(tahoe);
    }
    let Some(asset) = load_aerials().into_iter().find(|a| a.id == asset_id) else {
        let thumb = aerials_dir().join("thumbnails").join(format!("{asset_id}.png"));
        if thumb.is_file() {
            return Ok(thumb);
        }
        return Err(Error::Wallpaper(format!("unknown aerial {asset_id}")));
    };
    std::fs::create_dir_all(&videos)?;
    if let Err(error) = curl_to_path(&asset.video_url, &dest, 2, 90) {
        let thumb = aerials_dir()
            .join("thumbnails")
            .join(format!("{asset_id}.png"));
        if thumb.is_file() {
            return Ok(thumb);
        }
        return Err(error);
    }
    Ok(dest)
}

fn download_mobile_asset(id: &str) -> Result<PathBuf> {
    let dest_dir = dirs_home().join("Library/Application Support/com.apple.mobileAssetDesktop");
    if let Some(existing) = find_downloaded_asset(&dest_dir, id) {
        return Ok(publish_flat_mobile_asset(&dest_dir, id, &existing));
    }
    let (base, rel) = mobile_asset_url(id).ok_or_else(|| {
        Error::Wallpaper(format!("no MobileAsset for {id}"))
    })?;
    std::fs::create_dir_all(&dest_dir)?;
    let zip = dest_dir.join(format!("{}.zip", kebab(id)));
    let url = format!("{base}{rel}");
    curl_to_path(&url, &zip, 4, 88)?;
    progress_phase("unpacking", 92);
    let unpack = dest_dir.join(id);
    std::fs::create_dir_all(&unpack)?;
    let status = Command::new("/usr/bin/ditto")
        .args(["-x", "-k", zip.to_str().unwrap_or(""), unpack.to_str().unwrap_or("")])
        .status()?;
    if !status.success() {
        return Err(Error::Wallpaper(format!("MobileAsset unpack failed for {id}")));
    }
    progress_phase("unpacking", 95);
    if let Some(found) = find_downloaded_asset(&dest_dir, id) {
        return Ok(publish_flat_mobile_asset(&dest_dir, id, &found));
    }
    Err(Error::Wallpaper(format!(
        "MobileAsset zip for {id} had no image"
    )))
}

/// WallpaperAgent opens `mobileAssetDesktop/<DesktopPictureID>.heic`, not the
/// zip's `AssetData/` nested copy.
fn publish_flat_mobile_asset(dest_dir: &Path, id: &str, found: &Path) -> PathBuf {
    let ext = found
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("heic");
    let flat = dest_dir.join(format!("{id}.{ext}"));
    if flat == found {
        return flat;
    }
    if !flat.is_file() {
        let _ = std::fs::copy(found, &flat);
    }
    if flat.is_file() {
        flat
    } else {
        found.to_path_buf()
    }
}

fn find_downloaded_asset(root: &Path, id: &str) -> Option<PathBuf> {
    for ext in ["heic", "jpg", "jpeg", "png"] {
        let flat = root.join(format!("{id}.{ext}"));
        if flat.is_file() {
            return Some(flat);
        }
    }
    let needle = id.to_ascii_lowercase();
    fn walk(dir: &Path, needle: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(found) = walk(&p, needle) {
                    return Some(found);
                }
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "heic" | "jpg" | "jpeg" | "png") {
                continue;
            }
            let name = p.file_stem()?.to_string_lossy().to_ascii_lowercase();
            let full = p.to_string_lossy().to_ascii_lowercase();
            if name == needle || name.contains(needle) || full.contains(needle) {
                return Some(p);
            }
        }
        None
    }
    walk(root, &needle)
}

fn mobile_asset_url(id: &str) -> Option<(String, String)> {
    let raw = std::fs::read(MOBILEASSET_XML).ok()?;
    let Value::Dictionary(root) = Value::from_reader(std::io::Cursor::new(raw)).ok()? else {
        return None;
    };
    let assets = root.get("Assets")?.as_array()?;
    for asset in assets {
        let d = asset.as_dictionary()?;
        let name = d.get("DesktopPictureID")?.as_string()?;
        if name.eq_ignore_ascii_case(id) {
            return Some((
                d.get("__BaseURL")?.as_string()?.to_string(),
                d.get("__RelativePath")?.as_string()?.to_string(),
            ));
        }
    }
    None
}

fn raster_still(video: &Path) -> Result<PathBuf> {
    let dest = cache_dir().join(format!("{:x}-still.jpg", simple_hash(&video.to_string_lossy())));
    if dest.is_file() {
        return Ok(dest);
    }
    std::fs::create_dir_all(cache_dir())?;
    let out_dir = cache_dir();
    let _ = Command::new("/usr/bin/qlmanage")
        .args([
            "-t",
            "-s",
            "2048",
            "-o",
            out_dir.to_str().unwrap_or(""),
            video.to_str().unwrap_or(""),
        ])
        .status();
    if let Some(name) = video.file_name() {
        let ql = out_dir.join(format!("{}.png", name.to_string_lossy()));
        if ql.is_file() {
            return Ok(ql);
        }
    }
    preview_png(video).map(PathBuf::from)
}

fn dynamic_items() -> Vec<GalleryItem> {
    let mut items = vec![
        item(
            "dynamic:tahoe",
            "Tahoe",
            "dynamic-wallpapers",
            GalleryKind::Dynamic,
            preview_or(
                "/System/Library/ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/thumbnail.heic",
                "/System/Library/ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/TahoeLight.heic",
            ),
            Path::new("/System/Library/ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/TahoeLight.heic").is_file(),
        ),
        item(
            "dynamic:sequoia",
            "Sequoia",
            "dynamic-wallpapers",
            GalleryKind::Dynamic,
            preview_or(
                "/System/Library/ExtensionKit/Extensions/WallpaperSequoiaExtension.appex/Contents/Resources/thumbnail.heic",
                "/System/Library/ExtensionKit/Extensions/WallpaperSequoiaExtension.appex/Contents/Resources/thumbnail light.heic",
            ),
            true,
        ),
        item(
            "dynamic:macintosh",
            "Macintosh",
            "dynamic-wallpapers",
            GalleryKind::Dynamic,
            preview_or(
                "/System/Library/Wallpapers/.thumbnails/Macintosh.heic",
                "/System/Library/Wallpapers/.thumbnails/Macintosh.heic",
            ),
            true,
        ),
        item(
            "dynamic:sonoma",
            "Sonoma",
            "dynamic-wallpapers",
            GalleryKind::Dynamic,
            preview_or(
                "/System/Library/Desktop Pictures/.thumbnails/Sonoma.heic",
                "/System/Library/Desktop Pictures/Sonoma.heic",
            ),
            Path::new("/System/Library/Desktop Pictures/Sonoma.heic").is_file(),
        ),
    ];
    let mut seen = items.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    for (id, label, file) in builtin_dynamic_pictures() {
        if seen.iter().any(|existing| existing == &format!("dynamic:{id}")) {
            continue;
        }
        if let Some(tile) = dynamic_picture_item(id, label, file) {
            seen.push(tile.id.clone());
            items.push(tile);
        }
    }
    for stem in ordered_dynamic_stems() {
        let id = dynamic_id_for_stem(&stem);
        if seen.iter().any(|existing| existing == &format!("dynamic:{id}")) {
            continue;
        }
        if let Some(tile) = dynamic_picture_item(&id, &stem, &stem) {
            seen.push(tile.id.clone());
            items.push(tile);
        }
    }
    items
}

/// OS-era tiles Settings lists first under Dynamic Wallpapers (after Tahoe / Sequoia / Macintosh / Sonoma).
fn dynamic_id_for_stem(stem: &str) -> String {
    match stem {
        "Ventura Graphic" | "Ventura" => "ventura".into(),
        "Monterey Graphic" | "Monterey" => "monterey".into(),
        "Sonoma" => "sonoma".into(),
        other => kebab(other),
    }
}

fn builtin_dynamic_pictures() -> [(&'static str, &'static str, &'static str); 4] {
    [
        ("ventura", "Ventura", "Ventura Graphic"),
        ("monterey", "Monterey", "Monterey Graphic"),
        ("big-sur", "Big Sur", "Big Sur"),
        ("catalina", "Catalina", "Catalina"),
    ]
}

fn dynamic_picture_item(id: &str, label: &str, file: &str) -> Option<GalleryItem> {
    let thumb = PathBuf::from(DESKTOP_PICTURES)
        .join(".thumbnails")
        .join(format!("{file}.heic"));
    let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{file}.heic"));
    let made = PathBuf::from(DESKTOP_PICTURES).join(format!("{file}.madesktop"));
    if !thumb.is_file() && !heic.is_file() && !made.is_file() {
        return None;
    }
    let downloaded = heic.is_file()
        || find_downloaded_asset(
            &dirs_home().join("Library/Application Support/com.apple.mobileAssetDesktop"),
            file,
        )
        .is_some();
    Some(item(
        &format!("dynamic:{id}"),
        label,
        "dynamic-wallpapers",
        GalleryKind::Dynamic,
        preview_or(
            &thumb.to_string_lossy(),
            if heic.is_file() {
                heic.to_string_lossy().into_owned()
            } else {
                thumb.to_string_lossy().into_owned()
            }
            .as_str(),
        ),
        downloaded,
    ))
}

fn ordered_dynamic_stems() -> Vec<String> {
    let ordered = PathBuf::from(DESKTOP_PICTURES).join(".orderedPictures.plist");
    let names = if let Ok(Value::Array(arr)) = Value::from_file(&ordered) {
        arr.into_iter()
            .filter_map(|v| v.as_string().map(str::to_string))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    names
        .into_iter()
        .filter_map(|name| {
            let stem = Path::new(&name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&name)
                .to_string();
            desktop_picture_is_dynamic(&stem).then_some(stem)
        })
        .collect()
}

fn desktop_picture_is_dynamic(name: &str) -> bool {
    let pretty = if name.contains('-') {
        unkebab(name)
    } else {
        name.to_string()
    };
    if pretty.eq_ignore_ascii_case("Sonoma")
        || pretty.eq_ignore_ascii_case("Ventura Graphic")
        || pretty.eq_ignore_ascii_case("Ventura")
        || pretty.eq_ignore_ascii_case("Monterey Graphic")
        || pretty.eq_ignore_ascii_case("Monterey")
        || pretty.eq_ignore_ascii_case("Tahoe")
        || pretty.eq_ignore_ascii_case("Sequoia")
        || pretty.eq_ignore_ascii_case("Macintosh")
    {
        return true;
    }
    for file in [&pretty, name] {
        let made = PathBuf::from(DESKTOP_PICTURES).join(format!("{file}.madesktop"));
        if let Ok(Value::Dictionary(meta)) = Value::from_file(&made) {
            return meta.get("isDynamic").and_then(Value::as_boolean) == Some(true);
        }
        let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{file}.heic"));
        if heic.is_file() && file.eq_ignore_ascii_case("Sonoma") {
            return true;
        }
    }
    false
}

fn photo_items() -> Vec<GalleryItem> {
    let mut items = Vec::new();
    let prefs = dirs_home().join(
        "Library/Containers/com.apple.wallpaper.extension.image/Data/Library/Preferences/com.apple.wallpaper.extension.image.plist",
    );
    let Ok(Value::Dictionary(root)) = Value::from_file(&prefs) else {
        return items;
    };
    let Some(arr) = root.get("ChoiceRequests.ImageFiles").and_then(Value::as_array) else {
        return items;
    };
    for blob in arr {
        let Some(data) = blob.as_data() else { continue };
        let Ok(rec) = decode_nested(data) else { continue };
        let copy = rec
            .get("copyURL")
            .and_then(Value::as_dictionary)
            .and_then(|u| u.get("relative"))
            .and_then(Value::as_string)
            .and_then(|s| s.strip_prefix("file://").map(str::to_string));
        let orig = rec
            .get("originalURL")
            .and_then(Value::as_dictionary)
            .and_then(|u| u.get("relative"))
            .and_then(Value::as_string)
            .unwrap_or("");
        let Some(path) = copy.filter(|p| Path::new(p).is_file()) else {
            continue;
        };
        let label = Path::new(orig.strip_prefix("file://").unwrap_or(orig))
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Photo");
        items.push(item(
            &format!("photo:{path}"),
            label,
            "your-photos",
            GalleryKind::Photo,
            preview_or(&path, &path),
            true,
        ));
    }
    items
}

fn aerial_items(aerials: &[AerialAsset], category: &str) -> Vec<GalleryItem> {
    let mut items: Vec<_> = aerials
        .iter()
        .filter(|a| a.category == category)
        .map(aerial_item)
        .collect();
    items.sort_by(|a, b| a.label.cmp(&b.label));
    items
}

fn aerial_item(a: &AerialAsset) -> GalleryItem {
    let thumb = aerials_dir().join("thumbnails").join(format!("{}.png", a.id));
    let video = aerials_dir().join("videos").join(format!("{}.mov", a.id));
    let tahoe = Path::new("/System/Library/Desktop Pictures/.wallpapers/Tahoe Day/Tahoe Day.mov");
    let downloaded = video.is_file()
        || (a.id.eq_ignore_ascii_case("4C108785-A7BA-422E-9C79-B0129F1D5550") && tahoe.is_file());
    item(
        &format!("aerial:{}", a.id),
        &a.label,
        aerial_section(&a.category),
        GalleryKind::Aerial,
        preview_or(&thumb.to_string_lossy(), &a.preview_url),
        downloaded,
    )
}

fn mac_items(aerials: &[AerialAsset]) -> Vec<GalleryItem> {
    let mut items = Vec::new();
    for name in ["Mac Purple", "Mac Blue", "Mac Pink", "Mac Yellow"] {
        let heic = PathBuf::from(DESKTOP_PICTURES).join(format!("{name}.heic"));
        if heic.is_file() {
            items.push(item(
                &format!("picture:{}", kebab(name)),
                name,
                "mac",
                GalleryKind::Picture,
                preview_or(
                    &PathBuf::from(DESKTOP_PICTURES)
                        .join(".thumbnails")
                        .join(format!("{name}.heic"))
                        .to_string_lossy(),
                    &heic.to_string_lossy(),
                ),
                true,
            ));
        }
    }
    items.extend(aerial_items(aerials, AERIAL_MAC));
    items
}

fn shuffle_aerial_items() -> Vec<GalleryItem> {
    let placeholder = "/System/Library/Wallpapers/.default/DefaultAerial.jpg";
    [
        ("all", "Shuffle All"),
        ("landscape", "Shuffle Landscape"),
        ("cityscape", "Shuffle Cityscape"),
        ("underwater", "Shuffle Underwater"),
        ("earth", "Shuffle Earth"),
    ]
    .into_iter()
    .map(|(id, label)| {
        item(
            &format!("shuffle:{id}"),
            label,
            "shuffle-aerials",
            GalleryKind::ShuffleAerials,
            preview_or(placeholder, placeholder),
            true,
        )
    })
    .collect()
}

fn picture_items() -> Vec<GalleryItem> {
    let mut items = Vec::new();
    let ordered = PathBuf::from(DESKTOP_PICTURES).join(".orderedPictures.plist");
    let names = if let Ok(Value::Array(arr)) = Value::from_file(&ordered) {
        arr.into_iter()
            .filter_map(|v| v.as_string().map(str::to_string))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    for name in names {
        let stem = Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&name);
        if desktop_picture_is_dynamic(stem) {
            continue;
        }
        if name.starts_with("Mac ") && name.ends_with(".heic") {
            continue;
        }
        let path = PathBuf::from(DESKTOP_PICTURES).join(&name);
        let thumb = PathBuf::from(DESKTOP_PICTURES)
            .join(".thumbnails")
            .join(format!("{stem}.heic"));
        let downloaded = path.extension().and_then(|e| e.to_str()) == Some("heic") && path.is_file()
            || find_downloaded_asset(
                &dirs_home().join("Library/Application Support/com.apple.mobileAssetDesktop"),
                stem,
            )
            .is_some();
        if thumb.is_file() || path.is_file() {
            items.push(item(
                &format!("picture:{}", kebab(stem)),
                stem,
                "pictures",
                GalleryKind::Picture,
                preview_or(
                    &thumb.to_string_lossy(),
                    &path.to_string_lossy(),
                ),
                downloaded,
            ));
        }
    }
    items
}

fn color_items() -> Vec<GalleryItem> {
    let mut items = vec![
        item(
            "color:shuffle",
            "Colors",
            "colors",
            GalleryKind::Color,
            color_preview_path(190, 191, 196),
            true,
        ),
        item(
            "color:custom",
            "Custom Color",
            "colors",
            GalleryKind::Color,
            color_preview_path(128, 128, 128),
            true,
        ),
        item(
            "color:random",
            "Random",
            "colors",
            GalleryKind::Color,
            color_preview_path(65, 84, 214),
            true,
        ),
    ];
    for (id, label, r, g, b) in COLOR_PRESETS {
        let png = PathBuf::from(SOLID_COLORS).join(format!("{label}.png"));
        items.push(item(
            &format!("color:{id}"),
            label,
            "colors",
            GalleryKind::Color,
            preview_or(&png.to_string_lossy(), &color_preview_path(*r, *g, *b)),
            true,
        ));
    }
    items
}

fn load_aerials() -> Vec<AerialAsset> {
    let path = aerials_dir().join("manifest/entries.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Json>(&text) else {
        return Vec::new();
    };
    let Some(assets) = json.get("assets").and_then(Json::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for a in assets {
        let id = a.get("id").and_then(Json::as_str).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let category = a
            .get("categories")
            .and_then(Json::as_array)
            .and_then(|c| c.first())
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        out.push(AerialAsset {
            id,
            label: a
                .get("accessibilityLabel")
                .and_then(Json::as_str)
                .unwrap_or("Aerial")
                .to_string(),
            category,
            preview_url: a
                .get("previewImage")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            video_url: a
                .get("url-4K-SDR-240FPS")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string(),
            top_level: a.get("showInTopLevel").and_then(Json::as_bool).unwrap_or(false),
        });
    }
    out
}

fn find_item(id: &str) -> Option<GalleryItem> {
    gallery().ok()?.into_iter().flat_map(|s| s.items).find(|i| i.id == id)
}

fn item(
    id: &str,
    label: &str,
    section: &str,
    kind: GalleryKind,
    preview: String,
    downloaded: bool,
) -> GalleryItem {
    GalleryItem {
        id: id.into(),
        label: label.into(),
        section: section.into(),
        kind,
        preview_path: preview,
        downloaded,
    }
}

fn section(id: &str, label: &str, items: Vec<GalleryItem>) -> GallerySection {
    GallerySection {
        id: id.into(),
        label: label.into(),
        items,
    }
}

fn preview_or(preferred: &str, fallback: &str) -> String {
    let p = Path::new(preferred);
    if p.is_file() {
        return preview_png(p).unwrap_or_else(|_| preferred.to_string());
    }
    let f = Path::new(fallback);
    if f.is_file() {
        return preview_png(f).unwrap_or_else(|_| fallback.to_string());
    }
    if preferred.starts_with("http") {
        return cached_remote_thumb(preferred);
    }
    preferred.to_string()
}

fn cached_remote_thumb(url: &str) -> String {
    let dest = cache_dir().join(format!("{:x}.png", simple_hash(url)));
    if dest.is_file() {
        return dest.to_string_lossy().into_owned();
    }
    dest.to_string_lossy().into_owned()
}

fn color_preview_path(r: u8, g: u8, b: u8) -> String {
    ensure_color_png(r, g, b)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn ensure_color_png(r: u8, g: u8, b: u8) -> Result<PathBuf> {
    let dest = cache_dir().join(format!("color-{r:02x}{g:02x}{b:02x}.png"));
    if dest.is_file() {
        return Ok(dest);
    }
    std::fs::create_dir_all(cache_dir())?;
    write_solid_png(&dest, r, g, b, 128)?;
    Ok(dest)
}

fn write_solid_png(path: &Path, r: u8, g: u8, b: u8, size: u32) -> Result<()> {
    let mut raw = Vec::with_capacity((size as usize) * (size as usize) * 4);
    for _ in 0..size * size {
        raw.extend_from_slice(&[r, g, b, 255]);
    }
    let mut out = std::fs::File::create(path)?;
    write_png(&mut out, size, size, &raw)?;
    Ok(())
}

fn write_png(out: &mut dyn Write, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn adler32(data: &[u8]) -> u32 {
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &b in data {
            s1 = (s1 + b as u32) % 65521;
            s2 = (s2 + s1) % 65521;
        }
        (s2 << 16) | s1
    }
    fn chunk(out: &mut dyn Write, kind: &[u8; 4], data: &[u8]) -> Result<()> {
        out.write_all(&(data.len() as u32).to_be_bytes())?;
        let mut body = Vec::with_capacity(4 + data.len());
        body.extend_from_slice(kind);
        body.extend_from_slice(data);
        out.write_all(&body)?;
        out.write_all(&crc32(&body).to_be_bytes())?;
        Ok(())
    }
    out.write_all(&[137, 80, 78, 71, 13, 10, 26, 10])?;
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(out, b"IHDR", &ihdr)?;
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        let row = y * w as usize * 4;
        raw.extend_from_slice(&rgba[row..row + w as usize * 4]);
    }
    let mut deflate = vec![0x78, 0x01];
    let mut pos = 0;
    while pos < raw.len() {
        let end = (pos + 65535).min(raw.len());
        let last = end == raw.len();
        deflate.push(if last { 1 } else { 0 });
        let n = (end - pos) as u16;
        deflate.extend_from_slice(&n.to_le_bytes());
        deflate.extend_from_slice(&(!n).to_le_bytes());
        deflate.extend_from_slice(&raw[pos..end]);
        pos = end;
    }
    deflate.extend_from_slice(&adler32(&raw).to_be_bytes());
    chunk(out, b"IDAT", &deflate)?;
    chunk(out, b"IEND", &[])?;
    Ok(())
}

fn first_choice(root: &Dictionary) -> Option<(String, Dictionary)> {
    let all = root.get("AllSpacesAndDisplays")?.as_dictionary()?;
    let node = all
        .get("Desktop")
        .and_then(Value::as_dictionary)
        .or_else(|| all.get("Linked").and_then(Value::as_dictionary))?;
    let choice = node
        .get("Content")?
        .as_dictionary()?
        .get("Choices")?
        .as_array()?
        .first()?
        .as_dictionary()?;
    let provider = choice.get("Provider")?.as_string()?.to_string();
    let cfg = decode_nested(choice.get("Configuration")?.as_data()?).ok()?;
    Some((provider, cfg))
}

fn first_choice_config(root: &Dictionary) -> Option<Dictionary> {
    first_choice(root).map(|(_, c)| c)
}

fn rgb_from_config(cfg: &Dictionary) -> Option<(u8, u8, u8)> {
    let comps = cfg
        .get("color")
        .and_then(Value::as_dictionary)
        .and_then(|c| c.get("components"))
        .and_then(Value::as_array)?;
    let r = comps.first()?.as_real()? * 255.0;
    let g = comps.get(1)?.as_real()? * 255.0;
    let b = comps.get(2)?.as_real()? * 255.0;
    Some((r as u8, g as u8, b as u8))
}

fn parse_rgb(token: &str) -> Option<(u8, u8, u8)> {
    if let Some((id, _, r, g, b)) = COLOR_PRESETS.iter().find(|(k, _, _, _, _)| *k == token) {
        let _ = id;
        return Some((*r, *g, *b));
    }
    let hex = token.strip_prefix("custom:").unwrap_or(token);
    normalize_hex(hex).and_then(|h| {
        let h = h.trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        Some((
            u8::from_str_radix(&h[0..2], 16).ok()?,
            u8::from_str_radix(&h[2..4], 16).ok()?,
            u8::from_str_radix(&h[4..6], 16).ok()?,
        ))
    })
}

fn normalize_hex(raw: &str) -> Option<String> {
    let h = raw.trim().trim_start_matches("custom:").trim_start_matches('#');
    if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(format!("#{h}"))
    } else {
        None
    }
}

fn parse_dynamic_style(raw: &str) -> &'static str {
    match raw.to_ascii_lowercase().as_str() {
        "dark" | "dark-still" | "appearance-dark" => "dark",
        "light" | "light-still" | "appearance-light" => "light",
        _ => "automatic",
    }
}

fn stored_dynamic_style() -> String {
    std::fs::read_to_string(cache_dir().join("dynamic-style"))
        .ok()
        .map(|s| parse_dynamic_style(s.trim()).to_string())
        .unwrap_or_else(|| "automatic".into())
}

/// Mission Control desktop Space UUIDs (`type == 0`) from the live user
/// `com.apple.spaces` store. Empty → caller must error or fall back — never
/// invent host UUIDs.
pub(crate) fn space_uuids() -> Vec<String> {
    let path = dirs_home().join("Library/Preferences/com.apple.spaces.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let Some(monitors) = root
        .get("SpacesDisplayConfiguration")
        .and_then(Value::as_dictionary)
        .and_then(|d| d.get("Management Data"))
        .and_then(Value::as_dictionary)
        .and_then(|d| d.get("Monitors"))
        .and_then(Value::as_array)
    else {
        return out;
    };
    for mon in monitors {
        let Some(spaces) = mon
            .as_dictionary()
            .and_then(|d| d.get("Spaces"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for space in spaces {
            let Some(d) = space.as_dictionary() else { continue };
            let ty = d.get("type").and_then(Value::as_signed_integer).unwrap_or(0);
            if ty != 0 {
                continue;
            }
            if let Some(uuid) = d.get("uuid").and_then(Value::as_string) {
                if !out.iter().any(|u| u == uuid) {
                    out.push(uuid.to_string());
                }
            }
        }
    }
    out
}

fn looks_like_uuid(s: &str) -> bool {
    s.len() == 36 && s.as_bytes().iter().filter(|&&b| b == b'-').count() == 4
}

/// Active display UUIDs from live `com.apple.spaces` assignments (same ids
/// Settings wrote into Index `Displays` on all-spaces OFF). Falls back to
/// windowserver configs; never hardcodes a host display id.
pub(crate) fn active_display_uuids() -> Vec<String> {
    let path = dirs_home().join("Library/Preferences/com.apple.spaces.plist");
    let mut out = Vec::new();
    if let Ok(Value::Dictionary(root)) = Value::from_file(&path) {
        let md = root
            .get("SpacesDisplayConfiguration")
            .and_then(Value::as_dictionary)
            .and_then(|d| d.get("Management Data"))
            .and_then(Value::as_dictionary);
        if let Some(md) = md {
            // Prefer ManagedDisplayID — Settings OFF trap used these only,
            // not every collapsed Monitor "Display Identifier" UUID.
            if let Some(assigns) = md
                .get("SpaceAssignments")
                .and_then(Value::as_dictionary)
                .and_then(|d| d.get("ManagedSpaceAssignments"))
                .and_then(Value::as_array)
            {
                for a in assigns {
                    let Some(d) = a.as_dictionary() else { continue };
                    if let Some(ids) = d.get("ManagedDisplayID").and_then(Value::as_array) {
                        for id in ids {
                            if let Some(u) = id.as_string() {
                                if looks_like_uuid(u) && !out.iter().any(|x| x == u) {
                                    out.push(u.to_string());
                                }
                            }
                        }
                    }
                    if let Some(u) = d.get("ManagedDisplayID").and_then(Value::as_string) {
                        if looks_like_uuid(u) && !out.iter().any(|x| x == u) {
                            out.push(u.to_string());
                        }
                    }
                }
            }
            if out.is_empty() {
                if let Some(mons) = md.get("Monitors").and_then(Value::as_array) {
                    for mon in mons {
                        let Some(d) = mon.as_dictionary() else { continue };
                        // Skip collapsed / no desktop Spaces entries.
                        let has_spaces = d
                            .get("Spaces")
                            .and_then(Value::as_array)
                            .map(|a| !a.is_empty())
                            .unwrap_or(false);
                        if !has_spaces {
                            continue;
                        }
                        if let Some(u) = d.get("Display Identifier").and_then(Value::as_string) {
                            if looks_like_uuid(u) && !out.iter().any(|x| x == u) {
                                out.push(u.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    if !out.is_empty() {
        return out;
    }
    // Last resort: first windowserver UUID only (avoid historical multi-config spam).
    windowserver_display_uuids().into_iter().take(1).collect()
}

fn windowserver_display_uuids() -> Vec<String> {
    let path = PathBuf::from("/Library/Preferences/com.apple.windowserver.displays.plist");
    let Ok(Value::Dictionary(root)) = Value::from_file(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(sets) = root
        .get("DisplayAnyUserSets")
        .and_then(Value::as_dictionary)
        .and_then(|d| d.get("Configs"))
        .and_then(Value::as_array)
    {
        for cfg in sets {
            let Some(arr) = cfg
                .as_dictionary()
                .and_then(|d| d.get("DisplayConfig"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            for disp in arr {
                if let Some(uuid) = disp
                    .as_dictionary()
                    .and_then(|d| d.get("UUID"))
                    .and_then(Value::as_string)
                {
                    if !out.iter().any(|u| u == uuid) {
                        out.push(uuid.to_string());
                    }
                }
            }
        }
    }
    out
}

fn id_for_picture_path(path: &str) -> Option<String> {
    let path = percent_decode(path);
    let stem = Path::new(path.as_str()).file_stem()?.to_str()?;
    if path.contains("TahoeLight") || path.contains("TahoeDark") || path.contains("NeptuneOne") {
        return Some("dynamic:tahoe".into());
    }
    if path.contains("Sonoma") {
        return Some("dynamic:sonoma".into());
    }
    if path.contains("Macintosh") {
        return Some("dynamic:macintosh".into());
    }
    if stem.eq_ignore_ascii_case("Ventura Graphic") || stem.eq_ignore_ascii_case("Ventura") {
        return Some("dynamic:ventura".into());
    }
    if stem.eq_ignore_ascii_case("Monterey Graphic") || stem.eq_ignore_ascii_case("Monterey") {
        return Some("dynamic:monterey".into());
    }
    if desktop_picture_is_dynamic(stem) {
        return Some(format!("dynamic:{}", kebab(stem)));
    }
    if path.contains("Solid Colors") || path.contains("ss2-wallpaper/color-") {
        if let Some(hex) = stem.strip_prefix("color-") {
            if let Some((r, g, b)) = parse_rgb(&format!("#{hex}")) {
                if let Some((id, _, _, _, _)) = COLOR_PRESETS.iter().find(|(_, _, pr, pg, pb)| {
                    color_close(*pr, *pg, *pb, r, g, b)
                }) {
                    return Some(format!("color:{id}"));
                }
                return Some(format!("color:#{hex}"));
            }
        }
        return Some(format!("color:{}", kebab(stem)));
    }
    Some(format!("picture:{}", kebab(stem)))
}

fn aerial_section(category: &str) -> &'static str {
    match category {
        AERIAL_LANDSCAPE => "landscape",
        AERIAL_CITIES => "cityscape",
        AERIAL_UNDERWATER => "underwater",
        AERIAL_EARTH => "earth",
        AERIAL_MAC => "mac",
        _ => "landscape",
    }
}

fn aerials_dir() -> PathBuf {
    dirs_home().join("Library/Application Support/com.apple.wallpaper/aerials")
}

fn cache_dir() -> PathBuf {
    dirs_home().join("Library/Caches/ss2-wallpaper")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(n) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(n);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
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

fn unkebab(s: &str) -> String {
    s.split('-')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn color_close(pr: u8, pg: u8, pb: u8, r: u8, g: u8, b: u8) -> bool {
    (pr as i16 - r as i16).abs() <= 3
        && (pg as i16 - g as i16).abs() <= 3
        && (pb as i16 - b as i16).abs() <= 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_max_edge_reads_png_ihdr() {
        let dir = std::env::temp_dir().join("ss2-preview-png-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("tiny.png");
        let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&320u32.to_be_bytes());
        png.extend_from_slice(&240u32.to_be_bytes());
        png.extend_from_slice(&[8, 2, 0, 0, 0]);
        png.extend_from_slice(&0u32.to_be_bytes());
        std::fs::write(&path, png).unwrap();
        assert_eq!(raster_max_edge(&path), Some(320));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn nineteen_color_presets() {
        assert_eq!(COLOR_PRESETS.len(), 19);
        assert_eq!(color_token("Teal"), "color:teal");
        assert_eq!(color_token("#00ff00"), "color:#00ff00");
        assert_eq!(parse_rgb("black"), Some((0, 0, 0)));
    }

    #[test]
    fn shuffle_interval_tokens_match_settings() {
        assert_eq!(SHUFFLE_INTERVALS.len(), SHUFFLE_INTERVAL_TOKENS.len());
        assert_eq!(
            parse_shuffle_interval("Every 30 Minutes"),
            Some("every-30-minutes")
        );
        assert_eq!(
            parse_shuffle_interval("thirtyMinutes"),
            Some("every-30-minutes")
        );
        assert_eq!(parse_shuffle_interval("on-wakeup"), Some("on-wakeup"));
        assert_eq!(parse_shuffle_interval("On Login"), Some("on-login"));
        assert_eq!(parse_shuffle_interval("5s"), Some("every-5-seconds"));
        assert!(parse_shuffle_interval("weekly").is_none());
        assert_eq!(
            shuffle_store_id("every-15-minutes"),
            Some("fifteenMinutes")
        );
    }
}

fn simple_hash(s: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

