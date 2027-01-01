//! General → Storage — volume summary, recommendations, category sizes.
//! Settings source: `com.apple.StorageManagement.Service` (see `docs/re/storage.md`).
//! Product categories come from STM (`ss2-storread` XPC) when entitled; never default
//! to `du`. Dev-only: `SS2_STORAGE_SNAPSHOT` or `artifacts/storage/stm-inject-swiftui.txt`
//! (inject-trapped AX projection). `SS2_STORAGE_ALLOW_DU=1` enables heuristic fallback.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use plist::Value;

use crate::prefs;
use crate::user_store::{output, output_bytes};
use crate::{Error, Result};

const CATEGORY_CACHE_TTL: Duration = Duration::from_secs(600);
const DU_TIMEOUT_FAST: Duration = Duration::from_secs(15);
const DU_TIMEOUT_HEAVY: Duration = Duration::from_secs(90);

static CATEGORY_SCAN_RUNNING: AtomicBool = AtomicBool::new(false);

/// Public category id (kebab) → Settings English row label.
pub const CATEGORIES: &[(&str, &str)] = &[
    ("applications", "Applications"),
    ("books", "Books"),
    ("developer", "Developer"),
    ("documents", "Documents"),
    ("icloud-drive", "iCloud Drive"),
    ("ios-files", "iOS Files"),
    ("mail", "Mail"),
    ("messages", "Messages"),
    ("music", "Music"),
    ("music-creation", "Music Creation"),
    ("photos", "Photos"),
    ("podcasts", "Podcasts"),
    ("trash", "Trash"),
    ("other-users", "Other Users & Shared"),
    ("macos", "macOS"),
    ("system-data", "System Data"),
];

fn storread_helper() -> Option<PathBuf> {
    crate::user_store::sidecar_helper(
        "SS2_STORREAD_HELPER",
        option_env!("SS2_STORREAD_HELPER"),
        "ss2-storread",
    )
}

