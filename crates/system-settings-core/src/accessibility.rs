//! Accessibility — Display and VoiceOver stores Settings commits.
//!
//! Display flags live in both `com.apple.universalaccess` (legacy integer /
//! bool keys) and `com.apple.Accessibility` (Tahoe pane). Writes go to both,
//! then UA / Accessibility notifications so WindowServer applies them.
//! VoiceOver is the UA flag plus launching or quitting VoiceOver.app.

use std::process::Command;

use crate::{notify, prefs, Error, Result};

const UA: &str = "com.apple.universalaccess";
const AX: &str = "com.apple.Accessibility";

pub const ZOOM_FACTORS: &[(&str, i32)] = &[("off", 1), ("small", 2), ("medium", 5), ("large", 10)];
pub const CURSOR_SIZES: &[(&str, i32)] = &[("normal", 1), ("medium", 2), ("large", 4)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessibilityStatus {
    pub voiceover: bool,
    pub grayscale: bool,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
    pub increase_contrast: bool,
    pub invert_colors: bool,
    pub differentiate_without_color: bool,
    pub button_shapes: bool,
    pub darken_colors: bool,
    pub hover_text: bool,
    pub zoom: String,
    pub zoom_hotkeys: bool,
    pub cursor_size: String,
    pub flash_screen: bool,
}

fn flag(app: &str, key: &str) -> bool {
    prefs::get_bool_app(app, key)
        .ok()
        .flatten()
        .unwrap_or(false)
}

fn voiceover_running() -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-x", "VoiceOver"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn token_i32(table: &'static [(&'static str, i32)], raw: i32, fallback: &'static str) -> &'static str {
    table
        .iter()
        .find(|(_, value)| *value == raw)
        .map(|(token, _)| *token)
        .unwrap_or(fallback)
}

fn zoom_token() -> String {
    if !flag(UA, "closeViewHotkeysEnabled")
        && prefs::get_i32_app(UA, "closeViewZoomFactor")
            .ok()
            .flatten()
            .unwrap_or(1)
            <= 1
    {
        return "off".into();
    }
    token_i32(
        ZOOM_FACTORS,
        prefs::get_i32_app(UA, "closeViewZoomFactor")
            .ok()
            .flatten()
            .unwrap_or(1),
        "small",
    )
    .into()
}

fn cursor_token() -> String {
    let raw = prefs::get_i32_app(UA, "mouseDriverCursorSize")
        .ok()
        .flatten()
        .unwrap_or(1);
    if raw <= 1 {
        "normal".into()
    } else if raw <= 2 {
        "medium".into()
    } else {
        "large".into()
    }
}

pub fn get() -> Result<AccessibilityStatus> {
    Ok(AccessibilityStatus {
        voiceover: flag(UA, "voiceOverOnOffKey") || voiceover_running(),
        grayscale: flag(AX, "GrayscaleDisplay") || flag(UA, "grayscale"),
        reduce_transparency: flag(UA, "reduceTransparency"),
        reduce_motion: flag(AX, "ReduceMotionEnabled") || flag(UA, "reduceMotion"),
        increase_contrast: flag(AX, "EnhancedBackgroundContrastEnabled")
            || flag(UA, "increaseContrast"),
        invert_colors: flag(AX, "InvertColorsEnabled") || flag(UA, "whiteOnBlack"),
        differentiate_without_color: flag(AX, "DifferentiateWithoutColor"),
        button_shapes: flag(AX, "ButtonShapesEnabled"),
        darken_colors: flag(AX, "DarkenSystemColors"),
        hover_text: flag(UA, "hoverTextEnabled"),
        zoom: zoom_token(),
        zoom_hotkeys: flag(UA, "closeViewHotkeysEnabled"),
        cursor_size: cursor_token(),
        flash_screen: flag(UA, "flashScreen") || flag(UA, "stereoAsMono"),
    })
}

fn write_flag(ua_key: &str, ax_key: Option<&str>, on: bool) -> Result<()> {
    let bit = if on { 1 } else { 0 };
    prefs::set_i32_app(UA, ua_key, bit)?;
    if let Some(ax_key) = ax_key {
        prefs::set_i32_app(AX, ax_key, bit)?;
    }
    Ok(())
}

fn announce() -> Result<()> {
    notify::post("com.apple.universalaccess")?;
    notify::post("com.apple.accessibility")?;
    notify::post("UAApplyMacManagerSettingsNotification")?;
    notify::post("com.apple.AppleAppearancePreferencesChanged")
}

fn parse_on_off(next: &str) -> Result<bool> {
    match next {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Error::Unsupported("on/off")),
    }
}

fn set_voiceover(on: bool) -> Result<()> {
    write_flag("voiceOverOnOffKey", None, on)?;
    if on {
        let status = Command::new("/usr/bin/open")
            .args(["-a", "VoiceOver"])
            .status()?;
        if !status.success() {
            return Err(Error::Unsupported("could not open VoiceOver"));
        }
    } else {
        let _ = Command::new("/usr/bin/killall").arg("VoiceOver").status();
    }
    Ok(())
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "voiceover" => set_voiceover(parse_on_off(next)?)?,
        "grayscale" => write_flag("grayscale", Some("GrayscaleDisplay"), parse_on_off(next)?)?,
        "reduce-transparency" => write_flag("reduceTransparency", None, parse_on_off(next)?)?,
        "reduce-motion" => {
            write_flag("reduceMotion", Some("ReduceMotionEnabled"), parse_on_off(next)?)?
        }
        "increase-contrast" => {
            write_flag(
                "increaseContrast",
                Some("EnhancedBackgroundContrastEnabled"),
                parse_on_off(next)?,
            )?;
        }
        "invert-colors" => {
            write_flag("whiteOnBlack", Some("InvertColorsEnabled"), parse_on_off(next)?)?
        }
        "differentiate-without-color" => {
            write_flag(
                "differentiateWithoutColor",
                Some("DifferentiateWithoutColor"),
                parse_on_off(next)?,
            )?;
        }
        "button-shapes" => {
            write_flag("buttonShapes", Some("ButtonShapesEnabled"), parse_on_off(next)?)?
        }
        "darken-colors" => {
            write_flag("darkenSystemColors", Some("DarkenSystemColors"), parse_on_off(next)?)?
        }
        "hover-text" => write_flag("hoverTextEnabled", None, parse_on_off(next)?)?,
        "zoom-hotkeys" => write_flag("closeViewHotkeysEnabled", None, parse_on_off(next)?)?,
        "flash-screen" => write_flag("flashScreen", None, parse_on_off(next)?)?,
        "zoom" => {
            if next == "off" {
                write_flag("closeViewHotkeysEnabled", None, false)?;
                prefs::set_i32_app(UA, "closeViewZoomFactor", 1)?;
            } else {
                write_flag("closeViewHotkeysEnabled", None, true)?;
                prefs::set_i32_app(
                    UA,
                    "closeViewZoomFactor",
                    ZOOM_FACTORS
                        .iter()
                        .find(|(token, _)| *token == next)
                        .map(|(_, value)| *value)
                        .ok_or(Error::Unsupported("zoom token"))?,
                )?;
            }
        }
        "cursor-size" => {
            prefs::set_i32_app(
                UA,
                "mouseDriverCursorSize",
                CURSOR_SIZES
                    .iter()
                    .find(|(token, _)| *token == next)
                    .map(|(_, value)| *value)
                    .ok_or(Error::Unsupported("cursor-size token"))?,
            )?;
        }
        _ => return Err(Error::Unsupported("accessibility field")),
    }
    announce()
}
