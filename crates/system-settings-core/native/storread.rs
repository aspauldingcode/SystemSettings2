//! Read General → Storage from `com.apple.StorageManagement.Service` (same XPC as Settings).
//!
//! Usage:
//!   ss2-storread          # volume + sidebar categories + recommendations (stdout key=value)

#[path = "objc_rt.rs"]
mod objc_rt;

use objc_rt::*;
use std::ffi::{c_char, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

extern "C" {
    fn objc_getProtocol(name: *const c_char) -> Id;
    fn class_addProtocol(cls: Class, protocol: Id) -> i8;
}

const WAIT_SECS: f64 = 45.0;

static GOT_SIDEBAR: AtomicBool = AtomicBool::new(false);
static GOT_RECS: AtomicBool = AtomicBool::new(false);
static SESSION_DONE: AtomicBool = AtomicBool::new(false);

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

fn extension_id_slug(raw: &str) -> String {
    let tail = raw.rsplit('.').next().unwrap_or(raw);
    let lower = tail.to_ascii_lowercase();
    lower
        .replace("stmextension.", "")
        .replace("storageextension", "")
        .replace("storagemanagementextension", "")
        .replace('_', "-")
}

fn public_category_id(item: Id) -> String {
    for key in [
        "extensionIdentifier",
        "categoryIdentifier",
        "identifier",
        "alternateIdentifier",
    ] {
        let v = value_for_key(item, key);
        if !v.is_null() {
            let s = nsstring_utf8(v);
            if !s.is_empty() {
                return map_extension_to_public(&s);
            }
        }
    }
    let name = nsstring_utf8(unsafe { msg0(item, "localizedName") });
    slug_label(&name)
}

fn slug_label(name: &str) -> String {
    name.to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else if c == '&' { '-' } else if c.is_whitespace() { '-' } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn map_extension_to_public(ext: &str) -> String {
    match ext {
        "com.apple.STMExtension.Applications" => "applications".into(),
        "com.apple.iBooksX.DiskSpaceEfficiency" | "com.apple.iBooksX" => "books".into(),
        "com.apple.STMExtension.Developer" => "developer".into(),
        "com.apple.STMExtension.Documents" => "documents".into(),
        "com.apple.icloud.drive.StorageManagement"
        | "com.apple.CloudDocsDaemon.StorageManagement"
        | "com.apple.STMExtension.CloudFiles" => "icloud-drive".into(),
        "com.apple.STMExtension.iOSFiles" => "ios-files".into(),
        "com.apple.STMExtension.Mail" => "mail".into(),
        "com.apple.messages.StorageManagementExtension" => "messages".into(),
        "com.apple.Music.MusicStorageExtension" => "music".into(),
        "com.apple.STMExtension.GarageBand" => "music-creation".into(),
        "com.apple.Photos.StorageManagementExtension" => "photos".into(),
        "com.apple.podcasts.MacPodcastsStorageExtension" => "podcasts".into(),
        "com.apple.STMExtension.Trash" => "trash".into(),
        "com.apple.STMExtension.OtherUsers" => "other-users".into(),
        "SACategoryIdentifierSystem" => "macos".into(),
        "SACategoryIdentifierSystemData" => "system-data".into(),
        other => extension_id_slug(other),
    }
}

fn format_bytes(bytes: i64) -> String {
    if bytes < 0 {
        return "—".into();
    }
    const KB: f64 = 1024.0;
    const GB: f64 = KB * KB * KB;
    const TB: f64 = GB * KB;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} bytes")
    }
}

fn item_bytes(item: Id) -> i64 {
    // Frida-trapped `STMInfoSidebarItem` (Storage.appex 2026-12-09): `size`, not `bytesUsed`.
    if responds(item, "size") {
        let raw = unsafe { msg0(item, "size") };
        if !raw.is_null() {
            if is_kind(raw, "NSNumber") {
                return unsafe { msg0_i(raw, "longLongValue") as i64 };
            }
            if is_kind(raw, "NSString") {
                return parse_size_display_to_i64(&nsstring_utf8(raw));
            }
        }
    }
    if responds(item, "bytesUsed") {
        return unsafe { msg0_i(item, "bytesUsed") as i64 };
    }
    let v = value_for_key(item, "bytesUsed");
    if !v.is_null() {
        return unsafe { msg0_i(v, "longLongValue") as i64 };
    }
    -1
}

