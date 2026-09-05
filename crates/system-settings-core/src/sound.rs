//! Sound pane. Alert sound picker reversed 2026-09-04 against live Settings.
//! See `docs/re/sound.md`.

use std::ffi::{CStr, CString};
use std::os::raw::c_void;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::notify;
use crate::{prefs, Error, Result};

/// Sound Effects → Alert sound. Live `AlertSoundPicker` menu 2026-09-04.
pub const ALERT_SOUNDS: &[&str] = &[
    "Boop", "Breeze", "Bubble", "Crystal", "Funky", "Heroine", "Jump", "Mezzo", "Pebble", "Pluck",
    "Pong", "Sonar", "Sonumi", "Submerge",
];

const BEEP_SOUND: &str = "com.apple.sound.beep.sound";
const BEEP_VOLUME: &str = "com.apple.sound.beep.volume";
const DEFAULT_ALERT: &str = "Boop";
const SYSTEM_SOUNDS: &str = "/System/Library/Sounds";
const ALERTS_DIR: &str = "/Library/Audio/Sounds/Alerts";
/// `kSystemSoundID_UserPreferredAlert` — Settings Play sound / `beepAtAlertVolume:`.
const USER_PREFERRED_ALERT: u32 = 0x0000_1000;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_URL_POSIX_PATH_STYLE: u32 = 0;

/// Sound.appex `AlertSounds.loctable` `en`: UI name → `/System/Library/Sounds` stem.
const ALERT_FILE_ALIASES: &[(&str, &str)] = &[
    ("Boop", "Tink"),
    ("Breeze", "Blow"),
    ("Bubble", "Pop"),
    ("Crystal", "Glass"),
    ("Funky", "Funk"),
    ("Heroine", "Hero"),
    ("Jump", "Frog"),
    ("Mezzo", "Basso"),
    ("Pebble", "Bottle"),
    ("Pluck", "Purr"),
    ("Pong", "Morse"),
    ("Sonar", "Ping"),
    ("Sonumi", "Sosumi"),
    ("Submerge", "Submarine"),
];

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioServicesPlayAlertSound(in_system_sound_id: u32);
    fn AudioServicesCreateSystemSoundID(in_file_url: *const c_void, out_id: *mut u32) -> i32;
    fn AudioServicesDisposeSystemSoundID(in_system_sound_id: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        c_str: *const i8,
        encoding: u32,
    ) -> *const c_void;
    fn CFURLCreateWithFileSystemPath(
        alloc: *const c_void,
        path: *const c_void,
        path_style: u32,
        is_directory: u8,
    ) -> *const c_void;
    fn CFStringGetCString(
        the_string: *const c_void,
        buffer: *mut i8,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFRelease(cf: *const c_void);
}

#[repr(C)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

const AUDIO_SYSTEM: u32 = 1;
const AUDIO_ELEMENT_MAIN: u32 = 0;

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectGetPropertyDataSize(
        object: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
    ) -> i32;
    fn AudioObjectSetPropertyData(
        object: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: u32,
        data: *const c_void,
    ) -> i32;
}

