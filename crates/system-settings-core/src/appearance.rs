//! Appearance pane — keys trapped 2026-09-02 on 26.5.1 (25F80).
//! See `docs/re/appearance.md`.

use crate::notify;
use crate::prefs;
use crate::skylight;
use crate::{Error, Result};

/// Settings → Icon, widget & folder color picker values.
pub const ICON_TINTS: &[&str] = &[
    "Other", "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink", "Graphite",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
    Auto,
}

impl Theme {
    const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::Auto];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Auto => "auto",
        }
    }

    /// Stable v1 C ABI value used for typed Appearance enum reads.
    pub const fn wire_value(self) -> u32 {
        match self {
            Self::Light => 0,
            Self::Dark => 1,
            Self::Auto => 2,
        }
    }

    pub const fn options() -> &'static [Self] {
        &Self::ALL
    }

    pub fn cycle(self, delta: i32) -> Self {
        cycle3(self, delta, &Self::ALL)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassStyle {
    Clear,
    Tinted,
}

impl GlassStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Tinted => "tinted",
        }
    }

    pub fn cycle(self, _delta: i32) -> Self {
        match self {
            Self::Clear => Self::Tinted,
            Self::Tinted => Self::Clear,
        }
    }
}

/// `AppleAccentColor` integers as used by Appearance.appex.
/// Graphite uses `AppleAquaColorVariant = 6` (trapped mapping filled as we click).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentColor {
    Multicolor,
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Graphite,
}

