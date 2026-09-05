//! General hub. Hosted children are wave 8; About fields match Settings → About.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::sip;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostedPane {
    pub id: &'static str,
    pub title: &'static str,
    pub bundle: &'static str,
}

/// Live AX order on 26.5.1 (25F80). Info.plist `hosted_bundles` is 13;
/// Tahoe also injects AutoFill & Passwords. Titles from the hub, not CFBundleName.
pub const HOSTED: &[HostedPane] = &[
    HostedPane {
        id: "about",
        title: "About",
        bundle: "com.apple.SystemProfiler.AboutExtension",
    },
    HostedPane {
        id: "software-update",
        title: "Software Update",
        bundle: "com.apple.Software-Update-Settings.extension",
    },
    HostedPane {
        id: "storage",
        title: "Storage",
        bundle: "com.apple.settings.Storage",
    },
    HostedPane {
        id: "coverage",
        title: "AppleCare & Warranty",
        bundle: "com.apple.Coverage-Settings.extension",
    },
    HostedPane {
        id: "airdrop-handoff",
        title: "AirDrop & Continuity",
        bundle: "com.apple.AirDrop-Handoff-Settings.extension",
    },
    HostedPane {
        id: "autofill-passwords",
        title: "AutoFill & Passwords",
        bundle: "com.apple.Passwords-Settings.extension",
    },
    HostedPane {
        id: "date-time",
        title: "Date & Time",
        bundle: "com.apple.Date-Time-Settings.extension",
    },
    HostedPane {
        id: "language-region",
        title: "Language & Region",
        bundle: "com.apple.Localization-Settings.extension",
    },
    HostedPane {
        id: "login-items",
        title: "Login Items & Extensions",
        bundle: "com.apple.LoginItems-Settings.extension",
    },
    HostedPane {
        id: "sharing",
        title: "Sharing",
        bundle: "com.apple.Sharing-Settings.extension",
    },
    HostedPane {
        id: "startup-disk",
        title: "Startup Disk",
        bundle: "com.apple.Startup-Disk-Settings.extension",
    },
    HostedPane {
        id: "time-machine",
        title: "Time Machine",
        bundle: "com.apple.Time-Machine-Settings.extension",
    },
    HostedPane {
        id: "profiles",
        title: "Device Management",
        bundle: "com.apple.Profiles-Settings.extension",
    },
    HostedPane {
        id: "transfer-reset",
        title: "Transfer or Reset",
        bundle: "com.apple.Transfer-Reset-Settings.extension",
    },
];

/// Fields shown on System Settings → General → About (read-only for wave 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    /// `scutil --get ComputerName` — About "Name".
    pub name: String,
    /// Marketing family — About hero "MacBook Air".
    pub model_name: String,
    /// Config line under the hero — About "M1, 2020".
    pub model_year: String,
    /// `hw.model` — MacBookAir10,1 (not shown on About by default).
    pub model_id: String,
    /// About "Chip".
    pub chip: String,
    /// About "Memory" (e.g. `16 GB`).
    pub memory: String,
    /// About "Serial number".
    pub serial: String,
    /// About "macOS Tahoe".
    pub os_name: String,
    /// About "Version 26.5.1" → product version only.
    pub os_version: String,
    /// `kern.osversion` / ProductBuildVersion.
    pub build: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct General {
    pub sip: String,
    pub about: About,
}

fn sysctl(name: &str) -> String {
    let mut buf = [0u8; 256];
    let mut len = buf.len();
    let cname = std::ffi::CString::new(name).unwrap_or_default();
    let rc = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            buf.as_mut_ptr() as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 || len == 0 {
        return "?".into();
    }
    let end = buf
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(len.min(buf.len()));
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

fn sysctl_u64(name: &str) -> Option<u64> {
    let mut val: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    let cname = std::ffi::CString::new(name).ok()?;
    let rc = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            &mut val as *mut u64 as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return None;
    }
    Some(val)
}

fn format_memory_gb() -> String {
    let Some(bytes) = sysctl_u64("hw.memsize") else {
        return "?".into();
    };
    let gb = ((bytes as f64) / (1024.0 * 1024.0 * 1024.0)).round() as u64;
    format!("{gb} GB")
}

fn computer_name_cache() -> &'static Mutex<Option<(Instant, String)>> {
    static NAME: OnceLock<Mutex<Option<(Instant, String)>>> = OnceLock::new();
    NAME.get_or_init(|| Mutex::new(None))
}

fn computer_name() -> String {
    if let Ok(guard) = computer_name_cache().lock() {
        if let Some((at, name)) = guard.as_ref() {
            if at.elapsed() < Duration::from_millis(800) {
                return name.clone();
            }
        }
    }
    let name = computer_name_uncached();
    if let Ok(mut guard) = computer_name_cache().lock() {
        *guard = Some((Instant::now(), name.clone()));
    }
    name
}

fn invalidate_computer_name() {
    if let Ok(mut guard) = computer_name_cache().lock() {
        *guard = None;
    }
}

fn computer_name_uncached() -> String {
    Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            } else {
                None
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "?".into())
}