fn audio_fcc(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

fn audio_addr(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        selector,
        scope,
        element: AUDIO_ELEMENT_MAIN,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub manufacturer: String,
    pub transport: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundStatus {
    pub alert_sound: String,
    pub alert_volume: u8,
    pub play_boot_chime: bool,
    pub play_ui_sound_effects: bool,
    pub play_volume_feedback: bool,
    pub output_volume: u8,
    pub output_muted: bool,
    pub input_volume: u8,
    pub input_devices: Vec<AudioDevice>,
    pub output_devices: Vec<AudioDevice>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
    pub alert_device: Option<String>,
    pub output_balance: u8,
    pub ambient_noise_reduction: Option<bool>,
}

pub fn get() -> Result<SoundStatus> {
    let (output_volume, input_volume, alert_volume, output_muted) = volume_settings()?;
    let (input_devices, output_devices) = devices()?;
    let default_input = input_devices
        .iter()
        .find(|device| device.is_default)
        .map(|device| device.name.clone());
    let default_output = output_devices
        .iter()
        .find(|device| device.is_default)
        .map(|device| device.name.clone());

    Ok(SoundStatus {
        alert_sound: current_alert_name()?,
        alert_volume,
        play_boot_chime: !startup_muted()?,
        play_ui_sound_effects: prefs::get_bool("com.apple.sound.uiaudio.enabled")?.unwrap_or(true),
        play_volume_feedback: prefs::get_bool("com.apple.sound.beep.feedback")?.unwrap_or(false),
        output_volume,
        output_muted,
        input_volume,
        input_devices,
        output_devices,
        default_input,
        default_output: default_output.clone(),
        // Settings "Play sound effects through" = Selected Sound Output Device
        // when alerts follow the current default output.
        alert_device: Some("Selected Sound Output Device".into()),
        // Stereo pan is CoreAudio-device-specific; Settings center is 50.
        output_balance: 50,
        ambient_noise_reduction: None,
    })
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "ui-effects" => prefs::set_bool("com.apple.sound.uiaudio.enabled", next == "on"),
        "volume-feedback" => prefs::set_bool("com.apple.sound.beep.feedback", next == "on"),
        "output-muted" => set_output_muted(next == "on"),
        "output-volume" => {
            let n: u8 = next
                .parse()
                .map_err(|_| Error::Unsupported("output-volume 0-100"))?;
            set_output_volume(n)
        }
        "alert-volume" => {
            let n: u8 = next
                .parse()
                .map_err(|_| Error::Unsupported("alert-volume 0-100"))?;
            set_alert_volume(n)
        }
        "alert-sound" => set_alert_sound(next),
        "play-alert" => preview_current_alert(),
        "default-output" => set_default_output(next),
        "default-input" => set_default_input(next),
        key if let Some(name) = key.strip_prefix("default-output:") => set_default_output(name),
        key if let Some(name) = key.strip_prefix("default-input:") => set_default_input(name),
        _ => Err(Error::Unsupported("sound field")),
    }
}

pub fn set_default_output(name: &str) -> Result<()> {
    set_default_device(
        name,
        audio_fcc(b"dOut"),
        audio_fcc(b"outp"),
        notify::SOUND_OUTPUT_DEVICE,
    )
}

pub fn set_default_input(name: &str) -> Result<()> {
    set_default_device(
        name,
        audio_fcc(b"dIn "),
        audio_fcc(b"inpt"),
        notify::SOUND_INPUT_DEVICE,
    )
}

fn set_default_device(name: &str, selector: u32, scope: u32, changed: &str) -> Result<()> {
    let id = find_device_id(name, scope).ok_or(Error::Unsupported("unknown audio device"))?;
    let address = audio_addr(selector, audio_fcc(b"glob"));
    let status = unsafe {
        AudioObjectSetPropertyData(
            AUDIO_SYSTEM,
            &address,
            0,
            ptr::null(),
            std::mem::size_of::<u32>() as u32,
            &id as *const u32 as *const c_void,
        )
    };
    if status != 0 {
        return Err(Error::Unsupported("set CoreAudio default device"));
    }
    let _ = notify::post(changed);
    let _ = notify::post(notify::SOUND_SETTINGS);
    Ok(())
}

fn find_device_id(name: &str, scope: u32) -> Option<u32> {
    let devices = coreaudio_devices().ok()?;
    devices
        .iter()
        .find(|device| device_has_scope(device.0, scope) && device.1.eq_ignore_ascii_case(name))
        .map(|device| device.0)
        .or_else(|| {
            devices
                .iter()
                .find(|device| device_has_scope(device.0, scope) && device.1 == name)
                .map(|device| device.0)
        })
}

fn coreaudio_devices() -> Result<Vec<(u32, String, String, u32)>> {
    let list_addr = audio_addr(audio_fcc(b"dev#"), audio_fcc(b"glob"));
    let mut size = 0_u32;
    let status = unsafe {
        AudioObjectGetPropertyDataSize(AUDIO_SYSTEM, &list_addr, 0, ptr::null(), &mut size)
    };
    if status != 0 || size == 0 {
        return Err(Error::Unsupported("list CoreAudio devices"));
    }
    let count = (size as usize) / std::mem::size_of::<u32>();
    let mut ids = vec![0_u32; count];
    let status = unsafe {
        AudioObjectGetPropertyData(
            AUDIO_SYSTEM,
            &list_addr,
            0,
            ptr::null(),
            &mut size,
            ids.as_mut_ptr() as *mut c_void,
        )
    };
    if status != 0 {
        return Err(Error::Unsupported("read CoreAudio devices"));
    }
    Ok(ids
        .into_iter()
        .filter_map(|id| {
            if audio_hidden(id) {
                return None;
            }
            let name = audio_name(id)?;
            if name.is_empty() || name.contains("Aggregate Device") {
                return None;
            }
            Some((id, name, audio_transport(id), audio_sample_rate(id)))
        })
        .collect())
}

fn device_has_scope(id: u32, scope: u32) -> bool {
    stream_count(id, scope) > 0
}

fn stream_count(id: u32, scope: u32) -> u32 {
    let address = audio_addr(audio_fcc(b"stm#"), scope);
    let mut size = 0_u32;
    let status =
        unsafe { AudioObjectGetPropertyDataSize(id, &address, 0, ptr::null(), &mut size) };
    if status != 0 {
        return 0;
    }
    size / 4
}

fn audio_u32(id: u32, selector: u32, scope: u32) -> Option<u32> {
    let address = audio_addr(selector, scope);
    let mut value = 0_u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            &mut size,
            &mut value as *mut u32 as *mut c_void,
        )
    };
    (status == 0).then_some(value)
}