impl AccentColor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Multicolor => "multicolor",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Graphite => "graphite",
        }
    }

    const ALL: [AccentColor; 9] = [
        Self::Multicolor,
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Graphite,
    ];

    /// Stable v1 C ABI value used for typed Appearance enum reads.
    pub const fn wire_value(self) -> u32 {
        match self {
            Self::Multicolor => 0,
            Self::Blue => 1,
            Self::Purple => 2,
            Self::Pink => 3,
            Self::Red => 4,
            Self::Orange => 5,
            Self::Yellow => 6,
            Self::Green => 7,
            Self::Graphite => 8,
        }
    }

    pub const fn options() -> &'static [Self] {
        &Self::ALL
    }

    pub fn cycle(self, delta: i32) -> Self {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        let n = Self::ALL.len() as i32;
        let j = (((i as i32 + delta) % n) + n) % n;
        Self::ALL[j as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStyle {
    Default,
    Dark,
    Clear,
    Tinted,
}

impl IconStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Dark => "dark",
            Self::Clear => "clear",
            Self::Tinted => "tinted",
        }
    }

    const ALL: [IconStyle; 4] = [Self::Default, Self::Dark, Self::Clear, Self::Tinted];

    pub fn cycle(self, delta: i32) -> Self {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        let n = Self::ALL.len() as i32;
        let j = (((i as i32 + delta) % n) + n) % n;
        Self::ALL[j as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconTheme {
    Light,
    Dark,
    Auto,
}

impl IconTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Auto => "auto",
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        cycle3(self, delta, &[Self::Light, Self::Dark, Self::Auto])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarIconSize {
    Small,
    Medium,
    Large,
}

impl SidebarIconSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        cycle3(self, delta, &[Self::Small, Self::Medium, Self::Large])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollBars {
    Automatic,
    WhenScrolling,
    Always,
}

impl ScrollBars {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::WhenScrolling => "when-scrolling",
            Self::Always => "always",
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        cycle3(
            self,
            delta,
            &[Self::Automatic, Self::WhenScrolling, Self::Always],
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollBarClick {
    NextPage,
    JumpToSpot,
}

impl ScrollBarClick {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NextPage => "next-page",
            Self::JumpToSpot => "jump",
        }
    }

    pub fn cycle(self, _delta: i32) -> Self {
        match self {
            Self::NextPage => Self::JumpToSpot,
            Self::JumpToSpot => Self::NextPage,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub theme: Theme,
    pub glass: GlassStyle,
    /// Liquid Glass Tint Amount — public percent `0`…`100`, store `NSGlassTintAmount` 0…1.
    pub glass_tint_amount: String,
    pub accent: AccentColor,
    pub highlight: String,
    pub icon_style: IconStyle,
    pub icon_theme: IconTheme,
    pub icon_tint: String,
    pub sidebar: SidebarIconSize,
    pub wallpaper_tint: bool,
    pub scroll_bars: ScrollBars,
    pub scroll_click: ScrollBarClick,
}

fn cycle3<T: Copy + PartialEq>(cur: T, delta: i32, all: &[T]) -> T {
    let i = all.iter().position(|a| *a == cur).unwrap_or(0);
    let n = all.len() as i32;
    let j = (((i as i32 + delta) % n) + n) % n;
    all[j as usize]
}

pub fn get() -> Result<Appearance> {
    let theme = match (
        prefs::get_string("AppleInterfaceStyle")?,
        prefs::get_bool("AppleInterfaceStyleSwitchesAutomatically")?,
    ) {
        (_, Some(true)) => Theme::Auto,
        (Some(s), _) if s.eq_ignore_ascii_case("dark") => Theme::Dark,
        _ => Theme::Light,
    };

    let glass = if prefs::get_bool("NSGlassDiffusionSetting")?.unwrap_or(false) {
        GlassStyle::Tinted
    } else {
        GlassStyle::Clear
    };

    // Trapped 2026-12-05 on 27.2.1: AXSlider "Liquid Glass Tint Amount" increment
    // writes NSGlassTintAmount float (0.0 → 0.1 → 0.2…). Buddy key is separate.
    let glass_tint_amount = glass_tint_amount_token(
        prefs::get_f32("NSGlassTintAmount")?.unwrap_or(0.0),
    );

    let aqua = prefs::get_i32("AppleAquaColorVariant")?.unwrap_or(1);
    let accent_n = prefs::get_i32("AppleAccentColor")?;
    let accent = match (accent_n, aqua) {
        (_, 6) => AccentColor::Graphite,
        (Some(-1), _) | (None, _) => AccentColor::Multicolor,
        (Some(5), _) => AccentColor::Purple,
        (Some(6), _) => AccentColor::Pink,
        (Some(0), _) => AccentColor::Red,
        (Some(1), _) => AccentColor::Orange,
        (Some(2), _) => AccentColor::Yellow,
        (Some(3), _) => AccentColor::Green,
        (Some(4), _) => AccentColor::Blue,
        _ => AccentColor::Blue,
    };

    let highlight = prefs::get_string("AppleHighlightColor")?
        .unwrap_or_else(|| "0.2039 0.3294 0.5411 1.00".into());

    // Discriminator is AppleIconAppearanceTheme (Style stays "Tinted" even for Clear).
    // Default deletes Theme. Clear+Auto writes ClearAutomatic. Tinted+Auto writes TintedAutomatic.
    let icon_theme_key = prefs::get_string("AppleIconAppearanceTheme")?;
    let icon_style = match icon_theme_key.as_deref() {
        None => IconStyle::Default,
        Some(t) if t.starts_with("Clear") => IconStyle::Clear,
        Some(t) if t.starts_with("Regular") || t.starts_with("Dark") => IconStyle::Dark,
        Some(t) if t.starts_with("Default") => IconStyle::Default,
        Some(t) if t.starts_with("Tinted") => IconStyle::Tinted,
        _ => IconStyle::Tinted,
    };
    let icon_theme = match icon_theme_key.as_deref() {
        Some(t) if t.ends_with("Light") => IconTheme::Light,
        Some(t) if t.ends_with("Dark") && !t.ends_with("Automatic") => IconTheme::Dark,
        Some(t) if t.ends_with("Automatic") => IconTheme::Auto,
        _ => match prefs::get_string("AppleIconAppearanceMode")?.as_deref() {
            Some("Light") => IconTheme::Light,
            Some("Dark") => IconTheme::Dark,
            _ => IconTheme::Auto,
        },
    };

    let icon_tint =
        prefs::get_string("AppleIconAppearanceTintColor")?.unwrap_or_else(|| "Other".into());

    let sidebar = match prefs::get_i32("NSTableViewDefaultSizeMode")? {
        Some(1) => SidebarIconSize::Small,
        Some(3) => SidebarIconSize::Large,
        _ => SidebarIconSize::Medium,
    };

    // UI ON (default) when AppleReduceDesktopTinting is absent/false.
    let wallpaper_tint = !prefs::get_bool("AppleReduceDesktopTinting")?.unwrap_or(false);

    let scroll_bars = match prefs::get_string("AppleShowScrollBars")?.as_deref() {
        Some("WhenScrolling") => ScrollBars::WhenScrolling,
        Some("Always") => ScrollBars::Always,
        _ => ScrollBars::Automatic,
    };

    // Tahoe stored this as an integer; Golden Gate's Settings writes a
    // CFBoolean. Preserve both representations so a live Settings change is
    // visible to the crate immediately.
    let scroll_click = match prefs::get_i32("AppleScrollerPagingBehavior")? {
        Some(1) => ScrollBarClick::JumpToSpot,
        Some(_) => ScrollBarClick::NextPage,
        None if prefs::get_bool("AppleScrollerPagingBehavior")? == Some(true) => {
            ScrollBarClick::JumpToSpot
        }
        None => ScrollBarClick::NextPage,
    };

    Ok(Appearance {
        theme,
        glass,
        glass_tint_amount,
        accent,
        highlight,
        icon_style,
        icon_theme,
        icon_tint,
        sidebar,
        wallpaper_tint,
        scroll_bars,
        scroll_click,
    })
}

fn glass_tint_amount_token(value: f32) -> String {
    format!("{}", (value.clamp(0.0, 1.0) * 100.0).round() as i32)
}

fn parse_glass_tint_amount(raw: &str) -> Result<f32> {
    // The public API and Slint slider both send a percent in the range 0…100.
    let number: f32 = raw
        .parse()
        .map_err(|_| Error::Unsupported("liquid-glass-tint-amount 0-100"))?;
    if !number.is_finite() {
        return Err(Error::Unsupported("liquid-glass-tint-amount 0-100"));
    }
    Ok((number / 100.0).clamp(0.0, 1.0))
}

pub fn set_glass_tint_amount(raw: &str) -> Result<()> {
    let value = parse_glass_tint_amount(raw)?;
    prefs::set_f32("NSGlassTintAmount", value)?;
    // Same notify path as Clear/Tinted; live visual may need pane re-entry.
    notify::post(notify::APPLE_INTERFACE_THEME)
}

pub fn set_theme(theme: Theme) -> Result<()> {
    match theme {
        Theme::Light => {
            prefs::remove("AppleInterfaceStyle")?;
            prefs::remove("AppleInterfaceStyleSwitchesAutomatically")?;
            skylight::apply_theme(false, false);
        }
        Theme::Dark => {
            prefs::set_string("AppleInterfaceStyle", "Dark")?;
            prefs::remove("AppleInterfaceStyleSwitchesAutomatically")?;
            skylight::apply_theme(true, false);
        }
        Theme::Auto => {
            prefs::remove("AppleInterfaceStyle")?;
            prefs::set_bool("AppleInterfaceStyleSwitchesAutomatically", true)?;
            skylight::apply_theme(false, true);
        }
    }
    notify::post(notify::APPLE_INTERFACE_THEME)
}

pub fn set_glass(style: GlassStyle) -> Result<()> {
    // Trapped: Tinted writes NSGlassDiffusionSetting = 1; Clear = 0.
    prefs::set_bool(
        "NSGlassDiffusionSetting",
        matches!(style, GlassStyle::Tinted),
    )?;
    notify::post(notify::APPLE_INTERFACE_THEME)
}

pub fn set_accent(color: AccentColor) -> Result<()> {
    // AppKit `NSUserAccentColor`: Graphite=-1, Multicolor=-2/-3, named 0…6.
    // `NSColorSetUserAccentColor` writes Accent+Aqua, updates
    // `globalCachedAccentColor`, posts `AppleAquaColorVariantChanged`.
    // Prefs-only left chrome on the previous color until relaunch.
    let key = match color {
        AccentColor::Graphite => -1,
        AccentColor::Multicolor => crate::appkit_color::multicolor_key(),
        AccentColor::Red => 0,
        AccentColor::Orange => 1,
        AccentColor::Yellow => 2,
        AccentColor::Green => 3,
        AccentColor::Blue => 4,
        AccentColor::Purple => 5,
        AccentColor::Pink => 6,
    };
    crate::appkit_color::set_user_accent(key);
    match color {
        AccentColor::Graphite => {
            prefs::set_i32("AppleAquaColorVariant", 6)?;
            prefs::set_i32("AppleAccentColor", -1)?;
        }
        AccentColor::Multicolor => {
            prefs::set_i32("AppleAquaColorVariant", 1)?;
            prefs::remove("AppleAccentColor")?;
        }
        AccentColor::Red
        | AccentColor::Orange
        | AccentColor::Yellow
        | AccentColor::Green
        | AccentColor::Blue
        | AccentColor::Purple
        | AccentColor::Pink => {
            prefs::set_i32("AppleAquaColorVariant", 1)?;
            prefs::set_i32("AppleAccentColor", key as i32)?;
        }
    }
    // Settings also commits AppleAccentColorVariant (RGB string). Leaving it
    // stale is why chrome kept the previous accent after an integer-only write.
    match color {
        AccentColor::Multicolor => prefs::remove("AppleAccentColorVariant")?,
        named => {
            if let Some(rgb) = highlight_store(named.as_str()) {
                prefs::set_string("AppleAccentColorVariant", rgb)?;
            }
        }
    }
    notify::post(notify::APPLE_AQUA_VARIANT)?;
    notify::post(notify::NS_SYSTEM_COLOR)?;
    notify::post(notify::APPLE_COLOR)
}

fn icon_theme_suffix(theme: IconTheme) -> &'static str {
    match theme {
        IconTheme::Light => "Light",
        IconTheme::Dark => "Dark",
        IconTheme::Auto => "Automatic",
    }
}

fn current_icon_theme() -> Result<IconTheme> {
    Ok(get()?.icon_theme)
}

pub fn set_icon_style(style: IconStyle) -> Result<()> {
    match style {
        IconStyle::Default => {
            prefs::remove("AppleIconAppearanceTheme")?;
            notify::post_icon_appearance()
        }
        other => {
            let prefix = match other {
                IconStyle::Dark => "Regular",
                IconStyle::Clear => "Clear",
                IconStyle::Tinted => "Tinted",
                IconStyle::Default => unreachable!(),
            };
            let theme = format!("{prefix}{}", icon_theme_suffix(current_icon_theme()?));
            prefs::set_string("AppleIconAppearanceTheme", &theme)?;
            notify::post_icon_appearance()
        }
    }
}

pub fn set_icon_theme(theme: IconTheme) -> Result<()> {
    let mode = match theme {
        IconTheme::Light => "Light",
        IconTheme::Dark => "Dark",
        IconTheme::Auto => "Auto",
    };
    prefs::set_string("AppleIconAppearanceMode", mode)?;
    let style = get()?.icon_style;
    if style != IconStyle::Default {
        set_icon_style(style)?;
    }
    notify::post_icon_appearance()
}

pub fn set_highlight(value: &str) -> Result<()> {
    prefs::set_string("AppleHighlightColor", value)?;
    notify::post(notify::APPLE_COLOR)
}

/// Settings "Text highlight color" popup — same names as the Color wells.
pub const HIGHLIGHT_NAMES: &[&str] = &[
    "blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite",
];

/// Settings highlight popup → `AppleHighlightColor`. Named suffix or host Blue RGB.
pub fn highlight_label(raw: &str) -> &'static str {
    let last = raw.rsplit(' ').next().unwrap_or("");
    match last {
        "Green" => "green",
        "Purple" => "purple",
        "Pink" => "pink",
        "Red" => "red",
        "Orange" => "orange",
        "Yellow" => "yellow",
        "Graphite" => "graphite",
        "Blue" => "blue",
        _ if raw.starts_with("0.2039") || raw.starts_with("0.698039") => "blue",
        _ => "custom",
    }
}

fn highlight_store(name: &str) -> Option<&'static str> {
    match name {
        // Host Blue home (2026-09-02) plus AppKit named presets used by the
        // Appearance.appex highlight popup (Green trapped live on 26.5.1).
        "blue" => Some("0.698039 0.843137 1.000000 Blue"),
        "purple" => Some("0.968627 0.831373 1.000000 Purple"),
        "pink" => Some("1.000000 0.749020 0.823529 Pink"),
        "red" => Some("1.000000 0.733333 0.721569 Red"),
        "orange" => Some("1.000000 0.874510 0.701961 Orange"),
        "yellow" => Some("1.000000 0.937255 0.690196 Yellow"),
        "green" => Some("0.752941 0.964706 0.678431 Green"),
        "graphite" => Some("0.847059 0.847059 0.862745 Graphite"),
        _ => None,
    }
}

/// Named tints: `Other`, `Red`, `Blue`, … Trapped 2026-09-02: menu item → `Red`.
pub fn set_icon_tint(name: &str) -> Result<()> {
    if !ICON_TINTS.contains(&name) {
        return Err(Error::Unsupported("icon-tint"));
    }
    prefs::set_string("AppleIconAppearanceTintColor", name)?;
    notify::post_icon_appearance()
}

pub fn set_sidebar(size: SidebarIconSize) -> Result<()> {
    let n = match size {
        SidebarIconSize::Small => 1,
        SidebarIconSize::Medium => 2,
        SidebarIconSize::Large => 3,
    };
    prefs::set_i32("NSTableViewDefaultSizeMode", n)?;
    notify::post(notify::APPLE_SIDEBAR)
}

pub fn set_wallpaper_tint(on: bool) -> Result<()> {
    prefs::set_bool("AppleReduceDesktopTinting", !on)?;
    notify::post(notify::APPLE_DESKTOP_TINT)
}

pub fn set_scroll_bars(mode: ScrollBars) -> Result<()> {
    let s = match mode {
        ScrollBars::Automatic => "Automatic",
        ScrollBars::WhenScrolling => "WhenScrolling",
        ScrollBars::Always => "Always",
    };
    prefs::set_string("AppleShowScrollBars", s)?;
    notify::post(notify::APPLE_SCROLL_BARS)
}

pub fn set_scroll_click(mode: ScrollBarClick) -> Result<()> {
    prefs::set_i32(
        "AppleScrollerPagingBehavior",
        match mode {
            ScrollBarClick::NextPage => 0,
            ScrollBarClick::JumpToSpot => 1,
        },
    )?;
    notify::post(notify::APPLE_SCROLL_BARS)
}

pub fn apply_field(key: &str, next: &str) -> Result<()> {
    match key {
        "theme" => match next {
            "light" => set_theme(Theme::Light),
            "dark" => set_theme(Theme::Dark),
            "auto" => set_theme(Theme::Auto),
            _ => Err(Error::Unsupported("theme")),
        },
        "liquid-glass" => match next {
            "clear" => set_glass(GlassStyle::Clear),
            "tinted" => set_glass(GlassStyle::Tinted),
            _ => Err(Error::Unsupported("liquid-glass")),
        },
        "liquid-glass-tint-amount" => set_glass_tint_amount(next),
        "accent" => {
            let c = AccentColor::ALL
                .iter()
                .copied()
                .find(|a| a.as_str() == next)
                .ok_or(Error::Unsupported("accent"))?;
            set_accent(c)
        }
        "icon-style" => {
            let s = IconStyle::ALL
                .iter()
                .copied()
                .find(|a| a.as_str() == next)
                .ok_or(Error::Unsupported("icon-style"))?;
            set_icon_style(s)
        }
        "icon-theme" => match next {
            "light" => set_icon_theme(IconTheme::Light),
            "dark" => set_icon_theme(IconTheme::Dark),
            "auto" => set_icon_theme(IconTheme::Auto),
            _ => Err(Error::Unsupported("icon-theme")),
        },
        "icon-tint" => set_icon_tint(next),
        "highlight" => {
            let value = highlight_store(next).ok_or(Error::Unsupported("highlight"))?;
            set_highlight(value)
        }
        "sidebar" => match next {
            "small" => set_sidebar(SidebarIconSize::Small),
            "medium" => set_sidebar(SidebarIconSize::Medium),
            "large" => set_sidebar(SidebarIconSize::Large),
            _ => Err(Error::Unsupported("sidebar")),
        },
        "wallpaper-tint" => match next {
            "on" => set_wallpaper_tint(true),
            "off" => set_wallpaper_tint(false),
            _ => Err(Error::Unsupported("wallpaper-tint expects on/off")),
        },
        "scroll-bars" => match next {
            "automatic" => set_scroll_bars(ScrollBars::Automatic),
            "when-scrolling" => set_scroll_bars(ScrollBars::WhenScrolling),
            "always" => set_scroll_bars(ScrollBars::Always),
            _ => Err(Error::Unsupported("scroll-bars")),
        },
        "scroll-click" => match next {
            "next-page" => set_scroll_click(ScrollBarClick::NextPage),
            "jump" => set_scroll_click(ScrollBarClick::JumpToSpot),
            _ => Err(Error::Unsupported("scroll-click")),
        },
        _ => Err(Error::Unsupported("appearance field")),
    }
}

#[cfg(test)]
mod slider_percent_tests {
    use super::{glass_tint_amount_token, parse_glass_tint_amount};

    #[test]
    fn glass_tint_input_is_always_a_public_percentage() {
        for (input, expected) in [("0", 0.0), ("1", 0.01), ("50", 0.5), ("100", 1.0)] {
            let actual = parse_glass_tint_amount(input).expect("valid percent");
            assert!((actual - expected).abs() < f32::EPSILON, "{input} -> {actual}");
            assert_eq!(glass_tint_amount_token(actual), input);
        }
    }

    #[test]
    fn glass_tint_input_rejects_non_finite_numbers() {
        assert!(parse_glass_tint_amount("NaN").is_err());
        assert!(parse_glass_tint_amount("inf").is_err());
    }
}