/// Parse `ss2-storread` lines into category rows when XPC succeeds.
fn categories_from_storread(text: &str) -> Option<Vec<StorageCategory>> {
    let mut labels: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut sizes: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut order = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("category-label:") {
            if let Some((id, label)) = rest.split_once('=') {
                labels.insert(id.to_string(), label.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("category:") {
            if let Some((id, size)) = rest.split_once('=') {
                if !sizes.contains_key(id) {
                    order.push(id.to_string());
                }
                sizes.insert(id.to_string(), size.to_string());
            }
        }
    }
    if sizes.is_empty() {
        return None;
    }
    // `sendSidebarItems:` is ordered and dynamic; don't synthesize known-but-
    // absent rows from `CATEGORIES`.
    let mut out = Vec::new();
    for id in order {
        let label = labels.get(&id).cloned().or_else(|| {
            CATEGORIES
                .iter()
                .find(|(known_id, _)| *known_id == id.as_str())
                .map(|(_, label)| (*label).to_string())
        })?;
        let size = sizes.get(&id)?.clone();
        let bar_weight = parse_size_display_to_bytes(&size).unwrap_or(0) as f64;
        out.push(StorageCategory {
            id: id.clone(),
            label,
            size,
            bar_weight,
            separator_after: id == "trash",
        });
    }
    Some(out)
}

fn storread_output_with_timeout(helper: &Path, limit: Duration) -> Option<std::process::Output> {
    use std::process::Stdio;

    // Keep a Child handle so the deadline can stop and reap a stuck XPC helper.
    let mut child = Command::new(helper)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child.wait_with_output().ok()?;
                return status.success().then_some(output);
            }
            Ok(None) if started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn try_fetch_storread_categories() -> Option<Vec<StorageCategory>> {
    let helper = storread_helper()?;
    let out = storread_output_with_timeout(&helper, Duration::from_secs(12))?;
    categories_from_storread(&String::from_utf8_lossy(&out.stdout))
}

/// STM `CategoryRow-*` / extension id → public kebab id (inject-trapped 2026-12-09).
pub fn stm_raw_to_public_id(raw: &str) -> String {
    match raw {
        "Applications" => "applications".into(),
        "SACategoryIdentifierDocuments" => "documents".into(),
        "SACategoryIdentifieriCloudDrive" => "icloud-drive".into(),
        "SACategoryIdentifierTrash" => "trash".into(),
        "SACategoryIdentifierOtherUsers" => "other-users".into(),
        "SACategoryIdentifierSystem" => "macos".into(),
        "SACategoryIdentifierSystemData" => "system-data".into(),
        "SACategoryIdentifierMusicCreation" => "music-creation".into(),
        "com.apple.dt.Xcode" => "developer".into(),
        "com.apple.mail" => "mail".into(),
        "com.apple.MobileSMS" => "messages".into(),
        "com.apple.Photos" => "photos".into(),
        "com.apple.iBooksX" | "com.apple.iBooksX.DiskSpaceEfficiency" => "books".into(),
        "com.apple.STMExtension.Applications" => "applications".into(),
        "com.apple.STMExtension.Documents" => "documents".into(),
        other => other
            .strip_prefix("SACategoryIdentifier")
            .map(slug_stm_suffix)
            .unwrap_or_else(|| slug_stm_suffix(other)),
    }
}

fn slug_stm_suffix(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() || ch == '_' {
            out.push('-');
        }
    }
    out.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn parse_size_display_to_bytes(size: &str) -> Option<u64> {
    let size = size.trim();
    if size == "calculating…" || size == "—" {
        return None;
    }
    let parts: Vec<_> = size.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let num: f64 = parts[0].replace(',', "").parse().ok()?;
    let unit = parts[1];
    let mult = match unit {
        "bytes" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult) as u64)
}

fn ax_line_value(line: &str) -> Option<String> {
    let idx = line.find("value=")?;
    Some(line[idx + 6..].trim().to_string())
}

/// Parse inject SwiftUI dump (`CategoryRow-*` groups). Verification / dev snapshot only.
pub fn categories_from_inject_dump(text: &str) -> Option<Vec<StorageCategory>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let Some(suffix) = line.split("id=CategoryRow-").nth(1) else {
            i += 1;
            continue;
        };
        let raw_id = suffix.split_whitespace().next()?.trim();
        let public_id = stm_raw_to_public_id(raw_id);
        let mut label = String::new();
        let mut size = String::from("calculating…");
        let mut busy = false;
        let mut j = i + 1;
        while j < lines.len() && j < i + 18 && !lines[j].contains("id=CategoryRow-") {
            if lines[j].contains("AXBusyIndicator") {
                busy = true;
            }
            if let Some(v) = ax_line_value(lines[j]) {
                let is_size = v.contains(" GB")
                    || v.contains(" MB")
                    || v.contains(" TB")
                    || v.contains(" KB")
                    || v.ends_with("bytes");
                if is_size {
                    size = v;
                } else if label.is_empty()
                    && v != "Show Detail"
                    && !v.chars().all(|c| c.is_ascii_digit() || c == '.')
                {
                    label = v;
                }
            }
            j += 1;
        }
        if label.is_empty() {
            label = public_id.clone();
        }
        if busy && !size.contains("GB") && !size.contains("MB") && !size.contains("TB") {
            size = "calculating…".into();
        }
        let bar_weight = parse_size_display_to_bytes(&size).unwrap_or(0) as f64;
        let separator_after = public_id == "trash";
        out.push(StorageCategory {
            id: public_id,
            label,
            size,
            bar_weight,
            separator_after,
        });
        i = j;
    }
    (!out.is_empty()).then_some(out)
}

fn inject_snapshot_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SS2_STORAGE_SNAPSHOT") {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }
  let mut candidates = Vec::new();
  if let Ok(cwd) = std::env::current_dir() {
      candidates.push(cwd.join("artifacts/storage/stm-inject-swiftui.txt"));
  }
  if let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") {
      candidates.push(
          PathBuf::from(manifest).join("../../artifacts/storage/stm-inject-swiftui.txt"),
      );
  }
  for path in candidates {
      if let Ok(p) = path.canonicalize() {
          if p.exists() {
              return Some(p);
          }
      } else if path.exists() {
          return Some(path);
      }
  }
  None
}