fn audio_name(id: u32) -> Option<String> {
    let address = audio_addr(audio_fcc(b"lnam"), audio_fcc(b"glob"));
    let mut cf: *const c_void = ptr::null();
    let mut size = std::mem::size_of::<*const c_void>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            &mut size,
            &mut cf as *mut *const c_void as *mut c_void,
        )
    };
    if status != 0 || cf.is_null() {
        return None;
    }
    let mut buf = [0i8; 512];
    let ok = unsafe {
        CFStringGetCString(
            cf,
            buf.as_mut_ptr(),
            buf.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
        )
    };
    unsafe { CFRelease(cf) };
    if ok == 0 {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}

fn audio_hidden(id: u32) -> bool {
    audio_u32(id, audio_fcc(b"hidn"), audio_fcc(b"glob")).unwrap_or(0) != 0
}

fn audio_sample_rate(id: u32) -> u32 {
    let address = audio_addr(audio_fcc(b"nsrt"), audio_fcc(b"glob"));
    let mut rate = 0.0_f64;
    let mut size = std::mem::size_of::<f64>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            &mut size,
            &mut rate as *mut f64 as *mut c_void,
        )
    };
    if status != 0 {
        return 0;
    }
    rate.round() as u32
}

fn audio_transport(id: u32) -> String {
    let code = audio_u32(id, audio_fcc(b"tran"), audio_fcc(b"glob")).unwrap_or(0);
    match &code.to_be_bytes() {
        b"bltn" => "Built-in",
        b"blue" | b"btha" | b"bthh" | b"bthn" => "Bluetooth",
        b"usb " => "USB",
        b"hdmi" => "HDMI",
        b"airp" => "AirPlay",
        b"virt" => "Virtual",
        b"aggd" => "Aggregate",
        b"fwre" => "FireWire",
        b"thun" => "Thunderbolt",
        b"dpau" => "DisplayPort",
        other if other.iter().all(|b| b.is_ascii_graphic()) => {
            return String::from_utf8_lossy(other).trim().to_owned();
        }
        _ => "Unknown",
    }
    .into()
}

fn default_device_id(selector: u32) -> Option<u32> {
    audio_u32(AUDIO_SYSTEM, selector, audio_fcc(b"glob")).filter(|id| *id != 0)
}

pub fn set_alert_sound(name: &str) -> Result<()> {
    if !ALERT_SOUNDS.iter().any(|sound| *sound == name) {
        return Err(Error::Unsupported("unknown alert sound"));
    }
    // Settings default / this host: absent key displays as Boop (Tink).
    if name == DEFAULT_ALERT {
        prefs::remove(BEEP_SOUND)?;
    } else {
        let path =
            resolve_alert_path(name).ok_or(Error::Unsupported("alert sound file not found"))?;
        prefs::set_string(BEEP_SOUND, &path.to_string_lossy())?;
    }
    let _ = notify::post(notify::SOUND_SETTINGS);
    preview_alert_sound(name)
}

pub fn preview_current_alert() -> Result<()> {
    preview_alert_sound(&current_alert_name()?)
}

pub fn preview_alert_sound(name: &str) -> Result<()> {
    if let Some(path) = resolve_alert_path(name) {
        play_alert_file(&path);
    } else {
        unsafe {
            AudioServicesPlayAlertSound(USER_PREFERRED_ALERT);
        }
    }
    Ok(())
}