fn system_version() -> (String, String) {
    let path = PathBuf::from("/System/Library/CoreServices/SystemVersion.plist");
    let Ok(bytes) = std::fs::read(&path) else {
        return (sysctl("kern.osproductversion"), sysctl("kern.osversion"));
    };
    let Ok(v) = plist::Value::from_reader(std::io::Cursor::new(bytes)) else {
        return (sysctl("kern.osproductversion"), sysctl("kern.osversion"));
    };
    let dict = v.as_dictionary();
    let ver = dict
        .and_then(|d| {
            d.get("ProductUserVisibleVersion")
                .or_else(|| d.get("ProductVersion"))
        })
        .and_then(|x| x.as_string())
        .unwrap_or("")
        .to_string();
    let build = dict
        .and_then(|d| d.get("ProductBuildVersion"))
        .and_then(|x| x.as_string())
        .unwrap_or("")
        .to_string();
    (
        if ver.is_empty() {
            sysctl("kern.osproductversion")
        } else {
            ver
        },
        if build.is_empty() {
            sysctl("kern.osversion")
        } else {
            build
        },
    )
}

/// Marketing OS line Apple shows above "Version …" (About: "macOS Tahoe").
fn os_marketing_name(product_version: &str) -> String {
    let major = product_version
        .split('.')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let codename = match major {
        26 => "Tahoe",
        15 => "Sequoia",
        14 => "Sonoma",
        13 => "Ventura",
        12 => "Monterey",
        11 => "Big Sur",
        _ => return "macOS".into(),
    };
    format!("macOS {codename}")
}

fn model_family(model_id: &str) -> String {
    // MacBookAir10,1 → MacBook Air; Mac14,2 stays Mac.
    const PAIRS: &[(&str, &str)] = &[
        ("MacBookAir", "MacBook Air"),
        ("MacBookPro", "MacBook Pro"),
        ("MacBook", "MacBook"),
        ("Macmini", "Mac mini"),
        ("MacPro", "Mac Pro"),
        ("MacStudio", "Mac Studio"),
        ("iMacPro", "iMac Pro"),
        ("iMac", "iMac"),
        ("Xserve", "Xserve"),
    ];
    for (prefix, label) in PAIRS {
        if model_id.starts_with(prefix) {
            return (*label).into();
        }
    }
    if model_id.starts_with("Mac") {
        return "Mac".into();
    }
    model_id.into()
}

/// `~/Library/Preferences/com.apple.SystemProfiler.plist` → CPU Names.
/// Value looks like `MacBook Air (M1, 2020)`; About splits hero + parenthetical.
fn profiler_cpu_marketing(serial: &str) -> Option<String> {
    let home = dirs_home()?;
    let path = home.join("Library/Preferences/com.apple.SystemProfiler.plist");
    let bytes = std::fs::read(path).ok()?;
    let v = plist::Value::from_reader(std::io::Cursor::new(bytes)).ok()?;
    let names = v.as_dictionary()?.get("CPU Names")?.as_dictionary()?;
    if let Some(last4) = serial_suffix(serial) {
        for (k, val) in names {
            if k.starts_with(&last4) {
                if let Some(s) = val.as_string() {
                    return Some(s.to_string());
                }
            }
        }
    }
    names
        .values()
        .next()
        .and_then(|v| v.as_string().map(|s| s.to_string()))
}

fn serial_suffix(serial: &str) -> Option<String> {
    let s = serial.trim();
    if s.len() < 4 || s == "?" {
        return None;
    }
    Some(s[s.len() - 4..].to_string())
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn split_marketing(full: &str, family_fallback: &str) -> (String, String) {
    // "MacBook Air (M1, 2020)" → ("MacBook Air", "M1, 2020")
    if let Some((name, rest)) = full.rsplit_once(" (") {
        let year = rest.trim_end_matches(')').trim();
        if !name.is_empty() && !year.is_empty() {
            return (name.to_string(), year.to_string());
        }
    }
    (family_fallback.to_string(), String::new())
}

fn platform_serial() -> String {
    static SERIAL: OnceLock<String> = OnceLock::new();
    SERIAL
        .get_or_init(|| {
            Command::new("ioreg")
                .args(["-rd1", "-c", "IOPlatformExpertDevice"])
                .output()
                .ok()
                .and_then(|o| {
                    let text = String::from_utf8_lossy(&o.stdout);
                    for line in text.lines() {
                        if let Some(rest) = line.split("IOPlatformSerialNumber\" = ").nth(1) {
                            let s = rest.trim().trim_matches('"').trim();
                            if !s.is_empty() {
                                return Some(s.to_string());
                            }
                        }
                    }
                    None
                })
                .unwrap_or_else(|| "?".into())
        })
        .clone()
}

pub fn about() -> About {
    let model_id = sysctl("hw.model");
    let family = model_family(&model_id);
    let serial = platform_serial();
    let (model_name, model_year) = profiler_cpu_marketing(&serial)
        .map(|m| split_marketing(&m, &family))
        .unwrap_or_else(|| (family.clone(), String::new()));
    let (os_version, build) = system_version();
    About {
        name: computer_name(),
        model_name,
        model_year,
        model_id,
        chip: sysctl("machdep.cpu.brand_string"),
        memory: format_memory_gb(),
        serial,
        os_name: os_marketing_name(&os_version),
        os_version,
        build,
    }
}

pub fn get() -> General {
    General {
        sip: sip::sip_status().as_label().into(),
        about: about(),
    }
}

pub fn hosted_panes() -> &'static [HostedPane] {
    HOSTED
}

pub fn apply_field(key: &str, next: &str) -> Result<(), crate::Error> {
    match key {
        "name" => {
            let status = Command::new("/usr/sbin/scutil")
                .args(["--set", "ComputerName", next])
                .status()
                .map_err(crate::Error::from)?;
            if !status.success() {
                return Err(crate::Error::Unsupported(
                    "scutil --set ComputerName failed",
                ));
            }
            invalidate_computer_name();
            Ok(())
        }
        _ => Err(crate::Error::Unsupported("general field is report-only")),
    }
}