fn parse_size_display_to_i64(s: &str) -> i64 {
    let s = s.trim();
    if s.is_empty() || s == "calculating…" || s == "—" {
        return -1;
    }
    let parts: Vec<_> = s.split_whitespace().collect();
    if parts.len() < 2 {
        return -1;
    }
    let n: f64 = parts[0].parse().unwrap_or(-1.0);
    if n < 0.0 {
        return -1;
    }
    let unit = parts[1].to_ascii_uppercase();
    let mult = match unit.as_str() {
        "TB" => 1024_f64.powi(4),
        "GB" => 1024_f64.powi(3),
        "MB" => 1024_f64.powi(2),
        "KB" => 1024_f64,
        "BYTES" => 1.0,
        _ => return -1,
    };
    (n * mult) as i64
}

fn item_fully_sized(item: Id) -> bool {
    if responds(item, "isFullySized") {
        return unsafe { msg0_bool(item, "isFullySized") };
    }
    item_bytes(item) >= 0
}

fn item_localized_name(item: Id) -> String {
    if responds(item, "localizedTitle") {
        let s = nsstring_utf8(unsafe { msg0(item, "localizedTitle") });
        if !s.is_empty() {
            return s;
        }
    }
    nsstring_utf8(unsafe { msg0(item, "localizedName") })
}

unsafe extern "C" fn reply_send_sidebar(_this: Id, _cmd: Sel, items: Id) {
    let _ = _this;
    if items.is_null() {
        return;
    }
    let n = array_count(items);
    for i in 0..n {
        let item = array_at(items, i);
        if item.is_null() {
            continue;
        }
        let id = public_category_id(item);
        let label = item_localized_name(item);
        let bytes = item_bytes(item);
        let sized = item_fully_sized(item);
        let size = if sized && bytes >= 0 {
            format_bytes(bytes)
        } else {
            "calculating…".into()
        };
        println!(
            "category:{}={}",
            id,
            if size == "calculating…" {
                "calculating…".to_string()
            } else {
                size
            }
        );
        println!("category-label:{}={label}", id);
        println!("category-bytes:{}={bytes}", id);
        println!("category-sized:{}={}", id, on_off(sized));
    }
    GOT_SIDEBAR.store(true, Ordering::Release);
    maybe_finish();
}

unsafe extern "C" fn reply_send_volume_categories(
    _this: Id,
    _cmd: Sel,
    categories: Id,
    mount: Id,
) {
    let _ = (_this, _cmd);
    if !mount.is_null() {
        let path = nsstring_utf8(msg0(mount, "path"));
        if !path.is_empty() {
            println!("mount-path={path}");
        }
    }
    if categories.is_null() {
        return;
    }
    let n = array_count(categories);
    for i in 0..n {
        let cat = array_at(categories, i);
        if cat.is_null() {
            continue;
        }
        let name = nsstring_utf8(msg0(cat, "localizedName"));
        let bytes = if responds(cat, "bytesUsed") {
            msg0_i(cat, "bytesUsed") as i64
        } else {
            -1
        };
        if !name.is_empty() {
            println!("bar:{}={}", slug_label(&name), format_bytes(bytes));
        }
    }
}

unsafe extern "C" fn reply_send_recommendations(
    _this: Id,
    _cmd: Sel,
    complete: Id,
    incomplete: Id,
    optimise_subs: Id,
) {
    let _ = _this;
    dump_recommendation_set(complete, "on");
    dump_recommendation_set(incomplete, "off");
    dump_recommendation_set(optimise_subs, "sub");
    GOT_RECS.store(true, Ordering::Release);
    maybe_finish();
}

unsafe fn dump_recommendation_set(set: Id, default_state: &str) {
    if set.is_null() {
        return;
    }
    if is_kind(set, "NSDictionary") {
        // Keys are recommendation identifiers.
        let keys = msg0(set, "allKeys");
        let n = array_count(keys);
        for i in 0..n {
            let key = array_at(keys, i);
            let id = nsstring_utf8(key);
            if id.is_empty() {
                continue;
            }
            println!("recommendation:{}={default_state}", slug_recommendation_id(&id));
        }
        return;
    }
    if is_kind(set, "NSArray") {
        let n = array_count(set);
        for i in 0..n {
            let rec = array_at(set, i);
            if rec.is_null() {
                continue;
            }
            let id = recommendation_id(rec);
            if id.is_empty() {
                continue;
            }
            println!("recommendation:{}={default_state}", slug_recommendation_id(&id));
        }
    }
}