fn try_load_inject_snapshot_categories() -> Option<Vec<StorageCategory>> {
    let path = inject_snapshot_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    categories_from_inject_dump(&text)
}

fn du_fallback_allowed() -> bool {
    std::env::var_os("SS2_STORAGE_ALLOW_DU").is_some_and(|v| v != "0")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageRecommendation {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    /// `on` / `off` / `run` (action button).
    pub state: String,
    pub action: String,
}

#[derive(Clone, Debug)]
pub struct StorageCategory {
    pub id: String,
    pub label: String,
    pub size: String,
    /// Bar / heavy categories only.
    pub bar_weight: f64,
    pub separator_after: bool,
}

#[derive(Clone, Debug)]
pub struct StorageBarSegment {
    pub label: String,
    pub share: f64,
    pub tint: &'static str,
}

#[derive(Clone, Debug)]
pub struct StorageStatus {
    pub volume_name: String,
    /// Settings line: `1.99 TB of 2 TB used`.
    pub usage_line: String,
    pub boot_used: String,
    pub boot_avail: String,
    pub boot_capacity: String,
    pub used_bytes: u64,
    pub capacity_bytes: u64,
    pub recommendations: Vec<StorageRecommendation>,
    pub categories: Vec<StorageCategory>,
    pub bar_segments: Vec<StorageBarSegment>,
    pub categories_pending: bool,
    /// `stm-xpc` | `inject-snapshot` | `approximate-fallback` | `stm-unavailable`
    pub categories_source: String,
}

struct CategoryCache {
    at: Instant,
    categories: Vec<StorageCategory>,
    source: String,
}

fn category_cache() -> &'static Mutex<Option<CategoryCache>> {
    static CACHE: OnceLock<Mutex<Option<CategoryCache>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn du_path_bytes(path: &Path, limit: Duration) -> Option<u64> {
    if !path.exists() {
        return None;
    }
    let arg = path.to_str()?;
    let out = output_bytes("/usr/bin/du", &["-sk", arg], limit)?;
    let line = String::from_utf8_lossy(&out);
    let kb = line
        .split_whitespace()
        .next()
        .and_then(|n| n.parse::<u64>().ok())?;
    Some(kb.saturating_mul(1024))
}

fn du_paths_bytes(paths: &[PathBuf], limit: Duration) -> Option<u64> {
    let mut total: u64 = 0;
    let mut any = false;
    for path in paths {
        if let Some(bytes) = du_path_bytes(path, limit) {
            total = total.saturating_add(bytes);
            any = true;
        }
    }
    any.then_some(total)
}

fn category_du_limit(id: &str) -> Duration {
    match id {
        "applications" | "documents" | "developer" | "photos" | "macos" | "system-data"
        | "other-users" => DU_TIMEOUT_HEAVY,
        _ => DU_TIMEOUT_FAST,
    }
}

fn write_category_cache(categories: Vec<StorageCategory>, source: &str) {
    if let Ok(mut guard) = category_cache().lock() {
        *guard = Some(CategoryCache {
            at: Instant::now(),
            categories,
            source: source.into(),
        });
    }
}

pub fn categories_scan_active() -> bool {
    CATEGORY_SCAN_RUNNING.load(Ordering::Acquire)
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        return format!("{:.2} TB", b / TB);
    }
    if b >= GB {
        return format!("{:.2} GB", b / GB);
    }
    if b >= MB {
        return format!("{:.1} MB", b / MB);
    }
    if b >= KB {
        return format!("{:.1} KB", b / KB);
    }
    format!("{bytes} bytes")
}