fn current_alert_name() -> Result<String> {
    Ok(prefs::get_string(BEEP_SOUND)?
        .and_then(|path| {
            Path::new(&path)
                .file_stem()
                .and_then(|name| name.to_str())
                .map(display_name_for_stem)
        })
        .unwrap_or_else(|| DEFAULT_ALERT.into()))
}

fn display_name_for_stem(stem: &str) -> String {
    if ALERT_SOUNDS.iter().any(|sound| *sound == stem) {
        return stem.to_owned();
    }
    ALERT_FILE_ALIASES
        .iter()
        .find(|(_, file)| *file == stem)
        .map(|(ui, _)| (*ui).to_owned())
        .unwrap_or_else(|| stem.to_owned())
}

fn resolve_alert_path(name: &str) -> Option<PathBuf> {
    if let Some(path) = find_named_sound(name) {
        return Some(path);
    }
    let alias = ALERT_FILE_ALIASES
        .iter()
        .find(|(ui, _)| *ui == name)
        .map(|(_, file)| *file)?;
    find_named_sound(alias)
}

fn find_named_sound(stem: &str) -> Option<PathBuf> {
    const EXTS: &[&str] = &["caf", "aiff", "aif", "wav", "m4a", "mp3"];
    for dir in alert_search_dirs() {
        for ext in EXTS {
            let path = dir.join(format!("{stem}.{ext}"));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn alert_search_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(ALERTS_DIR), PathBuf::from(SYSTEM_SOUNDS)];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("Library/Sounds"));
    }
    dirs
}

fn play_alert_file(path: &Path) {
    let Some(text) = path.to_str() else {
        return;
    };
    let Ok(c_path) = CString::new(text) else {
        return;
    };
    unsafe {
        let cf_path =
            CFStringCreateWithCString(ptr::null(), c_path.as_ptr(), K_CF_STRING_ENCODING_UTF8);
        if cf_path.is_null() {
            return;
        }
        let url = CFURLCreateWithFileSystemPath(ptr::null(), cf_path, K_CF_URL_POSIX_PATH_STYLE, 0);
        CFRelease(cf_path);
        if url.is_null() {
            return;
        }
        let mut sound_id = 0_u32;
        let status = AudioServicesCreateSystemSoundID(url, &mut sound_id);
        CFRelease(url);
        if status != 0 || sound_id == 0 {
            return;
        }
        AudioServicesPlayAlertSound(sound_id);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(2500));
            AudioServicesDisposeSystemSoundID(sound_id);
        });
    }
}

fn volume_settings() -> Result<(u8, u8, u8, bool)> {
    let out = default_device_id(audio_fcc(b"dOut"));
    let inp = default_device_id(audio_fcc(b"dIn "));
    Ok((
        out.and_then(|id| device_volume(id, audio_fcc(b"outp")))
            .unwrap_or(0),
        inp.and_then(|id| device_volume(id, audio_fcc(b"inpt")))
            .unwrap_or(0),
        alert_volume_percent()?,
        out.and_then(|id| device_muted(id, audio_fcc(b"outp")))
            .unwrap_or(false),
    ))
}

fn percent_from_scalar(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 100.0).round() as u8
}

fn scalar_from_percent(percent: u8) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

fn alert_volume_percent() -> Result<u8> {
    Ok(prefs::get_f32(BEEP_VOLUME)?
        .map(percent_from_scalar)
        .unwrap_or(100))
}

fn set_alert_volume(percent: u8) -> Result<()> {
    prefs::set_f32(BEEP_VOLUME, scalar_from_percent(percent))?;
    let _ = notify::post(notify::SOUND_ALERT_VOLUME);
    let _ = notify::post(notify::SOUND_SETTINGS);
    Ok(())
}

fn set_output_volume(percent: u8) -> Result<()> {
    let id = default_device_id(audio_fcc(b"dOut")).ok_or(Error::Unsupported("no output device"))?;
    set_device_volume(id, audio_fcc(b"outp"), percent)?;
    if percent > 0 {
        let _ = set_device_muted(id, audio_fcc(b"outp"), false);
    }
    let _ = notify::post(notify::SOUND_OUTPUT_VOLUME);
    let _ = notify::post(notify::SOUND_SETTINGS);
    Ok(())
}

fn set_output_muted(on: bool) -> Result<()> {
    let id = default_device_id(audio_fcc(b"dOut")).ok_or(Error::Unsupported("no output device"))?;
    set_device_muted(id, audio_fcc(b"outp"), on)?;
    let _ = notify::post(notify::SOUND_MUTE);
    let _ = notify::post(notify::SOUND_SETTINGS);
    Ok(())
}

