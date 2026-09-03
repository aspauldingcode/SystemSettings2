//! Preference-write listener + recursive AppKit view dump for System Settings RE.
//! Discovery only — not the product apply path. Requires SIP off + successful insert.

use std::ffi::{CStr, CString};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::raw::{c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

type CFTypeRef = *const c_void;
type CFStringRef = CFTypeRef;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFPreferencesSetAppValue(key: CFStringRef, value: CFTypeRef, application_id: CFStringRef);
    fn CFStringGetCStringPtr(the_string: CFStringRef, encoding: u32) -> *const c_char;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
}

extern "C" {
    fn ss2_dump_views_to_file(path: *const c_char, label: *const c_char) -> i32;
}

const UTF8: u32 = 0x0800_0100;
static DUMP_THREAD: AtomicBool = AtomicBool::new(false);

fn cf_str(s: CFStringRef) -> String {
    if s.is_null() {
        return "<null>".into();
    }
    unsafe {
        let p = CFStringGetCStringPtr(s, UTF8);
        if !p.is_null() {
            return CStr::from_ptr(p).to_string_lossy().into_owned();
        }
        let mut buf = [0i8; 256];
        if CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) != 0 {
            return CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
        }
    }
    "<cfstring>".into()
}

fn log_line(line: &str) {
    let path = std::env::var("SS2_HOOK_LOG").unwrap_or_else(|_| "/tmp/ss2-hook.log".into());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

fn dump_dir() -> PathBuf {
    std::env::var_os("SS2_VIEW_DUMP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/ss2-view-dumps"))
}

fn request_path() -> PathBuf {
    std::env::var_os("SS2_VIEW_DUMP_REQUEST")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/ss2-dump.request"))
}

fn run_dump(label: &str) {
    let dir = dump_dir();
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{safe}-{stamp}.txt"));
    let c_path = CString::new(path.to_string_lossy().as_bytes()).unwrap_or_default();
    let c_label = CString::new(label).unwrap_or_default();
    let rc = unsafe { ss2_dump_views_to_file(c_path.as_ptr(), c_label.as_ptr()) };
    log_line(&format!(
        "view-dump label={label} path={} rc={rc}",
        path.display()
    ));
}

fn dump_watcher() {
    if DUMP_THREAD.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(|| {
        // Let NSApp finish launching.
        thread::sleep(Duration::from_secs(2));
        run_dump("boot");
        let req = request_path();
        let mut last = String::new();
        loop {
            if let Ok(body) = std::fs::read_to_string(&req) {
                let label = body.trim();
                if !label.is_empty() && label != last {
                    last = label.to_string();
                    // Settle UI after navigation.
                    thread::sleep(Duration::from_millis(800));
                    run_dump(&last);
                    let _ = std::fs::remove_file(&req);
                }
            }
            thread::sleep(Duration::from_millis(250));
        }
    });
}

#[allow(dead_code)]
#[no_mangle]
pub unsafe extern "C" fn CFPreferencesSetAppValue_hooked(
    key: CFStringRef,
    value: CFTypeRef,
    application_id: CFStringRef,
) {
    log_line(&format!(
        "CFPreferencesSetAppValue key={} app={}",
        cf_str(key),
        cf_str(application_id)
    ));
    CFPreferencesSetAppValue(key, value, application_id);
}

#[used]
#[link_section = "__DATA,__mod_init_func"]
static INIT: extern "C" fn() = init;

extern "C" fn init() {
    log_line(&format!(
        "ss2-hook loaded pid={} exe={:?}",
        std::process::id(),
        std::env::current_exe()
    ));
    dump_watcher();
}