fn volume_summary() -> Result<(String, u64, u64, String, String, String)> {
    let text = output("/usr/sbin/diskutil", &["info", "-plist", "/"])
        .ok_or(Error::Unsupported("diskutil info failed"))?;
    let Value::Dictionary(dict) = Value::from_reader(Cursor::new(text.as_bytes()))
        .map_err(|e| Error::Plist(e.to_string()))?
    else {
        return Err(Error::Plist("diskutil plist root".into()));
    };
    let name = dict
        .get("VolumeName")
        .and_then(Value::as_string)
        .unwrap_or("Macintosh HD")
        .to_string();
    let capacity = dict
        .get("APFSContainerSize")
        .or_else(|| dict.get("TotalSize"))
        .or_else(|| dict.get("Size"))
        .and_then(Value::as_signed_integer)
        .unwrap_or(0)
        .max(0) as u64;
    let container_free = dict
        .get("APFSContainerFree")
        .or_else(|| dict.get("FreeSpace"))
        .and_then(Value::as_signed_integer)
        .unwrap_or(0)
        .max(0) as u64;
    let used = capacity.saturating_sub(container_free);
    let used_h = format_bytes(used);
    let cap_h = format_bytes(capacity);
    let usage_line = format!("{used_h} of {cap_h} used");
    Ok((name, used, capacity, usage_line, used_h, cap_h))
}

fn optimize_storage_on() -> bool {
    prefs::get_i32_app("com.apple.bird", "optimize-storage")
        .ok()
        .flatten()
        .map(|v| v != 0)
        .unwrap_or_else(|| {
            prefs::get_bool_app("com.apple.bird", "optimize-storage")
                .ok()
                .flatten()
                .unwrap_or(false)
        })
}

fn empty_trash_on() -> bool {
    prefs::get_bool_app("com.apple.finder", "FXRemoveOldTrashItems")
        .ok()
        .flatten()
        .unwrap_or(false)
}

fn store_in_icloud_active() -> bool {
    // Not `com.apple.bird` `optimize-storage` (that is Optimize Storage / TV). Trap
    // Desktop & Documents + Photos store keys before reporting `on`.
    false
}

fn recommendations() -> Vec<StorageRecommendation> {
    let icloud_on = store_in_icloud_active();
    let optimize_on = optimize_storage_on();
    let trash_on = empty_trash_on();
    vec![
        StorageRecommendation {
            id: "store-in-icloud",
            title: "Store in iCloud",
            detail: "Store all files, photos, and messages in iCloud and save space by keeping only recent files and optimized photos on this Mac when storage space is needed.",
            state: if icloud_on { "on".into() } else { "run".into() },
            action: if icloud_on {
                "—".into()
            } else {
                "Store in iCloud…".into()
            },
        },
        StorageRecommendation {
            id: "optimize-storage",
            title: "Optimize Storage",
            detail: "Save space by automatically removing movies and TV shows that you've already watched from this Mac.",
            state: if optimize_on { "on".into() } else { "off".into() },
            action: if optimize_on { "—".into() } else { "run".into() },
        },
        StorageRecommendation {
            id: "empty-trash-automatically",
            title: "Empty Trash automatically",
            detail: "Save space by automatically erasing items that have been in the Trash for more than 30 days.",
            state: if trash_on { "on".into() } else { "run".into() },
            action: if trash_on {
                "—".into()
            } else {
                "Turn On…".into()
            },
        },
    ]
}

fn category_paths(id: &str) -> Vec<PathBuf> {
    let h = home();
    match id {
        "applications" => vec![
            PathBuf::from("/Applications"),
            PathBuf::from("/System/Applications"),
            h.join("Applications"),
        ],
        "books" => vec![h.join("Library/Containers/com.apple.iBooksX/Data/Documents/Books")],
        "developer" => vec![h.join("Library/Developer")],
        "documents" => vec![h.join("Documents"), h.join("Desktop")],
        "icloud-drive" => vec![h.join("Library/Mobile Documents")],
        "ios-files" => vec![h.join("Library/Application Support/com.apple.mobileAssetDesktop")],
        "mail" => vec![h.join("Library/Mail")],
        "messages" => vec![h.join("Library/Messages")],
        "music" => vec![h.join("Music")],
        "music-creation" => vec![h.join("Library/Audio/Music Apps"), h.join("Music")],
        "photos" => {
            let mut paths = vec![h.join("Pictures")];
            if let Ok(entries) = std::fs::read_dir(h.join("Pictures")) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.ends_with(".photoslibrary") {
                        paths.push(entry.path());
                    }
                }
            }
            paths
        }
        "podcasts" => vec![h.join("Library/Group Containers/*.apple.podcasts")],
        "trash" => vec![h.join(".Trash")],
        "other-users" => vec![PathBuf::from("/Users")],
        "macos" => vec![PathBuf::from("/System")],
        "system-data" => vec![
            PathBuf::from("/private/var"),
            h.join("Library"),
        ],
        _ => Vec::new(),
    }
}