fn device_volume(id: u32, scope: u32) -> Option<u8> {
    audio_f32(id, audio_fcc(b"vmvc"), scope)
        .or_else(|| audio_f32(id, audio_fcc(b"volm"), scope))
        .map(percent_from_scalar)
}

fn device_muted(id: u32, scope: u32) -> Option<bool> {
    audio_u32(id, audio_fcc(b"mute"), scope).map(|value| value != 0)
}

fn set_device_volume(id: u32, scope: u32, percent: u8) -> Result<()> {
    let value = scalar_from_percent(percent);
    if set_audio_f32(id, audio_fcc(b"vmvc"), scope, value).is_ok() {
        return Ok(());
    }
    set_audio_f32(id, audio_fcc(b"volm"), scope, value)
}

fn set_device_muted(id: u32, scope: u32, on: bool) -> Result<()> {
    set_audio_u32(id, audio_fcc(b"mute"), scope, u32::from(on))
}

fn audio_f32(id: u32, selector: u32, scope: u32) -> Option<f32> {
    let address = audio_addr(selector, scope);
    let mut value = 0.0_f32;
    let mut size = std::mem::size_of::<f32>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            &mut size,
            &mut value as *mut f32 as *mut c_void,
        )
    };
    (status == 0).then_some(value)
}

fn set_audio_f32(id: u32, selector: u32, scope: u32, value: f32) -> Result<()> {
    let address = audio_addr(selector, scope);
    let status = unsafe {
        AudioObjectSetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            std::mem::size_of::<f32>() as u32,
            &value as *const f32 as *const c_void,
        )
    };
    if status != 0 {
        return Err(Error::Unsupported("set CoreAudio scalar"));
    }
    Ok(())
}

fn set_audio_u32(id: u32, selector: u32, scope: u32, value: u32) -> Result<()> {
    let address = audio_addr(selector, scope);
    let status = unsafe {
        AudioObjectSetPropertyData(
            id,
            &address,
            0,
            ptr::null(),
            std::mem::size_of::<u32>() as u32,
            &value as *const u32 as *const c_void,
        )
    };
    if status != 0 {
        return Err(Error::Unsupported("set CoreAudio integer"));
    }
    Ok(())
}

fn devices() -> Result<(Vec<AudioDevice>, Vec<AudioDevice>)> {
    if let Ok(list) = coreaudio_devices() {
        let default_in = default_device_id(audio_fcc(b"dIn "));
        let default_out = default_device_id(audio_fcc(b"dOut"));
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        for (id, name, transport, sample_rate) in list {
            let input_streams = stream_count(id, audio_fcc(b"inpt"));
            let output_streams = stream_count(id, audio_fcc(b"outp"));
            if input_streams > 0 {
                inputs.push(AudioDevice {
                    name: name.clone(),
                    manufacturer: String::new(),
                    transport: transport.clone(),
                    sample_rate,
                    channels: input_streams,
                    is_default: default_in == Some(id),
                });
            }
            if output_streams > 0 {
                outputs.push(AudioDevice {
                    name,
                    manufacturer: String::new(),
                    transport,
                    sample_rate,
                    channels: output_streams,
                    is_default: default_out == Some(id),
                });
            }
        }
        if !inputs.is_empty() || !outputs.is_empty() {
            return Ok((inputs, outputs));
        }
    }
    let output = Command::new("/usr/sbin/system_profiler")
        .args(["SPAudioDataType", "-json"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("read CoreAudio device inventory"));
    }
    let root: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| Error::Unsupported("parse CoreAudio device inventory"))?;
    Ok(parse_devices(&root))
}