unsafe fn recommendation_id(rec: Id) -> String {
    for key in ["recommendationIdentifier", "identifier", "alternateIdentifier"] {
        if responds(rec, key) {
            let s = nsstring_utf8(msg0(rec, key));
            if !s.is_empty() {
                return s;
            }
        }
        let v = value_for_key(rec, key);
        if !v.is_null() {
            let s = nsstring_utf8(v);
            if !s.is_empty() {
                return s;
            }
        }
    }
    nsstring_utf8(msg0(rec, "description"))
}

fn slug_recommendation_id(id: &str) -> String {
    match id {
        "RECOMMENDATION_UPGRADE_STORAGE_MESSAGE_GENERIC" => "store-in-icloud".into(),
        "SPCloudServiceIdentifieriCloudDesktopAndDocuments"
        | "SPCloudServiceIdentifieriCloudPhotoLibrary"
        | "optimize-icloud-home"
        | "optimize-icloud-photos" => id
            .replace("SPCloudServiceIdentifier", "")
            .replace("iCloud", "icloud-")
            .to_ascii_lowercase()
            .replace("icloud-desktopanddocuments", "optimize-icloud-home")
            .replace("icloud-photolibrary", "optimize-icloud-photos"),
        other if other.contains("optimize-storage") => "optimize-storage".into(),
        other if other.contains("Trash") || other.contains("trash") => {
            "empty-trash-automatically".into()
        }
        other => slug_label(other),
    }
}

fn maybe_finish() {
    if GOT_SIDEBAR.load(Ordering::Acquire) {
        SESSION_DONE.store(true, Ordering::Release);
    }
}

unsafe extern "C" fn supports_secure_coding(_cls: Class, _cmd: Sel) -> i8 {
    1
}

unsafe extern "C" fn init_with_coder(this: Id, _cmd: Sel, _coder: Id) -> Id {
    this
}

unsafe extern "C" fn encode_with_coder(_this: Id, _cmd: Sel, _coder: Id) {}

fn register_reply_class() -> Class {
    let existing = class("SS2StorageMainReply");
    if !existing.is_null() {
        return existing;
    }
    let name = CString::new("SS2StorageMainReply").unwrap();
    let cls = unsafe { objc_allocateClassPair(class("NSObject"), name.as_ptr(), 0) };
    unsafe {
        let add = |sel_name: &str, imp: *const (), enc: &str| {
            let enc = CString::new(enc).unwrap();
            class_addMethod(cls, sel(sel_name), imp as *const _, enc.as_ptr());
        };
        let meta = object_getClass(cls as Id);
        let enc_sc = CString::new("B16@0:8").unwrap();
        class_addMethod(
            meta,
            sel("supportsSecureCoding"),
            supports_secure_coding as *const _,
            enc_sc.as_ptr(),
        );
        add(
            "initWithCoder:",
            init_with_coder as *const (),
            "@24@0:8@16",
        );
        add(
            "encodeWithCoder:",
            encode_with_coder as *const (),
            "v24@0:8@16",
        );
        add(
            "sendSidebarItems:",
            reply_send_sidebar as *const (),
            "v@:@",
        );
        add(
            "sendVolumeCategories:forVolumeMountPath:",
            reply_send_volume_categories as *const (),
            "v@:@@",
        );
        add(
            "sendRecommendations:incompleteRecommendations:optimiseStorageSubRecommendations:",
            reply_send_recommendations as *const (),
            "v@:@@@",
        );
        for proto in ["NSSecureCoding", "STMServiceMainReplyHandler"] {
            let name = CString::new(proto).unwrap();
            let p = objc_getProtocol(name.as_ptr());
            if !p.is_null() {
                class_addProtocol(cls, p);
            }
        }
        objc_registerClassPair(cls);
    }
    cls
}

fn load_protocols() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        load("/System/Library/PrivateFrameworks/StorageManagement.framework/StorageManagement");
        load(
            "/System/Library/PrivateFrameworks/StorageManagement.framework/PlugIns/StorageManagementService",
        );
    });
}