fn measure_category(id: &str, label: &str) -> StorageCategory {
    let paths: Vec<PathBuf> = category_paths(id)
        .into_iter()
        .filter(|p| p.exists())
        .collect();
    let bytes = if paths.is_empty() {
        None
    } else {
        du_paths_bytes(&paths, category_du_limit(id))
    };
    let size = bytes
        .map(format_bytes)
        .unwrap_or_else(|| "—".to_string());
    StorageCategory {
        id: id.into(),
        label: label.into(),
        size,
        bar_weight: bytes.unwrap_or(0) as f64,
        separator_after: id == "trash",
    }
}

fn run_incremental_category_scan() {
    if !du_fallback_allowed() {
        return;
    }
    let Ok((_, _, capacity, _, _, _)) = volume_summary() else {
        return;
    };
    let mut categories = placeholder_categories();
    write_category_cache(categories.clone(), "approximate-fallback");
    for &(id, label) in CATEGORIES {
        let measured = measure_category(id, label);
        if let Some(slot) = categories.iter_mut().find(|c| c.id == id) {
            *slot = measured;
        }
        write_category_cache(categories.clone(), "approximate-fallback");
    }
    let _ = capacity;
}

fn placeholder_categories() -> Vec<StorageCategory> {
    CATEGORIES
        .iter()
        .map(|(id, label)| StorageCategory {
            id: (*id).into(),
            label: (*label).into(),
            size: "calculating…".into(),
            bar_weight: 0.0,
            separator_after: *id == "trash",
        })
        .collect()
}

fn bar_segments(categories: &[StorageCategory], used_bytes: u64, capacity_bytes: u64) -> Vec<StorageBarSegment> {
    let mut weights: Vec<(&StorageCategory, &'static str)> = Vec::new();
    for cat in categories {
        let tint = match cat.id.as_str() {
            "documents" => "#e85d4f",
            "applications" => "#f5a623",
            "developer" => "#f7d154",
            "system-data" => "#b8b8b8",
            "macos" => "#9a9a9a",
            _ => continue,
        };
        if cat.bar_weight > 0.0 {
            weights.push((cat, tint));
        }
    }
    let cap = capacity_bytes.max(1) as f64;
    let mut segments = Vec::new();
    let mut bar_sum = 0.0f64;
    for (cat, tint) in weights {
        let share = (cat.bar_weight / cap).clamp(0.0, 1.0);
        if share > 0.001 {
            bar_sum += share;
            segments.push(StorageBarSegment {
                label: cat.label.clone(),
                share,
                tint,
            });
        }
    }
    let used_share = (used_bytes as f64 / cap).clamp(0.0, 1.0);
    let other_volumes = (used_share - bar_sum).max(0.0).min(0.35);
    if other_volumes > 0.01 {
        segments.push(StorageBarSegment {
            label: "Other Volumes".into(),
            share: other_volumes,
            tint: "#5a5a5a",
        });
    }
    segments
}

struct ScanGuard;

impl Drop for ScanGuard {
    fn drop(&mut self) {
        CATEGORY_SCAN_RUNNING.store(false, Ordering::Release);
    }
}

pub fn prefetch_categories() {
    if let Ok(guard) = category_cache().lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.at.elapsed() < CATEGORY_CACHE_TTL
                && entry.source != "stm-unavailable"
                && entry
                    .categories
                    .iter()
                    .all(|c| c.size != "calculating…")
            {
                return;
            }
        }
    }
    if let Some(snap) = try_load_inject_snapshot_categories() {
        write_category_cache(snap, "inject-snapshot");
        return;
    }
    if let Some(stm) = try_fetch_storread_categories() {
        write_category_cache(stm, "stm-xpc");
        return;
    }
    if !du_fallback_allowed() {
        write_category_cache(placeholder_categories(), "stm-unavailable");
        return;
    }
    if CATEGORY_SCAN_RUNNING
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    std::thread::spawn(|| {
        let _guard = ScanGuard;
        run_incremental_category_scan();
    });
}

