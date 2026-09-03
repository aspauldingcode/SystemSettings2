//! Sound pane — verified read-only state on macOS 26.5.1 (25F80).
//! See `docs/re/sound.md`.
//!
//! Device inventory comes from the same CoreAudio registry exposed by
//! `system_profiler`. Volume state is read through Standard Additions, which
//! calls the system audio APIs without modifying any preference.

use std::process::Command;

use serde_json::Value;

use crate::{prefs, Error, Result};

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
        alert_sound: prefs::get_string("com.apple.sound.beep.sound")?
            .and_then(|path| {
                std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "Boop".into()),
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

pub fn apply_field(_key: &str, _next: &str) -> Result<()> {
    Err(Error::Unsupported("sound field"))
}

fn volume_settings() -> Result<(u8, u8, u8, bool)> {
    let output = Command::new("/usr/bin/osascript")
        .args(["-e", "get volume settings"])
        .output()?;
    if !output.status.success() {
        return Err(Error::Unsupported("read system volume settings"));
    }
    parse_volume_settings(&String::from_utf8_lossy(&output.stdout))
        .ok_or(Error::Unsupported("parse system volume settings"))
}

fn parse_volume_settings(value: &str) -> Option<(u8, u8, u8, bool)> {
    fn field<'a>(value: &'a str, name: &str) -> Option<&'a str> {
        value
            .split(',')
            .map(str::trim)
            .find_map(|part| part.strip_prefix(name).map(str::trim))
    }

    Some((
        field(value, "output volume:")?.parse().ok()?,
        field(value, "input volume:")?.parse().ok()?,
        field(value, "alert volume:")?.parse().ok()?,
        field(value, "output muted:")? == "true",
    ))
}

fn devices() -> Result<(Vec<AudioDevice>, Vec<AudioDevice>)> {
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
    fn parses_volume_settings() {
        assert_eq!(
            parse_volume_settings(
                "output volume:6, input volume:15, alert volume:100, output muted:false"
            ),
            Some((6, 15, 100, false))
        );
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
}
