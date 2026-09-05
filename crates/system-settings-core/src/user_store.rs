//! Shared user-domain plist readers and short-TTL helper/profiler caches.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const PLIST_TTL: Duration = Duration::from_millis(750);
const PROFILER_TTL: Duration = Duration::from_secs(8);
const COMMAND_TTL: Duration = Duration::from_millis(750);
const HELPER_TIMEOUT: Duration = Duration::from_secs(3);
const PROFILER_TIMEOUT: Duration = Duration::from_secs(8);

fn plist_cache() -> &'static Mutex<HashMap<String, (Instant, plist::Dictionary)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, plist::Dictionary)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn profiler_cache() -> &'static Mutex<HashMap<String, (Instant, Vec<u8>)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, Vec<u8>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn command_cache() -> &'static Mutex<HashMap<String, (Instant, String)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn home_plist(domain: &str) -> Option<plist::Dictionary> {
    if let Ok(guard) = plist_cache().lock() {
        if let Some((at, dict)) = guard.get(domain) {
            if at.elapsed() < PLIST_TTL {
                return Some(dict.clone());
            }
        }
    }
    let home = std::env::var_os("HOME")?;
    let dict = plist::Value::from_file(
        PathBuf::from(home)
            .join("Library/Preferences")
            .join(format!("{domain}.plist")),
    )
    .ok()
    .and_then(plist::Value::into_dictionary)?;
    if let Ok(mut guard) = plist_cache().lock() {
        guard.insert(domain.to_string(), (Instant::now(), dict.clone()));
    }
    Some(dict)
}

pub fn invalidate_home_plist(domain: &str) {
    if let Ok(mut guard) = plist_cache().lock() {
        guard.remove(domain);
    }
}

pub fn bool_key(dictionary: &plist::Dictionary, key: &str, default: bool) -> bool {
    dictionary
        .get(key)
        .and_then(plist::Value::as_boolean)
        .unwrap_or(default)
}

#[allow(dead_code)]
pub fn i64_key(dictionary: &plist::Dictionary, key: &str, default: i64) -> i64 {
    dictionary
        .get(key)
        .and_then(plist::Value::as_signed_integer)
        .unwrap_or(default)
}

pub fn string_key(dictionary: &plist::Dictionary, key: &str, default: &str) -> String {
    dictionary
        .get(key)
        .and_then(plist::Value::as_string)
        .unwrap_or(default)
        .to_owned()
}

/// Run a helper and collect stdout. Helpers that never return (sfltool dumpbtm
/// under a sandboxed parent, softwareupdate waiting on network) must not block
/// the Slint seed path. Identical GET commands reuse stdout for `COMMAND_TTL`.
pub fn output(program: &str, args: &[&str]) -> Option<String> {
    let key = format!("{program}\0{}", args.join("\0"));
    if let Ok(guard) = command_cache().lock() {
        if let Some((at, text)) = guard.get(&key) {
            if at.elapsed() < COMMAND_TTL {
                return Some(text.clone());
            }
        }
    }
    let text = output_bytes(program, args, HELPER_TIMEOUT)
        .map(|buf| String::from_utf8_lossy(&buf).into_owned())?;
    if let Ok(mut guard) = command_cache().lock() {
        guard.insert(key, (Instant::now(), text.clone()));
    }
    Some(text)
}

pub fn output_bytes(program: &str, args: &[&str], timeout: Duration) -> Option<Vec<u8>> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let buf = reader.join().ok()?;
                return status.success().then_some(buf);
            }
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(2));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    }
}

/// `system_profiler <type> -xml` with a few-second TTL so pane hops don't
/// respawn the profiler (tens of seconds on a cold cache).
pub fn system_profiler_xml(data_type: &str) -> Option<Vec<u8>> {
    if let Ok(guard) = profiler_cache().lock() {
        if let Some((at, bytes)) = guard.get(data_type) {
            if at.elapsed() < PROFILER_TTL {
                return Some(bytes.clone());
            }
        }
    }
    let bytes = output_bytes(
        "/usr/sbin/system_profiler",
        &[data_type, "-xml"],
        PROFILER_TIMEOUT,
    )?;
    if let Ok(mut guard) = profiler_cache().lock() {
        guard.insert(data_type.to_string(), (Instant::now(), bytes.clone()));
    }
    Some(bytes)
}

/// Sidecar written by `build.rs` (`cargo:rustc-env`) or installed next to the
/// client. `compiled` is `option_env!("SS2_*_HELPER")` so crate2nix can
/// compile this crate without running that script.
pub fn sidecar_helper(
    runtime_env: &str,
    compiled: Option<&str>,
    relative: &str,
) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(runtime_env) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(compiled) = compiled.filter(|path| !path.is_empty()) {
        let path = Path::new(compiled);
        if path.is_file() {
            return Some(path.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let next = dir.join(relative);
            if next.is_file() {
                return Some(next);
            }
        }
    }
    None
}