pub fn refresh_categories(force: bool) -> Result<Vec<StorageCategory>> {
    if force {
        prefetch_categories();
    } else {
        prefetch_categories();
    }
    let guard = category_cache().lock().map_err(|_| Error::Unsupported("cache lock"))?;
    Ok(guard
        .as_ref()
        .map(|entry| entry.categories.clone())
        .unwrap_or_else(placeholder_categories))
}

pub fn get() -> Result<StorageStatus> {
    prefetch_categories();
    let (volume_name, used_bytes, capacity_bytes, usage_line, boot_used, boot_capacity) =
        volume_summary()?;
    let boot_avail = format_bytes(capacity_bytes.saturating_sub(used_bytes));
    let recommendations = recommendations();
    let scan_active = categories_scan_active();
    let (categories, categories_pending, categories_source) = {
        let guard = category_cache().lock().map_err(|_| Error::Unsupported("cache lock"))?;
        let (cats, source) = guard
            .as_ref()
            .map(|entry| (entry.categories.clone(), entry.source.clone()))
            .unwrap_or_else(|| (placeholder_categories(), "stm-unavailable".into()));
        let pending = scan_active
            || source == "stm-unavailable"
            || cats.iter().any(|c| c.size == "calculating…");
        (cats, pending, source)
    };
    let bar_segments = bar_segments(&categories, used_bytes, capacity_bytes);
    Ok(StorageStatus {
        volume_name,
        usage_line,
        boot_used,
        boot_avail,
        boot_capacity,
        used_bytes,
        capacity_bytes,
        recommendations,
        categories,
        bar_segments,
        categories_pending,
        categories_source,
    })
}

fn set_optimize_storage(on: bool) -> Result<()> {
    prefs::set_i32_app("com.apple.bird", "optimize-storage", if on { 1 } else { 0 })?;
    let _ = crate::notify::post("com.apple.bird");
    Ok(())
}

fn set_empty_trash(on: bool) -> Result<()> {
    prefs::set_bool_app("com.apple.finder", "FXRemoveOldTrashItems", on)?;
    let _ = crate::notify::post("com.apple.finder");
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "optimize-storage" => set_optimize_storage(next == "on" || next == "run"),
        "empty-trash-automatically" => set_empty_trash(next == "on" || next == "run"),
        "store-in-icloud" => open_storage_pane(next),
        id if id.starts_with("recommendation:") => {
            let token = id.strip_prefix("recommendation:").unwrap_or(id);
            apply_field(token, next)
        }
        "all-volumes" => open_storage_pane(next),
        id if id.starts_with("category:") => open_storage_pane(next),
        _ => Err(Error::Unsupported("storage field")),
    }
}

fn open_storage_pane(next: &str) -> Result<()> {
    if next != "run" {
        return Err(Error::Unsupported("storage action expects run"));
    }
    let url = "x-apple.systempreferences:com.apple.settings.Storage";
    Command::new("/usr/bin/open")
        .args(["-b", "com.apple.systempreferences", url])
        .status()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inject_dump_parses_category_rows() {
        let sample = r#"
                AX role=AXGroup id=CategoryRow-SACategoryIdentifierDocuments
                  AX role=AXStaticText value=Documents
                  AX role=AXStaticText value=816.97 GB
                AX role=AXGroup id=CategoryRow-SACategoryIdentifierTrash
                  AX role=AXStaticText value=Trash
                  AX role=AXStaticText value=86.6 MB
        "#;
        let cats = categories_from_inject_dump(sample).expect("parse");
        assert_eq!(cats.len(), 2);
        assert_eq!(cats[0].id, "documents");
        assert_eq!(cats[0].size, "816.97 GB");
        assert_eq!(cats[1].id, "trash");
        assert!(cats[1].separator_after);
    }

    #[test]
    fn stm_raw_id_maps_public_kebab() {
        assert_eq!(
            stm_raw_to_public_id("SACategoryIdentifierDocuments"),
            "documents"
        );
        assert_eq!(stm_raw_to_public_id("com.apple.dt.Xcode"), "developer");
    }
}