fn parse_devices(root: &Value) -> (Vec<AudioDevice>, Vec<AudioDevice>) {
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let groups = root
        .get("SPAudioDataType")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();

    for item in groups.flat_map(|group| {
        group
            .get("_items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    }) {
        let base = |channels: u32, is_default: bool| AudioDevice {
            name: text(item, "_name"),
            manufacturer: text(item, "coreaudio_device_manufacturer"),
            transport: text(item, "coreaudio_device_transport")
                .trim_start_matches("coreaudio_device_type_")
                .to_owned(),
            sample_rate: item
                .get("coreaudio_device_srate")
                .and_then(Value::as_u64)
                .unwrap_or_default() as u32,
            channels,
            is_default,
        };
        if let Some(channels) = item.get("coreaudio_device_input").and_then(Value::as_u64) {
            inputs.push(base(
                channels as u32,
                item.get("coreaudio_default_audio_input_device").is_some(),
            ));
        }
        if let Some(channels) = item.get("coreaudio_device_output").and_then(Value::as_u64) {
            outputs.push(base(
                channels as u32,
                item.get("coreaudio_default_audio_output_device").is_some(),
            ));
        }
    }
    (inputs, outputs)
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn startup_muted() -> Result<bool> {
    let output = Command::new("/usr/sbin/nvram").arg("-p").output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("read StartupMute NVRAM"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(raw) = text
        .lines()
        .find_map(|line| line.strip_prefix("StartupMute").map(|value| value.trim()))
    else {
        return Ok(false);
    };
    Ok(raw != "%00" && raw != "0")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_volume_percent_and_scalar() {
        assert_eq!(percent_from_scalar(0.06), 6);
        assert_eq!(percent_from_scalar(1.0), 100);
        assert!((scalar_from_percent(15) - 0.15).abs() < f32::EPSILON);
    }

    #[test]
    fn parses_device_inventory() {
        let value: Value = serde_json::from_str(
            r#"{"SPAudioDataType":[{"_items":[
                {"_name":"Mic","coreaudio_device_input":1,
                 "coreaudio_default_audio_input_device":"spaudio_yes"},
                {"_name":"Speakers","coreaudio_device_output":2,
                 "coreaudio_default_audio_output_device":"spaudio_yes"}
            ]}]}"#,
        )
        .unwrap();
        let (inputs, outputs) = parse_devices(&value);
        assert_eq!(inputs[0].name, "Mic");
        assert!(inputs[0].is_default);
        assert_eq!(outputs[0].channels, 2);
        assert!(outputs[0].is_default);
    }

    #[test]
    fn alert_picker_matches_live_menu() {
        assert_eq!(ALERT_SOUNDS.len(), 14);
        assert_eq!(ALERT_SOUNDS[0], "Boop");
        assert_eq!(ALERT_SOUNDS[13], "Submerge");
        assert_eq!(
            resolve_alert_path("Boop").and_then(|p| p.file_name().map(|n| n.to_os_string())),
            Some("Tink.aiff".into())
        );
        let funk = resolve_alert_path("Funky").expect("Funk.aiff");
        assert_eq!(funk.file_name().and_then(|n| n.to_str()), Some("Funk.aiff"));
        assert_eq!(display_name_for_stem("Funk"), "Funky");
        assert_eq!(display_name_for_stem("Tink"), "Boop");
        assert_eq!(
            ALERT_FILE_ALIASES.len(),
            ALERT_SOUNDS.len(),
            "every picker name maps to a classic file"
        );
    }

    #[test]
    fn alert_sound_roundtrip_on_this_host() {
        let prior = get().expect("sound status").alert_sound;
        set_alert_sound("Funky").expect("select Funky");
        assert_eq!(get().expect("after Funky").alert_sound, "Funky");
        set_alert_sound("Boop").expect("restore Boop");
        assert_eq!(get().expect("after Boop").alert_sound, "Boop");
        if prior != "Boop" {
            let _ = set_alert_sound(&prior);
        }
    }

    #[test]
    fn default_devices_match_coreaudio_inventory() {
        let status = get().expect("sound status");
        assert!(!status.output_devices.is_empty());
        assert!(!status.input_devices.is_empty());
        assert!(status.default_output.as_ref().is_some_and(|name| {
            status
                .output_devices
                .iter()
                .any(|device| device.is_default && &device.name == name)
        }));
        assert!(status.default_input.as_ref().is_some_and(|name| {
            status
                .input_devices
                .iter()
                .any(|device| device.is_default && &device.name == name)
        }));
    }

    #[test]
    fn default_output_roundtrip_on_this_host() {
        let prior = get().expect("sound status");
        let current = prior.default_output.expect("default output");
        let Some(other) = prior
            .output_devices
            .iter()
            .find(|device| !device.is_default)
            .map(|device| device.name.clone())
        else {
            return;
        };
        set_default_output(&other).expect("select other output");
        assert_eq!(get().expect("after switch").default_output.as_deref(), Some(other.as_str()));
        set_default_output(&current).expect("restore output");
        assert_eq!(
            get().expect("after restore").default_output.as_deref(),
            Some(current.as_str())
        );
    }
}