fn print_volume_header() {
    let text = match std::process::Command::new("/usr/sbin/diskutil")
        .args(["info", "-plist", "/"])
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return,
    };
    let _ = text;
    let mut volume_name = "Macintosh HD".to_string();
    let mut capacity: u64 = 0;
    let mut free: u64 = 0;
    if let Ok(out) = std::process::Command::new("/usr/sbin/diskutil")
        .args(["info", "/"])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("   Volume Name:") {
                volume_name = rest.trim().to_string();
            }
            if let Some(rest) = line.strip_prefix("   Container Total Space:") {
                capacity = parse_diskutil_size(rest.trim());
            }
            if let Some(rest) = line.strip_prefix("   Container Free Space:") {
                free = parse_diskutil_size(rest.trim());
            }
        }
    }
    let used = capacity.saturating_sub(free);
    println!("volume-name={volume_name}");
    println!(
        "usage-line={} of {} used",
        format_bytes(used as i64),
        format_bytes(capacity as i64)
    );
    println!("used-bytes={used}");
    println!("capacity-bytes={capacity}");
}

fn parse_diskutil_size(s: &str) -> u64 {
    let parts: Vec<_> = s.split_whitespace().collect();
    if parts.len() < 2 {
        return 0;
    }
    let num: f64 = parts[0].replace(',', "").parse().unwrap_or(0.0);
    let unit = parts[1];
    let mult = match unit {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (num * mult) as u64
}

unsafe extern "C" fn monitor_started(_block: *mut objc_rt::Block<()>) {
    let _ = _block;
}

fn run_session() -> i32 {
    load_protocols();
    print_volume_header();

    let proto_name = CString::new("STMServiceProtocol").unwrap();
    let proto = unsafe { objc_getProtocol(proto_name.as_ptr()) };
    if proto.is_null() {
        errln("STMServiceProtocol missing (load StorageManagementService)");
        return 2;
    }

    let mach = nsstring("com.apple.StorageManagement.Service");
    let conn = unsafe {
        let alloc = msg0(class("NSXPCConnection") as Id, "alloc");
        msg2(alloc, "initWithMachServiceName:options:", mach, 0u64)
    };
    if conn.is_null() {
        errln("NSXPCConnection init failed");
        return 2;
    }

    let iface = unsafe {
        msg1(
            class("NSXPCInterface") as Id,
            "interfaceWithProtocol:",
            proto,
        )
    };
    if iface.is_null() {
        errln("NSXPCInterface missing");
        return 2;
    }
    let reply_proto = unsafe {
        objc_getProtocol(CString::new("STMServiceMainReplyHandler").unwrap().as_ptr())
    };
    let reply_iface = if reply_proto.is_null() {
        NIL
    } else {
        unsafe {
            msg1(
                class("NSXPCInterface") as Id,
                "interfaceWithProtocol:",
                reply_proto,
            )
        }
    };
    let reply = alloc_init(register_reply_class());
    unsafe {
        msg_void1(conn, "setRemoteObjectInterface:", iface);
        if !reply_iface.is_null() {
            msg_void1(conn, "setExportedInterface:", reply_iface);
            msg_void1(conn, "setExportedObject:", reply);
        }
        msg_void0(conn, "resume");
    }

    let proxy = unsafe { msg0(conn, "remoteObjectProxy") };
    if proxy.is_null() {
        errln("remoteObjectProxy failed");
        return 2;
    }

    unsafe {
        if !reply.is_null() {
            msg_void1(proxy, "setMainReplyHandler:", reply);
        }
        if responds(proxy, "setRecommendationsReplyHandler:") {
            msg_void1(proxy, "setRecommendationsReplyHandler:", reply);
        }
        let sig = CStr::from_bytes_with_nul(b"v@?16\0").unwrap();
        let done = stack_block(monitor_started as *const _, sig, ());
        msg_void1(proxy, "startMonitoringWithCompletionHandler:", block_id(&done));
    }

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(WAIT_SECS);
    while std::time::Instant::now() < deadline {
        if SESSION_DONE.load(Ordering::Acquire) {
            break;
        }
        runloop_spin(0.1);
    }

    if !GOT_SIDEBAR.load(Ordering::Acquire) {
        errln("timeout waiting for sendSidebarItems");
        return 3;
    }
    0
}

fn main() {
    let code = run_session();
    std::process::exit(code);
}