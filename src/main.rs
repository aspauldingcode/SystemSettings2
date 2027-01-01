use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::rc::Rc;

use slint::{ModelRc, SharedString, Timer, VecModel};
use system_settings_core::accessibility;
use system_settings_core::account_panes;
use system_settings_core::airdrop;
use system_settings_core::appearance::{self, Appearance};
use system_settings_core::apple_account;
use system_settings_core::battery;
use system_settings_core::bluetooth;
use system_settings_core::catalog::{self, Access};
use system_settings_core::date_time;
use system_settings_core::desktop_dock;
use system_settings_core::displays;
use system_settings_core::focus;
use system_settings_core::general;
use system_settings_core::keyboard;
use system_settings_core::language_region;
use system_settings_core::lock_screen;
use system_settings_core::location;
use system_settings_core::login_items;
use system_settings_core::menu_bar;
use system_settings_core::mouse;
use system_settings_core::network;
use system_settings_core::notifications;
use system_settings_core::printers;
use system_settings_core::privacy;
use system_settings_core::profiles;
use system_settings_core::screen_time;
use system_settings_core::sharing_pane;
use system_settings_core::sidebar;
use system_settings_core::siri;
use system_settings_core::software_update;
use system_settings_core::sound;
use system_settings_core::spotlight;
use system_settings_core::startup_disk;
use system_settings_core::storage;
use system_settings_core::time_machine;
use system_settings_core::touch_id::{self, EnrollFocusHost};
use system_settings_core::trackpad;
use system_settings_core::users_groups;
use system_settings_core::vpn;
use system_settings_core::wallpaper;
use system_settings_core::wifi;

mod single_instance;

slint::include_modules!();

struct SlintEnrollHost;

impl touch_id::EnrollFocusHost for SlintEnrollHost {
    const INTERRUPTS_ENROLL_ON_UNFOCUS: bool = true;

    fn report_unfocused() {
        touch_id::enroll_unfocused();
    }
}

const _: () = touch_id::require_enroll_focus::<SlintEnrollHost>();

#[derive(Clone, Copy)]
enum FileFilter {
    Image,
    App,
    Profile,
    Any,
}

#[derive(Clone, Copy)]
enum Kind {
    Toggle,
    Cycle(&'static [&'static str]),
    Slider,
    Text,
    Action,
    File(FileFilter),
    Enter,
    Fixed,
}

#[derive(Clone)]
struct LiveField {
    key: String,
    value: String,
    kind: Kind,
    revealed: bool,
    label: String,
    group: String,
    hint: String,
    photo: String,
}

#[derive(Clone)]
struct Page {
    id: &'static str,
    label: &'static str,
    store: &'static str,
    parent: Option<&'static str>,
    fields: Vec<LiveField>,
}

struct State {
    pages: Vec<Page>,
    sidebar: Vec<usize>,
    nav: usize,
    field: usize,
    child: Option<usize>,
    route: Option<privacy::PrivacyRoute>,
    touch_id_print: String,
    touch_id_delete: String,
    users_groups_user: String,
    apple_account_device: String,
    apple_account_member: String,
}

fn s(text: &str) -> SharedString {
    SharedString::from(text)
}

fn hosted_page_id(pane_id: &str) -> &str {
    match pane_id {
        "autofill-passwords" => "passwords",
        other => other,
    }
}

fn general_hub() -> Vec<LiveField> {
    general::hosted_panes()
        .iter()
        .map(|pane| {
            row(
                "",
                pane.title,
                hosted_page_id(pane.id),
                "›",
                Kind::Enter,
                "",
            )
        })
        .collect()
}

fn about_fields() -> Vec<LiveField> {
    let about = general::get().about;
    let mut fields = vec![
        live("name", &about.name, Kind::Text),
        live("model", &about.model_name, Kind::Fixed),
    ];
    if !about.model_year.is_empty() {
        fields.push(live("config", &about.model_year, Kind::Fixed));
    }
    fields.extend([
        live("chip", &about.chip, Kind::Fixed),
        live("memory", &about.memory, Kind::Fixed),
        live("serial", &about.serial, Kind::Fixed),
        live("macos", &about.os_name, Kind::Fixed),
        live(
            "version",
            &format!("Version {}", about.os_version),
            Kind::Fixed,
        ),
    ]);
    fields
}

fn wallpaper_fields() -> Vec<LiveField> {
    let w = wallpaper::status().ok();
    vec![
        live(
            "selection",
            w.as_ref().map(|s| s.selection.as_str()).unwrap_or("—"),
            Kind::Text,
        ),
        live(
            "color",
            w.as_ref()
                .map(|s| {
                    s.selection.strip_prefix("color:").unwrap_or(
                        if s.selection.starts_with("color:") {
                            s.selection.as_str()
                        } else {
                            "—"
                        },
                    )
                })
                .unwrap_or("—"),
            Kind::Cycle(&[
                "black",
                "blue-violet",
                "cyan",
                "dusty-rose",
                "electric-blue",
                "gold",
                "gold-2",
                "ocher",
                "plum",
                "red-orange",
                "rose-gold",
                "silver",
                "soft-pink",
                "space-gray",
                "space-gray-pro",
                "stone",
                "teal",
                "turquoise-green",
                "yellow",
                "shuffle",
                "random",
            ]),
        ),
        live("custom-color", "#808080", Kind::Text),
        live(
            "dynamic-style",
            w.as_ref()
                .map(|s| s.dynamic_style.as_str())
                .unwrap_or("automatic"),
            Kind::Cycle(wallpaper::DYNAMIC_STYLES),
        ),
        live(
            "shuffle-interval",
            w.as_ref()
                .map(|s| s.shuffle_interval.as_str())
                .unwrap_or("—"),
            if w.as_ref().is_some_and(|s| s.selection == "color:shuffle") {
                Kind::Cycle(wallpaper::SHUFFLE_INTERVAL_TOKENS)
            } else {
                Kind::Fixed
            },
        ),
        live(
            "shuffle-randomly",
            w.as_ref()
                .map(|s| s.shuffle_randomly.as_str())
                .unwrap_or("—"),
            if w.as_ref().is_some_and(|s| s.selection == "color:shuffle") {
                Kind::Toggle
            } else {
                Kind::Fixed
            },
        ),
        live(
            "gradient",
            w.as_ref().map(|s| s.gradient.as_str()).unwrap_or("—"),
            if w.as_ref().is_some_and(|s| s.selection == "color:shuffle") {
                Kind::Toggle
            } else {
                Kind::Fixed
            },
        ),
        live(
            "placement",
            w.as_ref().map(|s| s.placement.as_str()).unwrap_or("?"),
            Kind::Cycle(&["crop", "fit", "stretch", "center"]),
        ),
        live(
            "all-spaces",
            if w.as_ref().map(|s| s.show_on_all_spaces).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "desktop",
            &short_url(w.as_ref().and_then(|s| s.desktop.as_deref())),
            Kind::File(FileFilter::Image),
        ),
        live(
            "idle",
            &short_url(w.as_ref().and_then(|s| s.idle.as_deref())),
            Kind::File(FileFilter::Image),
        ),
        live("import-photo", "choose…", Kind::File(FileFilter::Image)),
        live(
            "saver-delay",
            &format_saver_delay(w.as_ref().map(|s| s.screen_saver_idle_seconds).unwrap_or(0)),
            Kind::Cycle(&["1m", "2m", "5m", "10m", "20m", "30m", "1h", "2h", "never"]),
        ),
        live("lock-screen-settings", "run", Kind::Action),
        live(
            "saver-mode",
            w.as_ref()
                .map(|s| s.screen_saver_mode.as_str())
                .unwrap_or("custom"),
            Kind::Cycle(&["custom", "automatic"]),
        ),
        live(
            "clock-font",
            w.as_ref().map(|s| s.clock.font.as_str()).unwrap_or("soft"),
            Kind::Cycle(wallpaper::CLOCK_FONTS),
        ),
        live(
            "clock-weight",
            &w.as_ref()
                .map(|s| s.clock.weight.to_string())
                .unwrap_or_else(|| "361".into()),
            Kind::Cycle(wallpaper::CLOCK_WEIGHTS),
        ),
        live(
            "clock-large",
            w.as_ref()
                .map(|s| s.clock.large.as_str())
                .unwrap_or("on-lock-screen"),
            Kind::Cycle(&["on-saver-and-lock", "on-lock-screen", "never"]),
        ),
    ]
}

fn settings_page(id: &'static str, fields: Vec<LiveField>) -> Page {
    page(id, sidebar::title(id), fields)
}

fn settings_shell(id: &'static str) -> Page {
    settings_page(id, Vec::new())
}

fn nested_shell(
    id: &'static str,
    label: &'static str,
    store: &'static str,
    parent: &'static str,
) -> Page {
    Page {
        id,
        label,
        store,
        parent: Some(parent),
        fields: Vec::new(),
    }
}

fn seed() -> Vec<Page> {
    // Shells only — crate get() / scans run in refresh() for the visible page.
    let pages = vec![
        settings_shell("apple-account"),
        nested_shell(
            "apple-account-personal",
            "Personal Information",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-security",
            "Sign-In & Security",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-payment",
            "Payment & Shipping",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-icloud",
            "iCloud",
            "icloud",
            "apple-account",
        ),
        nested_shell(
            "apple-account-family",
            "Family",
            "family",
            "apple-account",
        ),
        nested_shell(
            "apple-account-family-member",
            "Family",
            "family",
            "apple-account-family",
        ),
        nested_shell(
            "apple-account-family-recommended",
            "Recommended for Your Family",
            "family",
            "apple-account-family",
        ),
        nested_shell(
            "apple-account-family-subscriptions",
            "Subscriptions",
            "family",
            "apple-account-family",
        ),
        nested_shell(
            "apple-account-family-purchase-sharing",
            "Purchase Sharing",
            "family",
            "apple-account-family",
        ),
        nested_shell(
            "apple-account-family-location-sharing",
            "Location Sharing",
            "family",
            "apple-account-family",
        ),
        nested_shell(
            "apple-account-media",
            "Media & Purchases",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-siwa",
            "Sign in with Apple",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-ckv",
            "Contact Key Verification",
            "apple-account",
            "apple-account",
        ),
        nested_shell(
            "apple-account-device",
            "Device",
            "apple-account",
            "apple-account",
        ),
        settings_shell("family"),
        nested_shell("family-member", "Family", "family", "family"),
        nested_shell(
            "family-recommended",
            "Recommended for Your Family",
            "family",
            "family",
        ),
        nested_shell(
            "family-subscriptions",
            "Subscriptions",
            "family",
            "family",
        ),
        nested_shell(
            "family-purchase-sharing",
            "Purchase Sharing",
            "family",
            "family",
        ),
        nested_shell(
            "family-location-sharing",
            "Location Sharing",
            "family",
            "family",
        ),
        settings_shell("follow-up"),
        settings_shell("wifi"),
        nested_shell("wifi-details", "Details", "wifi", "wifi"),
        nested_shell("wifi-advanced", "Advanced", "wifi", "wifi"),
        settings_shell("bluetooth"),
        nested_shell("bluetooth-advanced", "Advanced", "bluetooth", "bluetooth"),
        settings_shell("network"),
        settings_shell("vpn"),
        settings_shell("battery"),
        nested_shell("battery-options", "Options", "battery", "battery"),
        settings_shell("class-progress"),
        settings_shell("classroom"),
        settings_shell("general"),
        settings_shell("accessibility"),
        settings_shell("appearance"),
        settings_shell("siri"),
        settings_shell("desktop-dock"),
        settings_shell("displays"),
        settings_shell("menu-bar"),
        settings_shell("spotlight"),
        settings_shell("wallpaper"),
        settings_shell("notifications"),
        settings_shell("sound"),
        nested_shell("sound-output", "Output", "sound", "sound"),
        nested_shell("sound-input", "Input", "sound", "sound"),
        settings_shell("focus"),
        settings_shell("screen-time"),
        nested_shell(
            "screen-time-activity",
            "App & Website Activity",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-distance",
            "Screen Distance",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-communication",
            "Communication Limits",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-safety",
            "Communication Safety",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-privacy",
            "Content & Privacy",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-limits",
            "App Limits",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-downtime",
            "Downtime",
            "screen-time",
            "screen-time",
        ),
        nested_shell(
            "screen-time-allowed",
            "Always Allowed",
            "screen-time",
            "screen-time",
        ),
        settings_shell("lock-screen"),
        settings_shell("privacy"),
        nested_shell("privacy-location", "Location Services", "privacy", "privacy"),
        nested_shell("privacy-contacts", "Contacts", "privacy", "privacy"),
        nested_shell("privacy-calendars", "Calendars", "privacy", "privacy"),
        nested_shell("privacy-reminders", "Reminders", "privacy", "privacy"),
        nested_shell("privacy-photos", "Photos", "privacy", "privacy"),
        nested_shell("privacy-bluetooth", "Bluetooth", "privacy", "privacy"),
        nested_shell("privacy-local-network", "Local Network", "privacy", "privacy"),
        nested_shell("privacy-microphone", "Microphone", "privacy", "privacy"),
        nested_shell("privacy-camera", "Camera", "privacy", "privacy"),
        nested_shell("privacy-motion-fitness", "Motion & Fitness", "privacy", "privacy"),
        nested_shell("privacy-home", "Home", "privacy", "privacy"),
        nested_shell(
            "privacy-speech-recognition",
            "Speech Recognition",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-media",
            "Media & Apple Music",
            "privacy",
            "privacy",
        ),
        nested_shell("privacy-files-folders", "Files & Folders", "privacy", "privacy"),
        nested_shell(
            "privacy-full-disk-access",
            "Full Disk Access",
            "privacy",
            "privacy",
        ),
        nested_shell("privacy-focus", "Focus", "privacy", "privacy"),
        nested_shell(
            "privacy-accessibility",
            "Device Control and Data Access",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-input-monitoring",
            "Input Monitoring",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-remote-desktop",
            "Remote Desktop",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-screen-recording",
            "Screen & System Audio Recording",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-passkeys",
            "Passkeys Access for Web Browsers",
            "privacy",
            "privacy",
        ),
        nested_shell("privacy-automation", "Automation", "privacy", "privacy"),
        nested_shell(
            "privacy-app-management",
            "App Management",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-developer-tools",
            "Developer Tools",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-pasteboard",
            "Paste from Other Apps",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-analytics",
            "Analytics & Improvements",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-advertising",
            "Apple Advertising",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-apple-intelligence-report",
            "Apple Intelligence Report",
            "privacy",
            "privacy",
        ),
        nested_shell(
            "privacy-location-access-report",
            "Location Access Report",
            "privacy",
            "privacy",
        ),
        nested_shell("privacy-security", "Security", "privacy", "privacy"),
        nested_shell("privacy-advanced", "Advanced", "privacy", "privacy"),
        nested_shell("privacy-managed", "Managed", "privacy", "privacy"),
        nested_shell("privacy-accessories", "Accessories", "privacy", "privacy"),
        nested_shell(
            "privacy-system-software",
            "System Software",
            "privacy",
            "privacy",
        ),
        nested_shell("privacy-other", "Other", "privacy", "privacy"),
        settings_shell("touch-id"),
        nested_shell("touch-id-password", "Password", "touch-id", "touch-id"),
        nested_shell("touch-id-print", "Fingerprint", "touch-id", "touch-id"),
        nested_shell("touch-id-enroll", "Add Fingerprint", "touch-id", "touch-id"),
        settings_shell("users-groups"),
        nested_shell("users-groups-user", "User", "users-groups", "users-groups"),
        nested_shell(
            "users-groups-add",
            "Add User",
            "users-groups",
            "users-groups",
        ),
        nested_shell(
            "users-groups-picture",
            "Edit Picture",
            "users-groups",
            "users-groups-user",
        ),
        settings_shell("internet-accounts"),
        settings_shell("game-center"),
        settings_shell("icloud"),
        settings_shell("wallet"),
        settings_shell("headphones"),
        settings_shell("keyboard"),
        nested_shell("keyboard-text-input", "Text Input", "keyboard", "keyboard"),
        nested_shell(
            "keyboard-input-sources",
            "Input Sources",
            "keyboard",
            "keyboard",
        ),
        nested_shell(
            "keyboard-shortcuts",
            "Keyboard Shortcuts",
            "keyboard",
            "keyboard",
        ),
        settings_shell("mouse"),
        settings_shell("trackpad"),
        settings_shell("game-controllers"),
        settings_shell("cds-dvds"),
        settings_shell("printers"),
        settings_shell("home"),
        hosted("about", "About", "general", Vec::new()),
        hosted(
            "passwords",
            "AutoFill & Passwords",
            "passwords",
            Vec::new(),
        ),
        hosted(
            "software-update",
            "Software Update",
            "software-update",
            Vec::new(),
        ),
        hosted("storage", "Storage", "storage", Vec::new()),
        hosted("coverage", "AppleCare & Warranty", "coverage", Vec::new()),
        hosted(
            "airdrop-handoff",
            "AirDrop & Continuity",
            "airdrop-handoff",
            Vec::new(),
        ),
        hosted("date-time", "Date & Time", "date-time", Vec::new()),
        hosted(
            "language-region",
            "Language & Region",
            "language-region",
            Vec::new(),
        ),
        hosted(
            "login-items",
            "Login Items & Extensions",
            "login-items",
            Vec::new(),
        ),
        hosted("sharing", "Sharing", "sharing", Vec::new()),
        hosted("startup-disk", "Startup Disk", "startup-disk", Vec::new()),
        hosted("time-machine", "Time Machine", "time-machine", Vec::new()),
        hosted("profiles", "Device Management", "profiles", Vec::new()),
        hosted(
            "transfer-reset",
            "Transfer or Reset",
            "transfer-reset",
            Vec::new(),
        ),
    ];
    debug_assert_eq!(
        pages
            .iter()
            .filter(|page| page.parent.is_none())
            .map(|page| page.id)
            .collect::<Vec<_>>(),
        sidebar::SIDEBAR
            .iter()
            .map(|pane| pane.id)
            .collect::<Vec<_>>()
    );
    pages
}

fn appearance_fields() -> Vec<LiveField> {
    let a = appearance::get().unwrap_or(Appearance {
        theme: appearance::Theme::Light,
        glass: appearance::GlassStyle::Clear,
        glass_tint_amount: "0".into(),
        accent: appearance::AccentColor::Blue,
        highlight: String::new(),
        icon_style: appearance::IconStyle::Tinted,
        icon_theme: appearance::IconTheme::Auto,
        icon_tint: "Other".into(),
        sidebar: appearance::SidebarIconSize::Medium,
        wallpaper_tint: true,
        scroll_bars: appearance::ScrollBars::Automatic,
        scroll_click: appearance::ScrollBarClick::NextPage,
    });
    vec![
        live(
            "theme",
            a.theme.as_str(),
            Kind::Cycle(&["light", "dark", "auto"]),
        ),
        live(
            "liquid-glass",
            a.glass.as_str(),
            Kind::Cycle(&["clear", "tinted"]),
        ),
        live(
            "liquid-glass-tint-amount",
            &a.glass_tint_amount,
            Kind::Slider,
        ),
        live(
            "accent",
            a.accent.as_str(),
            Kind::Cycle(&[
                "multicolor",
                "blue",
                "purple",
                "pink",
                "red",
                "orange",
                "yellow",
                "green",
                "graphite",
            ]),
        ),
        live(
            "highlight",
            appearance::highlight_label(&a.highlight),
            Kind::Cycle(appearance::HIGHLIGHT_NAMES),
        ),
        live(
            "icon-style",
            a.icon_style.as_str(),
            Kind::Cycle(&["default", "dark", "clear", "tinted"]),
        ),
        live(
            "icon-theme",
            a.icon_theme.as_str(),
            Kind::Cycle(&["light", "dark", "auto"]),
        ),
        live(
            "icon-tint",
            &a.icon_tint,
            Kind::Cycle(appearance::ICON_TINTS),
        ),
        live(
            "sidebar",
            a.sidebar.as_str(),
            Kind::Cycle(&["small", "medium", "large"]),
        ),
        live(
            "wallpaper-tint",
            if a.wallpaper_tint { "on" } else { "off" },
            Kind::Toggle,
        ),
        live(
            "scroll-bars",
            a.scroll_bars.as_str(),
            Kind::Cycle(&["automatic", "when-scrolling", "always"]),
        ),
        live(
            "scroll-click",
            a.scroll_click.as_str(),
            Kind::Cycle(&["next-page", "jump"]),
        ),
    ]
}

fn dock_fields() -> Vec<LiveField> {
    let status = desktop_dock::get().ok();
    let on = |flag: bool| if flag { "on" } else { "off" };
    vec![
        row(
            "Dock",
            "Size",
            "size",
            status.as_ref().map(|d| d.size.as_str()).unwrap_or("medium"),
            Kind::Cycle(&["small", "medium", "large"]),
            "",
        ),
        row(
            "Dock",
            "Magnification",
            "magnification",
            status
                .as_ref()
                .map(|d| d.magnification.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&["off", "small", "large"]),
            "",
        ),
        row(
            "Dock",
            "Dock position on screen",
            "orientation",
            status
                .as_ref()
                .map(|d| d.orientation.as_str())
                .unwrap_or("bottom"),
            Kind::Cycle(&["left", "bottom", "right"]),
            "",
        ),
        row(
            "Dock",
            "Minimized window animation",
            "minimize-effect",
            status
                .as_ref()
                .map(|d| d.minimize_effect.as_str())
                .unwrap_or("genie"),
            Kind::Cycle(&["genie", "scale"]),
            "",
        ),
        row(
            "Dock",
            "Window title bar double-click action",
            "title-bar-double-click",
            status
                .as_ref()
                .map(|d| d.title_bar_double_click.as_str())
                .unwrap_or("zoom"),
            Kind::Cycle(&["minimize", "zoom", "fill"]),
            "",
        ),
        row(
            "Dock",
            "Minimize windows into application icon",
            "minimize-to-application",
            on(status.as_ref().is_some_and(|d| d.minimize_to_application)),
            Kind::Toggle,
            "",
        ),
        row(
            "Dock",
            "Automatically hide and show the Dock",
            "autohide",
            on(status.as_ref().is_some_and(|d| d.autohide)),
            Kind::Toggle,
            "",
        ),
        row(
            "Dock",
            "Animate opening applications",
            "animate-opening",
            on(status.as_ref().is_some_and(|d| d.animate_opening)),
            Kind::Toggle,
            "",
        ),
        row(
            "Dock",
            "Show indicators for open applications",
            "show-process-indicators",
            on(status
                .as_ref()
                .is_some_and(|d| d.show_process_indicators)),
            Kind::Toggle,
            "",
        ),
        row(
            "Dock",
            "Show suggested and recent apps in Dock",
            "show-recents",
            on(status.as_ref().is_some_and(|d| d.show_recents)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Tiled windows have margins",
            "tile-margins",
            on(status.as_ref().is_some_and(|d| d.tile_margins)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Hold ⌥ key while dragging windows to tile",
            "tile-option-accelerator",
            on(status.as_ref().is_some_and(|d| d.tile_option_accelerator)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Ask to keep changes when closing documents",
            "ask-to-keep-changes",
            on(status.as_ref().is_some_and(|d| d.ask_to_keep_changes)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Close windows when quitting an application",
            "close-windows-when-quitting",
            on(status
                .as_ref()
                .is_some_and(|d| d.close_windows_when_quitting)),
            Kind::Toggle,
            "",
        ),
        row(
            "Mission Control",
            "Automatically rearrange Spaces based on most recent use",
            "rearrange-spaces",
            on(status.as_ref().is_some_and(|d| d.rearrange_spaces)),
            Kind::Toggle,
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Stage Manager",
            "stage-manager",
            on(status.as_ref().is_some_and(|d| d.stage_manager)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Default web browser",
            "default-browser",
            status
                .as_ref()
                .map(|d| d.default_browser.as_str())
                .unwrap_or("safari"),
            Kind::Cycle(&["safari", "chrome", "firefox", "edge", "brave", "opera"]),
            "",
        ),
        row(
            "Hot Corners",
            "Shortcuts…",
            "shortcuts",
            "run",
            Kind::Action,
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Show items · On Desktop",
            "show-desktop-items",
            on(status.as_ref().is_some_and(|d| d.show_desktop_items)),
            Kind::Toggle,
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Show items · In Stage Manager",
            "show-stage-manager-items",
            on(status.as_ref().is_some_and(|d| d.show_stage_manager_items)),
            Kind::Toggle,
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Click wallpaper to show desktop",
            "click-wallpaper",
            status
                .as_ref()
                .map(|d| d.click_wallpaper.as_str())
                .unwrap_or("always"),
            Kind::Cycle(&["always", "stage-manager"]),
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Show recent apps in Stage Manager",
            "show-recent-apps",
            on(status.as_ref().is_some_and(|d| d.show_recent_apps)),
            Kind::Toggle,
            "",
        ),
        row(
            "Desktop & Stage Manager",
            "Show windows from an application",
            "stage-manager-windows",
            status
                .as_ref()
                .map(|d| d.stage_manager_windows.as_str())
                .unwrap_or("all-at-once"),
            Kind::Cycle(&["all-at-once", "one-at-a-time"]),
            "",
        ),
        row(
            "Widgets",
            "Show Widgets · On Desktop",
            "show-desktop-widgets",
            on(status.as_ref().is_some_and(|d| d.show_desktop_widgets)),
            Kind::Toggle,
            "",
        ),
        row(
            "Widgets",
            "Show Widgets · In Stage Manager",
            "show-stage-manager-widgets",
            on(status
                .as_ref()
                .is_some_and(|d| d.show_stage_manager_widgets)),
            Kind::Toggle,
            "",
        ),
        row(
            "Widgets",
            "Dim widgets on desktop",
            "dim-widgets",
            status
                .as_ref()
                .map(|d| d.dim_widgets.as_str())
                .unwrap_or("automatic"),
            Kind::Cycle(&["automatic", "always", "never"]),
            "",
        ),
        row(
            "Windows",
            "Prefer tabs when opening documents",
            "prefer-tabs",
            status
                .as_ref()
                .map(|d| d.prefer_tabs.as_str())
                .unwrap_or("in-full-screen"),
            Kind::Cycle(&["never", "always", "in-full-screen"]),
            "",
        ),
        row(
            "Windows",
            "Drag windows to left or right edge of screen to tile",
            "tile-on-edge-drag",
            on(status.as_ref().is_some_and(|d| d.tile_on_edge_drag)),
            Kind::Toggle,
            "",
        ),
        row(
            "Windows",
            "Drag windows to menu bar to fill screen",
            "tile-on-menu-bar",
            on(status.as_ref().is_some_and(|d| d.tile_on_menu_bar)),
            Kind::Toggle,
            "",
        ),
        row(
            "Mission Control",
            "When switching to an application, switch to a Space with open windows for the application",
            "switch-space-on-activate",
            on(status.as_ref().is_some_and(|d| d.switch_space_on_activate)),
            Kind::Toggle,
            "",
        ),
        row(
            "Mission Control",
            "Group windows by application",
            "group-windows-by-application",
            on(status
                .as_ref()
                .is_some_and(|d| d.group_windows_by_application)),
            Kind::Toggle,
            "",
        ),
        row(
            "Mission Control",
            "Displays have separate Spaces",
            "separate-spaces",
            on(status.as_ref().is_some_and(|d| d.separate_spaces)),
            Kind::Toggle,
            "",
        ),
        row(
            "Mission Control",
            "Drag windows to top of screen to enter Mission Control",
            "mission-control-top-drag",
            on(status.as_ref().is_some_and(|d| d.mission_control_top_drag)),
            Kind::Toggle,
            "",
        ),
        row(
            "Hot Corners",
            "Top Left Hot Corner",
            "hot-corner-top-left",
            status
                .as_ref()
                .map(|d| d.hot_corner_top_left.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&[
                "off",
                "mission-control",
                "application-windows",
                "desktop",
                "start-screen-saver",
                "disable-screen-saver",
                "put-display-to-sleep",
                "apps",
                "notification-center",
                "lock-screen",
                "quick-note",
            ]),
            "",
        ),
        row(
            "Hot Corners",
            "Top Right Hot Corner",
            "hot-corner-top-right",
            status
                .as_ref()
                .map(|d| d.hot_corner_top_right.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&[
                "off",
                "mission-control",
                "application-windows",
                "desktop",
                "start-screen-saver",
                "disable-screen-saver",
                "put-display-to-sleep",
                "apps",
                "notification-center",
                "lock-screen",
                "quick-note",
            ]),
            "",
        ),
        row(
            "Hot Corners",
            "Bottom Left Hot Corner",
            "hot-corner-bottom-left",
            status
                .as_ref()
                .map(|d| d.hot_corner_bottom_left.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&[
                "off",
                "mission-control",
                "application-windows",
                "desktop",
                "start-screen-saver",
                "disable-screen-saver",
                "put-display-to-sleep",
                "apps",
                "notification-center",
                "lock-screen",
                "quick-note",
            ]),
            "",
        ),
        row(
            "Hot Corners",
            "Bottom Right Hot Corner",
            "hot-corner-bottom-right",
            status
                .as_ref()
                .map(|d| d.hot_corner_bottom_right.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&[
                "off",
                "mission-control",
                "application-windows",
                "desktop",
                "start-screen-saver",
                "disable-screen-saver",
                "put-display-to-sleep",
                "apps",
                "notification-center",
                "lock-screen",
                "quick-note",
            ]),
            "",
        ),
    ]
}

fn display_fields() -> Vec<LiveField> {
    let status = displays::get().ok();
    vec![
        row(
            "Display",
            "Display",
            "name",
            status
                .as_ref()
                .map(|display| display.name.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "Display",
            "Resolution",
            "resolution",
            status
                .as_ref()
                .map(|display| display.resolution.as_str())
                .unwrap_or("—"),
            Kind::Cycle(displays::RESOLUTIONS),
            "",
        ),
        row(
            "Display",
            "Automatically adjust brightness",
            "auto-brightness",
            on_off(status.as_ref().map(|display| display.automatically_adjust_brightness)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Brightness",
            "brightness",
            status
                .as_ref()
                .map(|display| display.brightness.as_str())
                .unwrap_or("—"),
            Kind::Slider,
            "",
        ),
        row(
            "Display",
            "Night Shift",
            "night-shift",
            status
                .as_ref()
                .map(|display| display.night_shift.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&["off", "sunset-to-sunrise"]),
            "",
        ),
        row(
            "Display",
            "True Tone",
            "true-tone",
            on_off(status.as_ref().map(|display| display.true_tone)),
            Kind::Toggle,
            "",
        ),
    ]
}

fn siri_fields() -> Vec<LiveField> {
    let status = siri::get().ok();
    let mut fields = vec![
        row(
            "Apple Intelligence & Siri",
            "Turn on Apple Intelligence",
            "apple-intelligence",
            on_off(status.as_ref().map(|value| value.apple_intelligence)),
            Kind::Toggle,
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Siri",
            "assistant-enabled",
            on_off(status.as_ref().map(|value| value.assistant_enabled)),
            Kind::Toggle,
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Dictation",
            "dictation-enabled",
            on_off(status.as_ref().map(|value| value.dictation_enabled)),
            Kind::Toggle,
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Listen for",
            "listen-for",
            status
                .as_ref()
                .map(|value| value.listen_for.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&["off", "hey-siri", "siri"]),
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Keyboard shortcut",
            "keyboard-shortcut",
            status
                .as_ref()
                .map(|value| value.keyboard_shortcut.as_str())
                .unwrap_or("hold-microphone"),
            Kind::Fixed,
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Language",
            "language",
            status
                .as_ref()
                .map(|value| value.language.as_str())
                .unwrap_or("en-us"),
            Kind::Cycle(&["en-us", "en-gb", "en-au", "fr-fr", "de-de", "es-es", "ja-jp"]),
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Siri Voice",
            "voice",
            status
                .as_ref()
                .map(|value| value.voice.as_str())
                .unwrap_or("aaron"),
            Kind::Cycle(&["aaron", "nicky", "samantha", "daniel"]),
            "",
        ),
        row(
            "Apple Intelligence & Siri",
            "Siri responses",
            "siri-responses",
            status
                .as_ref()
                .map(|value| value.siri_responses.as_str())
                .unwrap_or("automatic"),
            Kind::Cycle(&[
                "automatic",
                "prefer-silent-responses",
                "prefer-spoken-responses",
            ]),
            "",
        ),
    ];
    if let Some(status) = status.as_ref() {
        for app in &status.suggestion_apps {
            fields.push(row(
                "Siri Suggestions & Privacy",
                &format!("Learn from {}", app.label),
                format!("learn-from:{}", app.bundle_id),
                on_off(Some(app.learn_from)),
                Kind::Toggle,
                "",
            ));
            fields.push(row(
                "Siri Suggestions & Privacy",
                &format!("Show Siri Suggestions for {}", app.label),
                format!("show-suggestions:{}", app.bundle_id),
                on_off(Some(app.show_suggestions)),
                Kind::Toggle,
                "",
            ));
        }
    }
    fields
}

fn trackpad_fields() -> Vec<LiveField> {
    let status = trackpad::get().ok();
    let on = |flag: bool| if flag { "on" } else { "off" };
    vec![
        row(
            "Point & Click",
            "Tracking speed",
            "tracking-speed",
            status
                .as_ref()
                .map(|s| s.tracking_speed.as_str())
                .unwrap_or("medium"),
            Kind::Cycle(trackpad::TRACKING_SPEEDS),
            "",
        ),
        row(
            "Point & Click",
            "Click",
            "click",
            status
                .as_ref()
                .map(|s| s.click.as_str())
                .unwrap_or("medium"),
            Kind::Cycle(trackpad::CLICK_WEIGHTS),
            "",
        ),
        row(
            "Point & Click",
            "Quiet Click",
            "quiet-click",
            on(status.as_ref().is_some_and(|s| s.quiet_click)),
            Kind::Toggle,
            "",
        ),
        row(
            "Point & Click",
            "Force Click and haptic feedback",
            "force-click",
            on(status.as_ref().is_some_and(|s| s.force_click)),
            Kind::Toggle,
            "Click then press firmly for Quick Look, Look up, and variable speed media controls.",
        ),
        row(
            "Point & Click",
            "Look up & data detectors",
            "look-up",
            status
                .as_ref()
                .map(|s| s.look_up.as_str())
                .unwrap_or("force-click-with-one-finger"),
            Kind::Cycle(trackpad::LOOK_UP),
            "",
        ),
        row(
            "Point & Click",
            "Secondary click",
            "secondary-click",
            status
                .as_ref()
                .map(|s| s.secondary_click.as_str())
                .unwrap_or("click-with-two-fingers"),
            Kind::Cycle(trackpad::SECONDARY_CLICK),
            "",
        ),
        row(
            "Point & Click",
            "Tap to click",
            "tap-to-click",
            on(status.as_ref().is_some_and(|s| s.tap_to_click)),
            Kind::Toggle,
            "",
        ),
        row(
            "Scroll & Zoom",
            "Natural scrolling",
            "natural-scrolling",
            on(status.as_ref().is_some_and(|s| s.natural_scrolling)),
            Kind::Toggle,
            "Content tracks finger movement",
        ),
        row(
            "Scroll & Zoom",
            "Zoom in or out",
            "zoom-in-or-out",
            on(status.as_ref().is_some_and(|s| s.zoom_in_or_out)),
            Kind::Toggle,
            "",
        ),
        row(
            "Scroll & Zoom",
            "Smart zoom",
            "smart-zoom",
            on(status.as_ref().is_some_and(|s| s.smart_zoom)),
            Kind::Toggle,
            "",
        ),
        row(
            "Scroll & Zoom",
            "Rotate",
            "rotate",
            on(status.as_ref().is_some_and(|s| s.rotate)),
            Kind::Toggle,
            "",
        ),
        row(
            "More Gestures",
            "Swipe between pages",
            "swipe-between-pages",
            status
                .as_ref()
                .map(|s| s.swipe_between_pages.as_str())
                .unwrap_or("scroll-left-or-right-with-two-fingers"),
            Kind::Cycle(trackpad::SWIPE_PAGES),
            "",
        ),
        row(
            "More Gestures",
            "Swipe between full-screen applications",
            "swipe-between-full-screen-applications",
            status
                .as_ref()
                .map(|s| s.swipe_between_full_screen_applications.as_str())
                .unwrap_or("swipe-left-or-right-with-four-fingers"),
            Kind::Cycle(trackpad::SWIPE_FULL_SCREEN),
            "",
        ),
        row(
            "More Gestures",
            "Notification Center",
            "notification-center",
            on(status.as_ref().is_some_and(|s| s.notification_center)),
            Kind::Toggle,
            "",
        ),
        row(
            "More Gestures",
            "Mission Control",
            "mission-control",
            status
                .as_ref()
                .map(|s| s.mission_control.as_str())
                .unwrap_or("swipe-up-with-four-fingers"),
            Kind::Cycle(trackpad::MISSION_CONTROL),
            "",
        ),
        row(
            "More Gestures",
            "App Exposé",
            "app-expose",
            status
                .as_ref()
                .map(|s| s.app_expose.as_str())
                .unwrap_or("swipe-down-with-four-fingers"),
            Kind::Cycle(trackpad::APP_EXPOSE),
            "",
        ),
        row(
            "More Gestures",
            "Launchpad",
            "launchpad",
            on(status.as_ref().is_some_and(|s| s.launchpad)),
            Kind::Toggle,
            "",
        ),
        row(
            "More Gestures",
            "Show Desktop",
            "show-desktop",
            on(status.as_ref().is_some_and(|s| s.show_desktop)),
            Kind::Toggle,
            "",
        ),
    ]
}

/// Privacy & Security hub rows → nested `privacy-*` subviews (Settings pane order).
const PRIVACY_SUBVIEWS: &[(&str, &str)] = &[
    ("privacy-location", "Location Services"),
    ("privacy-contacts", "Contacts"),
    ("privacy-calendars", "Calendars"),
    ("privacy-reminders", "Reminders"),
    ("privacy-photos", "Photos"),
    ("privacy-bluetooth", "Bluetooth"),
    ("privacy-local-network", "Local Network"),
    ("privacy-microphone", "Microphone"),
    ("privacy-camera", "Camera"),
    ("privacy-motion-fitness", "Motion & Fitness"),
    ("privacy-home", "Home"),
    ("privacy-speech-recognition", "Speech Recognition"),
    ("privacy-media", "Media & Apple Music"),
    ("privacy-files-folders", "Files & Folders"),
    ("privacy-full-disk-access", "Full Disk Access"),
    ("privacy-focus", "Focus"),
    ("privacy-accessibility", "Device Control and Data Access"),
    ("privacy-input-monitoring", "Input Monitoring"),
    ("privacy-remote-desktop", "Remote Desktop"),
    ("privacy-screen-recording", "Screen & System Audio Recording"),
    ("privacy-passkeys", "Passkeys Access for Web Browsers"),
    ("privacy-automation", "Automation"),
    ("privacy-app-management", "App Management"),
    ("privacy-developer-tools", "Developer Tools"),
    ("privacy-pasteboard", "Paste from Other Apps"),
    ("privacy-analytics", "Analytics & Improvements"),
    ("privacy-advertising", "Apple Advertising"),
    ("privacy-apple-intelligence-report", "Apple Intelligence Report"),
    ("privacy-location-access-report", "Location Access Report"),
    ("privacy-security", "Security"),
    ("privacy-advanced", "Advanced"),
    ("privacy-managed", "Managed"),
    ("privacy-accessories", "Accessories"),
    ("privacy-system-software", "System Software"),
    ("privacy-other", "Other"),
];

fn privacy_fields() -> Vec<LiveField> {
    PRIVACY_SUBVIEWS
        .iter()
        .map(|(id, label)| row("", label, *id, "›", Kind::Enter, ""))
        .collect()
}

fn privacy_subpage_fields(page_id: &str) -> Option<Vec<LiveField>> {
  let (_, label) = PRIVACY_SUBVIEWS.iter().find(|(id, _)| *id == page_id)?;
  let mut fields: Vec<LiveField> = privacy_all_fields()
    .into_iter()
    .filter(|field| privacy_field_belongs_to_subpage(page_id, label, field))
    .collect();
  if fields.is_empty() && page_id != "privacy-other" {
    return Some(Vec::new());
  }
  if let Some(first) = fields.first_mut() {
    if first.hint.is_empty() {
      if let Some(group) = privacy::PERMISSION_GROUPS.iter().find(|g| g.title == *label) {
        first.hint = group.summary.to_string();
      }
    }
  }
  for field in &mut fields {
    field.group.clear();
  }
  Some(fields)
}

fn privacy_field_belongs_to_subpage(page_id: &str, label: &str, field: &LiveField) -> bool {
  if page_id == "privacy-other" {
    return privacy_orphan_field(field);
  }
  if field.group == label {
    return true;
  }
  // Apple Advertising row hides on some hosts; group still matches when present.
  page_id == "privacy-advertising" && field.key == "advertising-personalized"
}

fn privacy_orphan_field(field: &LiveField) -> bool {
  if field.group.is_empty() {
    return false;
  }
  if PRIVACY_SUBVIEWS
    .iter()
    .any(|(_, title)| field.group == *title)
  {
    return false;
  }
  if privacy::PERMISSION_GROUPS
    .iter()
    .any(|group| field.group == group.title)
  {
    return false;
  }
  field.key.starts_with("grant:")
}

fn privacy_all_fields() -> Vec<LiveField> {
    let status = privacy::get().ok();
    let mut used = std::collections::HashSet::<String>::new();
    let mut fields = Vec::new();

    for group in privacy::PERMISSION_GROUPS {
        let mut grants = status
            .as_ref()
            .map(|value| {
                value
                    .user_grants
                    .iter()
                    .chain(value.system_grants.iter())
                    .filter(|grant| {
                        group.services.contains(&grant.service.as_str())
                            && privacy::settings_visible_client(&grant.client)
                            && (grant.service != "kTCCServiceAppleEvents"
                                || grant.automation_visible())
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        grants.sort_by(|a, b| {
            privacy::client_display_name(&a.client)
                .to_ascii_lowercase()
                .cmp(&privacy::client_display_name(&b.client).to_ascii_lowercase())
                .then_with(|| a.client.cmp(&b.client))
                .then_with(|| a.indirect_object.cmp(&b.indirect_object))
                .then_with(|| a.service.cmp(&b.service))
        });
        grants.dedup_by(|a, b| {
            a.service == b.service && a.client == b.client && a.indirect_object == b.indirect_object
        });

        let mut first = true;
        if group.title == "Location Services" {
            if let Some(status) = &status {
                fields.push(row(
                    group.title,
                    "Location Services",
                    "location-enabled",
                    if status.location_enabled.unwrap_or(false) {
                        "on"
                    } else {
                        "off"
                    },
                    Kind::Toggle,
                    group.summary,
                ));
                first = false;
                for client in status
                    .location_clients
                    .iter()
                    .filter(|client| !client.system && !client.hidden)
                {
                    fields.push(row(
                        group.title,
                        &client.name,
                        client.public_key(),
                        client.access.token(),
                        Kind::Cycle(&["allow", "ask", "never"]),
                        "",
                    ));
                }
                // System Services is a read-only detail list. The sheet's
                // switch state lives in locationd's gating map, not in
                // clients.plist, and every press raises the administrator
                // password sheet, so report the rows as Settings-only.
                for service in location::system_service_rows() {
                    fields.push(row(
                        group.title,
                        &format!("System Services · {}", service.title),
                        format!("location-system-service:{}", service.slug),
                        "settings-only",
                        Kind::Fixed,
                        "",
                    ));
                }
            }
        }
        for grant in grants {
            if group.title == "Location Services" {
                // `locationd` is authoritative; any leftover TCC row is stale.
                continue;
            }
            used.insert(grant.key());
            let mut name = privacy::client_display_name(&grant.client);
            if let Some(target) = &grant.indirect_object {
                name = format!("{} → {}", name, privacy::client_display_name(target));
            }
            if let Some(scope) = privacy::service_scope_label(&grant.service) {
                if group.services.len() > 1 {
                    name = format!("{name}  ·  {scope}");
                }
            }
            fields.push(row(
                group.title,
                &name,
                grant.key(),
                if grant.allowed() { "on" } else { "off" },
                Kind::Cycle(&["on", "off", "ask", "remove"]),
                if first { group.summary } else { "" },
            ));
            first = false;
        }
        if let Some(alias) = group.add_alias {
            fields.push(row(
                group.title,
                "Add",
                format!("add:{alias}"),
                "",
                Kind::File(FileFilter::App),
                if first { group.summary } else { "" },
            ));
        }
    }

    if let Some(status) = &status {
        let mut leftovers = status
            .user_grants
            .iter()
            .chain(status.system_grants.iter())
            .filter(|grant| {
                privacy::settings_visible_client(&grant.client)
                    && !used.contains(&grant.key())
                    && privacy::group_for_service(&grant.service).is_none()
            })
            .cloned()
            .collect::<Vec<_>>();
        leftovers.sort_by(|a, b| {
            privacy::service_title(&a.service)
                .cmp(privacy::service_title(&b.service))
                .then_with(|| {
                    privacy::client_display_name(&a.client)
                        .to_ascii_lowercase()
                        .cmp(&privacy::client_display_name(&b.client).to_ascii_lowercase())
                })
        });
        let mut last_title = String::new();
        for grant in leftovers {
            let title = privacy::service_title(&grant.service);
            let hint = if title != last_title {
                privacy::service_summary(&grant.service)
            } else {
                ""
            };
            last_title = title.to_string();
            fields.push(row(
                title,
                &privacy::client_display_name(&grant.client),
                grant.key(),
                if grant.allowed() { "on" } else { "off" },
                Kind::Cycle(&["on", "off", "ask", "remove"]),
                hint,
            ));
        }
    }

    let analytics_managed = status
        .as_ref()
        .and_then(|value| value.diagnostics.as_ref())
        .and_then(|value| value.locked)
        .unwrap_or(false);
    fields.push(row(
        "Analytics & Improvements",
        "Share Mac Analytics",
        "analytics-share-mac",
        on_off(status.as_ref().and_then(|value| value.share_mac_analytics)),
        Kind::Toggle,
        if analytics_managed {
            "Managed by a profile; the switch is locked."
        } else {
            "Help Apple improve its products and services."
        },
    ));
    fields.push(row(
        "Analytics & Improvements",
        "Improve Siri & Dictation",
        "analytics-share-siri",
        on_off(status.as_ref().and_then(|value| value.share_siri_analytics)),
        Kind::Toggle,
        "Help Apple improve Siri and Dictation.",
    ));
    fields.push(row(
        "Analytics & Improvements",
        "Improve Assistive Voice Features",
        "analytics-assistive-voice",
        on_off(status.as_ref().and_then(|value| value.improve_assistive_voice)),
        Kind::Toggle,
        "Help Apple improve assistive voice features.",
    ));
    fields.push(row(
        "Analytics & Improvements",
        "Share with App Developers",
        "analytics-share-developers",
        on_off(
            status
                .as_ref()
                .and_then(|value| value.share_with_app_developers),
        ),
        Kind::Toggle,
        "",
    ));
    fields.push(row(
        "Analytics & Improvements",
        "Share iCloud Analytics",
        "analytics-share-icloud",
        on_off(
            status
                .as_ref()
                .and_then(|value| value.share_icloud_analytics),
        ),
        Kind::Toggle,
        "AuthKit IDMS via ss2-aamgmt (AMFI may refuse ad-hoc on 27.2).",
    ));
    // Settings renders this switch only when ADTrackingTransparency says so;
    // on hosts where the consent model hides it, the footer is the whole row.
    let advertising_visible = status
        .as_ref()
        .and_then(|value| value.advertising.as_ref())
        .map(|ads| ads.visible)
        .unwrap_or(true);
    if advertising_visible {
        fields.push(row(
            "Apple Advertising",
            "Personalized Ads",
            "advertising-personalized",
            on_off(status.as_ref().and_then(|value| value.personalized_ads)),
            Kind::Toggle,
            "Apple Delivered Advertising",
        ));
    }
    fields.push(row(
        "Apple Intelligence Report",
        "Report Duration",
        "apple-intelligence-report",
        status
            .as_ref()
            .and_then(|value| value.apple_intelligence_report)
            .map(|duration| duration.token())
            .unwrap_or("unknown"),
        Kind::Cycle(&["off", "15-minutes", "7-days"]),
        "Apple Intelligence activity is stored on this Mac for the selected window.",
    ));
    let location_report = match status.as_ref().and_then(|value| value.location_access_days) {
        Some(0) | None => "off",
        Some(7) => "7-days",
        Some(_) => "on",
    };
    fields.push(row(
        "Location Access Report",
        "Location Access Report",
        "location-access-report",
        location_report,
        Kind::Cycle(&["off", "7-days"]),
        "Location access activity is recorded by the system location daemon.",
    ));
    fields.push(row(
        "Security",
        "Allow applications from",
        "gatekeeper-source",
        status
            .as_ref()
            .map(|value| value.gatekeeper_source.as_str())
            .unwrap_or("unavailable"),
        Kind::Cycle(&[
            "app-store",
            "app-store-and-known-developers",
            "anywhere",
        ]),
        "",
    ));
    fields.push(row(
        "Security",
        "Firewall",
        "firewall",
        on_off(status.as_ref().map(|value| value.firewall)),
        Kind::Toggle,
        "",
    ));
    let filevault_hint = status
        .as_ref()
        .and_then(|value| value.filevault_detail.as_ref())
        .map(|filevault| {
            let mut parts = vec![match filevault.state.as_str() {
                "on" => "On".to_string(),
                "off" => "Off".to_string(),
                "off-pending-enable" => "Off — turns on after restart".to_string(),
                "on-pending-restart" => "On — restart to finish".to_string(),
                "off-pending-revert" => "Off — restart to finish".to_string(),
                other => other.to_string(),
            }];
            if filevault.authenticated_restart {
                parts.push("authenticated restart supported".into());
            }
            match filevault.deferred_user.as_deref() {
                Some("") => parts.push("deferred enablement active".into()),
                Some(user) => parts.push(format!("deferred for {user}")),
                None => {}
            }
            if let Some(progress) = &filevault.progress {
                parts.push(progress.clone());
            }
            parts.join(" · ")
        })
        .unwrap_or_default();
    // Settings renders the Sensitive Content Warning row only when the private
    // CommunicationSafetySettingsUI model enables it; unknown keeps it visible.
    let sensitive_content_visible = status
        .as_ref()
        .and_then(|value| value.sensitive_content.as_ref())
        .map(|value| value.visible())
        .unwrap_or(true);
    if sensitive_content_visible {
        fields.push(row(
            "Security",
            "Sensitive Content Warning",
            "sensitive-content",
            on_off(
                status
                    .as_ref()
                    .and_then(|value| value.sensitive_content.as_ref())
                    .and_then(|value| value.state),
            ),
            Kind::Fixed,
            "Detects sensitive photos and videos before they are sent or viewed.",
        ));
    }
    fields.push(row(
        "Security",
        "FileVault",
        "filevault",
        on_off(status.as_ref().map(|value| value.filevault)),
        Kind::Fixed,
        &filevault_hint,
    ));
    let filevault_users_hint = match status
        .as_ref()
        .and_then(|value| value.filevault_users.as_ref())
    {
        Some(users) if users.is_empty() => "No FileVault-enabled users reported".to_string(),
        Some(users) => users
            .iter()
            .map(|user| format!("{} ({})", user.name, user.uuid))
            .collect::<Vec<_>>()
            .join(" · "),
        None => "User list requires passwordless administrator access".to_string(),
    };
    let filevault_users_value = match status
        .as_ref()
        .and_then(|value| value.filevault_users.as_ref())
    {
        Some(users) => users.len().to_string(),
        None => "—".to_string(),
    };
    fields.push(row(
        "Security",
        "FileVault users",
        "filevault-users",
        &filevault_users_value,
        Kind::Fixed,
        &filevault_users_hint,
    ));
    let lockdown_hint = status
        .as_ref()
        .and_then(|value| value.lockdown_detail.as_ref())
        .map(|lockdown| {
            let mut parts = Vec::new();
            if lockdown.enabled_in_account {
                parts.push("enabled in account".to_string());
            }
            if let Some(date) = lockdown.threat_notification_date {
                parts.push(format!("threat notification at {date}"));
            }
            if let Some(count) = lockdown.exemptions {
                parts.push(format!("{count} exempt contacts"));
            }
            parts.join(" · ")
        })
        .unwrap_or_default();
    fields.push(row(
        "Security",
        "Lockdown Mode",
        "lockdown-mode",
        on_off(status.as_ref().map(|value| value.lockdown_mode)),
        Kind::Toggle,
        &lockdown_hint,
    ));
    fields.push(row(
        "Security",
        "Background Security Improvements",
        "security-improvements",
        on_off(Some(
            status
                .as_ref()
                .map(|value| value.security_improvements)
                .unwrap_or(true),
        )),
        Kind::Toggle,
        "Install security improvements without waiting for a full macOS update.",
    ));
    fields.push(row(
        "Security",
        "Privacy Indicators",
        "privacy-indicators",
        on_off(status.as_ref().and_then(|value| value.privacy_indicators)),
        Kind::Toggle,
        "Show camera and microphone indicators on external displays that are in full screen.",
    ));
    fields.push(row(
        "Security",
        "Open Anyway",
        "unblock",
        "",
        Kind::File(FileFilter::Any),
        "",
    ));
    fields.push(row(
        "Advanced",
        "Require an administrator password to access system-wide settings",
        "preferences-lock",
        on_off(
            status
                .as_ref()
                .and_then(|value| value.preferences_lock.as_ref())
                .map(|lock| lock.requires_password()),
        ),
        Kind::Fixed,
        "Privacy & Security > Advanced. Reads the eight system.preferences authorizationdb rights.",
    ));
    fields.push(row(
        "Advanced",
        "Log out automatically after inactivity",
        "auto-logout",
        on_off(status.as_ref().map(|value| value.auto_logout)),
        Kind::Fixed,
        "Privacy & Security > Advanced. loginwindow reads AutoLogOutDelay in seconds; 0 is never.",
    ));
    fields.push(row(
        "Advanced",
        "Secure Token",
        "secure-token",
        on_off(status.as_ref().and_then(|value| value.secure_token)),
        Kind::Fixed,
        "Privacy & Security > Advanced. sysadminctl -secureTokenStatus; FileVault and privileged user changes require it.",
    ));
    if let Some(status) = &status {
        let managed = &status.managed;
        fields.push(row(
            "Managed",
            "System Integrity Protection",
            "managed-sip",
            if managed.sip_enabled { "on" } else { "off" },
            Kind::Fixed,
            "csr_get_active_config. Disabling SIP relaxes the mask; some TCC writes need it off.",
        ));
        fields.push(row(
            "Managed",
            "MDM enrollment",
            "mdm-enrolled",
            if managed.mdm_enrolled { "on" } else { "off" },
            Kind::Fixed,
            "profiles status -type enrollment. A profile can lock a Privacy control.",
        ));
        fields.push(row(
            "Managed",
            "Device Enrollment (DEP)",
            "dep-enrolled",
            if managed.dep_enrolled { "on" } else { "off" },
            Kind::Fixed,
            "Enrolled via DEP in profiles status.",
        ));
        fields.push(row(
            "Managed",
            "Current user is an administrator",
            "user-admin",
            if managed.user_admin { "on" } else { "off" },
            Kind::Fixed,
            &format!(
                "{} via dseditgroup; an administrator is required for password-gated writes.",
                if managed.user.is_empty() {
                    "unknown user"
                } else {
                    managed.user.as_str()
                }
            ),
        ));
        for bundle in &managed.managed_accessibility {
            fields.push(row(
                "Managed",
                &privacy::client_display_name(bundle),
                &format!("managed-accessibility:{bundle}"),
                "on",
                Kind::Fixed,
                "Accessibility access is granted and locked by a profile.",
            ));
        }
        for &(token, _) in privacy::MANAGED_RESTRICTIONS {
            if let Some(value) = privacy::managed_restriction(token) {
                fields.push(row(
                    "Managed",
                    token,
                    token,
                    if value { "on" } else { "off" },
                    Kind::Fixed,
                    "A profile configures this setting; the switch is unavailable.",
                ));
            }
        }
        for accessory in &status.accessories {
            fields.push(row(
                "Accessories",
                &accessory.product,
                accessory.key(),
                if accessory.approved { "on" } else { "off" },
                Kind::Fixed,
                &format!(
                    "{} · {} · {} — HIDRMDeviceState from the IORegistry; writes go through accessoryaccessd",
                    accessory.transport,
                    accessory.state,
                    if accessory.built_in { "built-in" } else { "external" }
                ),
            ));
        }
        let extensions = &status.system_extensions;
        for extension in &extensions.extensions {
            fields.push(row(
                "System Software",
                &extension.name,
                &format!("system-extension:{}", extension.identifier),
                if extension.enabled { "on" } else { "off" },
                Kind::Fixed,
                &format!(
                    "{} · {}{}{} — approved in Login Items & Extensions",
                    extension.identifier,
                    extension.state,
                    if extension.pending_approval() {
                        " · waiting for approval"
                    } else {
                        ""
                    },
                    if extension.restart_required() {
                        " · restart required"
                    } else {
                        ""
                    }
                ),
            ));
        }
        fields.push(row(
            "System Software",
            "Pending extension approvals",
            "system-extensions-pending",
            &extensions.pending().to_string(),
            Kind::Fixed,
            "Extensions in activated_waiting_for_user; approve them in Login Items & Extensions.",
        ));
        if extensions.restart_required() {
            fields.push(row(
                "System Software",
                "Restart required",
                "system-extensions-reboot-required",
                "on",
                Kind::Fixed,
                "A system extension change completes after the next restart.",
            ));
        }
        if extensions.developer_mode {
            fields.push(row(
                "System Software",
                "Developer Mode",
                "system-extensions-developer-mode",
                "on",
                Kind::Fixed,
                "The system extensions database records developerMode.",
            ));
        }
    }
    fields
}

fn accessibility_fields() -> Vec<LiveField> {
    let status = accessibility::get().ok();
    vec![
        row(
            "VoiceOver",
            "VoiceOver",
            "voiceover",
            on_off(status.as_ref().map(|s| s.voiceover)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Invert colors",
            "invert-colors",
            on_off(status.as_ref().map(|s| s.invert_colors)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Grayscale",
            "grayscale",
            on_off(status.as_ref().map(|s| s.grayscale)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Differentiate without color",
            "differentiate-without-color",
            on_off(status.as_ref().map(|s| s.differentiate_without_color)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Reduce transparency",
            "reduce-transparency",
            on_off(status.as_ref().map(|s| s.reduce_transparency)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Reduce motion",
            "reduce-motion",
            on_off(status.as_ref().map(|s| s.reduce_motion)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Increase contrast",
            "increase-contrast",
            on_off(status.as_ref().map(|s| s.increase_contrast)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Button shapes",
            "button-shapes",
            on_off(status.as_ref().map(|s| s.button_shapes)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Darken colors",
            "darken-colors",
            on_off(status.as_ref().map(|s| s.darken_colors)),
            Kind::Toggle,
            "",
        ),
        row(
            "Zoom",
            "Zoom",
            "zoom",
            status
                .as_ref()
                .map(|s| s.zoom.as_str())
                .unwrap_or("off"),
            Kind::Cycle(&["off", "small", "medium", "large"]),
            "",
        ),
        row(
            "Zoom",
            "Use keyboard shortcuts to zoom",
            "zoom-hotkeys",
            on_off(status.as_ref().map(|s| s.zoom_hotkeys)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Hover Text",
            "hover-text",
            on_off(status.as_ref().map(|s| s.hover_text)),
            Kind::Toggle,
            "",
        ),
        row(
            "Display",
            "Pointer size",
            "cursor-size",
            status
                .as_ref()
                .map(|s| s.cursor_size.as_str())
                .unwrap_or("normal"),
            Kind::Cycle(&["normal", "medium", "large"]),
            "",
        ),
        row(
            "Display",
            "Flash the screen when an alert sound occurs",
            "flash-screen",
            on_off(status.as_ref().map(|s| s.flash_screen)),
            Kind::Toggle,
            "",
        ),
    ]
}

fn menu_bar_fields() -> Vec<LiveField> {
    let status = menu_bar::get().ok();
    vec![
        row(
            "Menu Bar",
            "Automatically hide and show the menu bar",
            "hide-menu-bar",
            status
                .as_ref()
                .map(|s| s.hide_menu_bar.as_str())
                .unwrap_or("never"),
            Kind::Cycle(&["never", "desktop-only", "fullscreen-only", "always"]),
            "",
        ),
        row(
            "Clock",
            "Show AM/PM",
            "clock-show-am-pm",
            on_off(status.as_ref().map(|s| s.clock_show_am_pm)),
            Kind::Toggle,
            "",
        ),
        row(
            "Clock",
            "Show date",
            "clock-show-date",
            on_off(status.as_ref().map(|s| s.clock_show_date)),
            Kind::Toggle,
            "",
        ),
        row(
            "Clock",
            "Show day of week",
            "clock-show-day",
            on_off(status.as_ref().map(|s| s.clock_show_day)),
            Kind::Toggle,
            "",
        ),
        row(
            "Control Center",
            "Wi-Fi",
            "wifi-visible",
            status.as_ref().map(|s| s.wifi_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Bluetooth",
            "bluetooth-visible",
            status.as_ref().map(|s| s.bluetooth_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "AirDrop",
            "airdrop-visible",
            status.as_ref().map(|s| s.airdrop_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Focus",
            "focus-visible",
            status.as_ref().map(|s| s.focus_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Stage Manager",
            "stage-manager-visible",
            status.as_ref().map(|s| s.stage_manager_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Screen Mirroring",
            "screen-mirroring-visible",
            status.as_ref().map(|s| s.screen_mirroring_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Display",
            "display-visible",
            status.as_ref().map(|s| s.display_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Sound",
            "sound-visible",
            status.as_ref().map(|s| s.sound_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Now Playing",
            "now-playing-visible",
            status.as_ref().map(|s| s.now_playing_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Battery",
            "battery-visible",
            status.as_ref().map(|s| s.battery_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
        row(
            "Control Center",
            "Clock",
            "clock-visible",
            status.as_ref().map(|s| s.clock_visible.as_str()).unwrap_or("never"),
            Kind::Cycle(&["always", "when-active", "never"]),
            "",
        ),
    ]
}

fn spotlight_fields() -> Vec<LiveField> {
    let status = spotlight::get().ok();
    let mut fields = vec![row(
        "Search",
        "Spotlight index",
        "boot-volume-indexing",
        on_off(status.as_ref().map(|s| s.boot_volume_indexing)),
        Kind::Toggle,
        "",
    )];
    if let Some(status) = status.as_ref() {
        for (token, enabled) in &status.categories {
            fields.push(row(
                "Search results",
                token,
                format!("category:{token}"),
                if *enabled { "on" } else { "off" },
                Kind::Toggle,
                "",
            ));
        }
        for path in &status.exclusions {
            fields.push(row(
                "Privacy",
                path,
                "include",
                path,
                Kind::Action,
                "",
            ));
        }
        fields.push(row(
            "Privacy",
            "Add a folder or disk to exclude",
            "exclude",
            "",
            Kind::Text,
            "",
        ));
    }
    fields
}

fn lock_screen_fields() -> Vec<LiveField> {
    let status = lock_screen::get().ok();
    let clock = wallpaper::clock_appearance();
    vec![
        live(
            "start-screen-saver",
            status
                .as_ref()
                .map(|s| s.start_screen_saver.as_str())
                .unwrap_or("never"),
            Kind::Cycle(lock_screen::INACTIVITY_DELAYS),
        ),
        live(
            "display-off-on-battery",
            status
                .as_ref()
                .map(|s| s.display_off_on_battery.as_str())
                .unwrap_or("never"),
            Kind::Cycle(lock_screen::INACTIVITY_DELAYS),
        ),
        live(
            "display-off-on-power-adapter",
            status
                .as_ref()
                .map(|s| s.display_off_on_power_adapter.as_str())
                .unwrap_or("never"),
            Kind::Cycle(lock_screen::INACTIVITY_DELAYS),
        ),
        live(
            "require-password",
            status
                .as_ref()
                .map(|s| s.require_password.as_str())
                .unwrap_or("immediate"),
            Kind::Fixed,
        ),
        live(
            "guest-enabled",
            on_off(status.as_ref().map(|s| s.guest_enabled)),
            Kind::Fixed,
        ),
        live(
            "password-hint",
            status
                .as_ref()
                .map(|s| s.password_hint.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "lock-message",
            status
                .as_ref()
                .map(|s| s.lock_message.as_str())
                .unwrap_or("—"),
            Kind::Text,
        ),
        live(
            "login-window",
            status
                .as_ref()
                .map(|s| s.login_window.as_str())
                .unwrap_or("list-of-users"),
            Kind::Cycle(&["list-of-users", "name-and-password"]),
        ),
        live(
            "show-sleep",
            on_off(status.as_ref().map(|s| s.show_sleep)),
            Kind::Toggle,
        ),
        live(
            "show-restart",
            on_off(status.as_ref().map(|s| s.show_restart)),
            Kind::Toggle,
        ),
        live(
            "show-shut-down",
            on_off(status.as_ref().map(|s| s.show_shut_down)),
            Kind::Toggle,
        ),
        live(
            "clock-font",
            &clock.font,
            Kind::Cycle(wallpaper::CLOCK_FONTS),
        ),
        live(
            "clock-weight",
            &clock.weight.to_string(),
            Kind::Cycle(wallpaper::CLOCK_WEIGHTS),
        ),
        live(
            "clock-large",
            clock.large.as_str(),
            Kind::Cycle(&["on-saver-and-lock", "on-lock-screen", "never"]),
        ),
    ]
}

fn touch_id_fields() -> Vec<LiveField> {
    let status = touch_id::get().ok();
    let password_set = status.as_ref().is_some_and(|value| value.password_set);
    let mut fields = vec![row(
        "Password",
        touch_id::password_status_label(password_set),
        "touch-id-password",
        if password_set { "Change…" } else { "Set…" },
        Kind::Enter,
        "",
    )];
    let mut first_touch = true;
    if let Some(status) = status.as_ref() {
        for print in &status.fingerprints {
            let ident = if print.uuid.is_empty() {
                print.name.clone()
            } else {
                print.uuid.clone()
            };
            fields.push(row(
                "Touch ID",
                &print.name,
                format!("rename-fingerprint:{ident}"),
                &print.name,
                Kind::Text,
                if first_touch {
                    "Touch ID lets you use your fingerprint to unlock your Mac and make purchases with Apple Pay, iTunes Store, App Store, and Apple Books."
                } else {
                    ""
                },
            ));
            first_touch = false;
            fields.push(row(
                "Touch ID",
                "Remove Fingerprint",
                format!("delete-fingerprint:{ident}"),
                "remove",
                Kind::Action,
                "",
            ));
        }
    }
    if status.as_ref().is_some_and(|value| value.remaining > 0) {
        fields.push(row(
            "Touch ID",
            "Add Fingerprint",
            "enroll",
            "add",
            Kind::Action,
            if first_touch {
                "Touch ID lets you use your fingerprint to unlock your Mac and make purchases with Apple Pay, iTunes Store, App Store, and Apple Books."
            } else {
                ""
            },
        ));
        first_touch = false;
    }
    fields.extend([
        row(
            "Touch ID",
            "Use Touch ID to unlock your Mac",
            "unlock",
            on_off(status.as_ref().map(|value| value.unlock)),
            Kind::Toggle,
            if first_touch {
                "Touch ID lets you use your fingerprint to unlock your Mac and make purchases with Apple Pay, iTunes Store, App Store, and Apple Books."
            } else {
                ""
            },
        ),
        row(
            "Touch ID",
            "Use Touch ID for Apple Pay",
            "applepay",
            on_off(status.as_ref().map(|value| value.apple_pay)),
            Kind::Toggle,
            "",
        ),
        row(
            "Touch ID",
            "Use Touch ID for purchases in iTunes Store, App Store, and Apple Books",
            "stores",
            on_off(status.as_ref().map(|value| value.stores)),
            Kind::Toggle,
            "",
        ),
        row(
            "Touch ID",
            "Use Touch ID for autofilling passwords",
            "autofill",
            on_off(status.as_ref().map(|value| value.autofill)),
            Kind::Toggle,
            "",
        ),
        row(
            "Touch ID",
            "Use Touch ID for fast user switching",
            "fast-user-switching",
            on_off(status.as_ref().map(|value| value.fast_user_switching)),
            Kind::Toggle,
            "",
        ),
    ]);
    if let Some(status) = status.as_ref() {
        for (index, watch) in status.watches.iter().enumerate() {
            let ident = if watch.id.is_empty() {
                watch.name.clone()
            } else {
                watch.id.clone()
            };
            fields.push(row(
                "Apple Watch",
                &watch.name,
                format!("apple-watch:{ident}"),
                on_off(Some(watch.enabled)),
                Kind::Toggle,
                if index == 0 {
                    "Use Apple Watch to unlock your applications and your Mac."
                } else {
                    ""
                },
            ));
        }
    }
    fields
}

fn touch_id_password_fields() -> Vec<LiveField> {
    vec![
        row("Password", "Old password", "auth", "", Kind::Text, ""),
        row(
            "Password",
            "New password",
            "new-password",
            "",
            Kind::Text,
            "",
        ),
        row("Password", "Verify", "verify", "", Kind::Text, ""),
        row("Password", "Change", "password", "run", Kind::Action, ""),
    ]
}

fn touch_id_print_fields(name: &str) -> Vec<LiveField> {
    let status = touch_id::get().ok();
    let print = status.as_ref().and_then(|value| {
        value
            .fingerprints
            .iter()
            .find(|item| name.is_empty() || item.name == name || item.uuid == name)
    });
    let Some(print) = print else {
        return vec![row(
            "Fingerprint",
            if name.is_empty() { "—" } else { name },
            "enrolled",
            "—",
            Kind::Fixed,
            "",
        )];
    };
    let ident = if print.uuid.is_empty() {
        print.name.clone()
    } else {
        print.uuid.clone()
    };
    vec![
        row(
            "Fingerprint",
            "Name",
            format!("rename-fingerprint:{ident}"),
            &print.name,
            Kind::Text,
            "",
        ),
        row(
            "Fingerprint",
            "Remove Fingerprint",
            format!("delete-fingerprint:{ident}"),
            "remove",
            Kind::Action,
            "",
        ),
    ]
}

fn touch_id_enroll_fields() -> Vec<LiveField> {
    let progress = touch_id::enroll_progress();
    let phase = if progress.phase.is_empty() {
        "auth".to_string()
    } else {
        progress.phase.clone()
    };
    let prompt = if progress.prompt.is_empty() {
        "Enter the password for this user to add a fingerprint."
    } else {
        progress.prompt.as_str()
    };
    let mut fields = vec![row(
        "Add Fingerprint",
        prompt,
        "enroll-phase",
        &phase,
        Kind::Fixed,
        &progress.detail,
    )];
    if phase == "place" || phase == "edges" {
        fields.push(row(
            "Add Fingerprint",
            "Cancel",
            "enroll",
            "cancel",
            Kind::Action,
            "",
        ));
    } else if phase == "name" {
        let name = if progress.name.is_empty() {
            touch_id::next_fingerprint_name(
                &touch_id::get().map(|s| s.fingerprints).unwrap_or_default(),
            )
        } else {
            progress.name.clone()
        };
        fields.push(row(
            "Add Fingerprint",
            "Name your fingerprint",
            "enroll-name",
            &name,
            Kind::Text,
            "",
        ));
        fields.push(row(
            "Add Fingerprint",
            "Done",
            "enroll",
            "done",
            Kind::Action,
            "",
        ));
    }
    fields
}

fn users_fields() -> Vec<LiveField> {
    let status = users_groups::get().ok();
    let auto_opts = status
        .as_ref()
        .map(users_groups::automatic_login_options)
        .unwrap_or(&["off"]);
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        for user in &status.users {
            fields.push(row(
                "Users",
                &user.full_name,
                format!("user:{}", user.name),
                user.kind.as_str(),
                Kind::Enter,
                "",
            ));
        }
    }
    fields.extend([
        row(
            "Users",
            "Add User…",
            "users-groups-add",
            "add",
            Kind::Enter,
            "",
        ),
        row(
            "Users",
            "Allow guests to log in to this computer",
            "guest",
            on_off(status.as_ref().map(|s| s.guest)),
            Kind::Toggle,
            "",
        ),
        row(
            "Users",
            "Allow guest users to connect to shared folders",
            "guest-shared-folders",
            on_off(status.as_ref().map(|s| s.guest_shared_folders)),
            Kind::Toggle,
            "",
        ),
        row(
            "Login Options",
            "Automatically log in as",
            "automatic-login",
            status
                .as_ref()
                .map(|s| s.automatic_login.as_str())
                .unwrap_or("off"),
            Kind::Cycle(auto_opts),
            if status.as_ref().is_some_and(|s| s.filevault) {
                "Automatic login can’t be turned on because FileVault is enabled."
            } else {
                ""
            },
        ),
    ]);
    fields
}

fn users_user_fields(name: &str) -> Vec<LiveField> {
    let status = users_groups::get().ok();
    let user = status
        .as_ref()
        .and_then(|s| s.users.iter().find(|user| user.name == name).cloned());
    let name = if name.is_empty() {
        user.as_ref().map(|u| u.name.clone()).unwrap_or_default()
    } else {
        name.to_string()
    };
    let admin = user.as_ref().is_some_and(|u| u.admin);
    let current = user.as_ref().is_some_and(|u| u.current);
    let full = user
        .as_ref()
        .map(|u| u.full_name.clone())
        .unwrap_or_else(|| name.clone());
    vec![
        row(
            "",
            "Picture",
            "users-groups-picture",
            user.as_ref()
                .map(|u| users_groups::picture_source(&u.picture))
                .unwrap_or("—"),
            Kind::Enter,
            "",
        ),
        row(
            "",
            "Full name",
            format!("full-name:{name}"),
            &full,
            Kind::Text,
            "",
        ),
        row(
            "",
            "Allow this user to administer this computer",
            format!("allow-admin:{name}"),
            on_off(Some(admin)),
            Kind::Toggle,
            "",
        ),
        row(
            "",
            "Delete User…",
            format!("remove:{name}"),
            "run",
            if current { Kind::Fixed } else { Kind::Action },
            if current {
                "You cannot delete the logged-in user."
            } else {
                ""
            },
        ),
    ]
}

fn users_picture_fields(name: &str) -> Vec<LiveField> {
    let status = users_groups::get().ok();
    let user = status.as_ref().and_then(|s| {
        s.users.iter().find(|user| {
            if name.is_empty() {
                user.current
            } else {
                user.name == name
            }
        })
    });
    let user_name = user
        .map(|u| u.name.clone())
        .unwrap_or_else(|| name.to_string());
    let picture = user.map(|u| u.picture.as_str()).unwrap_or("");
    let source = users_groups::picture_source(picture);
    let suggestion = users_groups::picture_gallery()
        .into_iter()
        .find(|tile| tile.path == picture)
        .map(|tile| tile.id)
        .unwrap_or_else(|| "animals-owl".into());
    vec![
        row(
            "",
            "Picture",
            format!("picture:{user_name}"),
            if picture.is_empty() { "—" } else { picture },
            Kind::Fixed,
            "",
        ),
        row(
            "",
            "Source",
            "picture-source",
            source,
            Kind::Cycle(users_groups::PICTURE_SOURCES),
            "",
        ),
        row(
            "Memoji",
            "Memoji",
            format!("picture-memoji:{user_name}"),
            users_groups::MEMOJI_CHARACTERS[0],
            Kind::Cycle(users_groups::MEMOJI_CHARACTERS),
            "Pose and Style rasterize on Save via AvatarKit.",
        ),
        row(
            "Emoji",
            "Emoji",
            format!("picture-emoji:{user_name}"),
            "😀,blue",
            Kind::Text,
            "",
        ),
        row(
            "Monogram",
            "Monogram",
            format!("picture-monogram:{user_name}"),
            "8A,blue",
            Kind::Text,
            "",
        ),
        row(
            "Camera",
            "Camera",
            format!("picture-camera:{user_name}"),
            "choose…",
            Kind::File(FileFilter::Image),
            "",
        ),
        row(
            "Photos",
            "Photos",
            format!("picture-photos:{user_name}"),
            "choose…",
            Kind::File(FileFilter::Image),
            "",
        ),
        row(
            "Suggestions",
            "Suggestions",
            format!("picture-suggestion:{user_name}"),
            &suggestion,
            Kind::Cycle(users_groups::picture_suggestion_options()),
            "Classic",
        ),
    ]
}

fn users_add_fields() -> Vec<LiveField> {
    vec![
        row("", "User name", "add-name", "", Kind::Text, ""),
        row("", "Full name", "add-full-name", "", Kind::Text, ""),
        row("", "Password", "add-password", "", Kind::Text, ""),
        row(
            "",
            "Allow this user to administer this computer",
            "add-admin",
            "off",
            Kind::Toggle,
            "",
        ),
        row("", "Add", "add", "run", Kind::Action, ""),
    ]
}

fn keyboard_fields() -> Vec<LiveField> {
    let status = keyboard::get().ok();
    let on = |flag: bool| if flag { "on" } else { "off" };
    vec![
        row(
            "",
            "Key repeat rate",
            "key-repeat-rate",
            status
                .as_ref()
                .map(|s| s.key_repeat_rate.as_str())
                .unwrap_or("faster"),
            Kind::Cycle(keyboard::KEY_REPEAT_RATES),
            "",
        ),
        row(
            "",
            "Delay until repeat",
            "delay-until-repeat",
            status
                .as_ref()
                .map(|s| s.delay_until_repeat.as_str())
                .unwrap_or("short"),
            Kind::Cycle(keyboard::DELAY_UNTIL_REPEAT),
            "",
        ),
        row(
            "",
            "Adjust keyboard brightness in low light",
            "adjust-keyboard-brightness-in-low-light",
            on(status
                .as_ref()
                .is_some_and(|s| s.adjust_keyboard_brightness_in_low_light)),
            Kind::Toggle,
            "",
        ),
        row(
            "",
            "Keyboard brightness",
            "keyboard-brightness",
            status
                .as_ref()
                .map(|s| s.keyboard_brightness.as_str())
                .unwrap_or("low"),
            Kind::Cycle(keyboard::KEYBOARD_BRIGHTNESS_TOKENS),
            "",
        ),
        row(
            "",
            "Turn keyboard backlight off after inactivity",
            "backlight-off-after-inactivity",
            status
                .as_ref()
                .map(|s| s.backlight_off_after_inactivity.as_str())
                .unwrap_or("never"),
            Kind::Cycle(keyboard::BACKLIGHT_IDLE),
            "",
        ),
        row(
            "",
            "Press 🌐︎ key to",
            "press-globe-key-to",
            status
                .as_ref()
                .map(|s| s.press_globe_key_to.as_str())
                .unwrap_or("show-emoji-and-symbols"),
            Kind::Cycle(keyboard::GLOBE_ACTIONS),
            "",
        ),
        row(
            "",
            "Keyboard navigation",
            "keyboard-navigation",
            on(status.as_ref().is_some_and(|s| s.keyboard_navigation)),
            Kind::Toggle,
            "Use keyboard navigation to move focus between controls. Press the Tab key to move focus forward and Shift Tab to move focus backward.",
        ),
        row(
            "",
            "Use F1, F2, etc. keys as standard function keys",
            "fn-state",
            on(status.as_ref().is_some_and(|s| s.fn_state)),
            Kind::Toggle,
            "When this option is selected, press the fn key to use the special features printed on each key.",
        ),
        row("Text Input", "Edit…", "keyboard-text-input", "›", Kind::Enter, ""),
        row(
            "Input Sources",
            "Input Sources",
            "keyboard-input-sources",
            status
                .as_ref()
                .and_then(|s| s.input_sources.first().map(|i| i.label.as_str()))
                .unwrap_or("—"),
            Kind::Enter,
            "",
        ),
        row(
            "Dictation",
            "Dictation",
            "dictation",
            on(status.as_ref().is_some_and(|s| s.dictation)),
            Kind::Toggle,
            "Use Dictation wherever you can type text. To start dictating, use the shortcut or select Start Dictation from the Edit menu.",
        ),
        row(
            "Dictation",
            "Languages",
            "dictation-languages",
            status
                .as_ref()
                .map(|s| s.dictation_languages.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "Dictation",
            "Microphone source",
            "microphone-source",
            status
                .as_ref()
                .map(|s| s.microphone_source.as_str())
                .unwrap_or("automatic"),
            Kind::Fixed,
            "",
        ),
        row(
            "Dictation",
            "Shortcut",
            "dictation-shortcut",
            status
                .as_ref()
                .map(|s| s.dictation_shortcut.as_str())
                .unwrap_or("press-microphone"),
            Kind::Cycle(keyboard::DICTATION_SHORTCUTS),
            "",
        ),
        row(
            "",
            "Keyboard Shortcuts…",
            "keyboard-shortcuts",
            "›",
            Kind::Enter,
            "",
        ),
    ]
}

fn keyboard_text_input_fields() -> Vec<LiveField> {
    let status = keyboard::get().ok();
    let on = |flag: bool| if flag { "on" } else { "off" };
    vec![
        row(
            "Text Input",
            "Correct spelling automatically",
            "correct-spelling-automatically",
            on(status
                .as_ref()
                .is_some_and(|s| s.correct_spelling_automatically)),
            Kind::Toggle,
            "",
        ),
        row(
            "Text Input",
            "Capitalize words automatically",
            "capitalize-words-automatically",
            on(status
                .as_ref()
                .is_some_and(|s| s.capitalize_words_automatically)),
            Kind::Toggle,
            "",
        ),
        row(
            "Text Input",
            "Add period with double-space",
            "add-period-with-double-space",
            on(status
                .as_ref()
                .is_some_and(|s| s.add_period_with_double_space)),
            Kind::Toggle,
            "",
        ),
        row(
            "Text Input",
            "Use smart quotes and dashes",
            "use-smart-quotes-and-dashes",
            on(status
                .as_ref()
                .is_some_and(|s| s.use_smart_quotes_and_dashes)),
            Kind::Toggle,
            "",
        ),
        row(
            "Text Input",
            "Show inline predictive text",
            "show-inline-predictive-text",
            on(status
                .as_ref()
                .is_some_and(|s| s.show_inline_predictive_text)),
            Kind::Toggle,
            "",
        ),
    ]
}

fn keyboard_input_sources_fields() -> Vec<LiveField> {
    let status = keyboard::get().ok();
    let on = |flag: bool| if flag { "on" } else { "off" };
    let mut fields = vec![
        row(
            "Input Sources",
            "Show Input menu in menu bar",
            "show-input-menu-in-menu-bar",
            on(status
                .as_ref()
                .is_some_and(|s| s.show_input_menu_in_menu_bar)),
            Kind::Toggle,
            "",
        ),
        row(
            "Input Sources",
            "Automatically switch to a document’s input source",
            "automatically-switch-to-documents-input-source",
            on(status
                .as_ref()
                .is_some_and(|s| s.automatically_switch_to_documents_input_source)),
            Kind::Toggle,
            "",
        ),
    ];
    if let Some(status) = status.as_ref() {
        for source in &status.input_sources {
            fields.push(row(
                "Input Sources",
                &source.label,
                source.id.as_str(),
                "on",
                Kind::Fixed,
                "",
            ));
        }
    }
    fields
}

fn keyboard_shortcuts_fields() -> Vec<LiveField> {
    let status = keyboard::get().ok();
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        fields.push(row(
            "",
            "Restore Defaults",
            "restore-defaults",
            "run",
            Kind::Action,
            "",
        ));
        fields.push(row(
            "Modifier Keys",
            "Caps Lock (⇪) key",
            "modifier-caps-lock",
            status.modifier_caps_lock.as_str(),
            Kind::Fixed,
            "",
        ));
        fields.push(row(
            "Modifier Keys",
            "Control (⌃) key",
            "modifier-control",
            status.modifier_control.as_str(),
            Kind::Fixed,
            "",
        ));
        fields.push(row(
            "Modifier Keys",
            "Option (⌥) key",
            "modifier-option",
            status.modifier_option.as_str(),
            Kind::Fixed,
            "",
        ));
        fields.push(row(
            "Modifier Keys",
            "Command (⌘) key",
            "modifier-command",
            status.modifier_command.as_str(),
            Kind::Fixed,
            "",
        ));
        fields.push(row(
            "Modifier Keys",
            "Globe (🌐︎) key",
            "modifier-globe",
            status.modifier_globe.as_str(),
            Kind::Fixed,
            "",
        ));
    }
    if let Some(status) = status {
        for shortcut in status.shortcuts {
            let combo_key = shortcut.id.replacen("shortcut:", "combo:", 1);
            fields.push(row(
                &shortcut.section,
                &shortcut.label,
                shortcut.id,
                if shortcut.enabled { "on" } else { "off" },
                Kind::Toggle,
                "",
            ));
            let combo_label = format!("{} combo", shortcut.label);
            fields.push(row(
                &shortcut.section,
                combo_label.as_str(),
                combo_key.as_str(),
                shortcut.combo.as_str(),
                Kind::Text,
                "",
            ));
        }
    }
    fields
}

fn mouse_fields() -> Vec<LiveField> {
    let status = mouse::get().ok();
    vec![live(
        "natural-scroll",
        on_off(status.as_ref().and_then(|s| s.natural_scroll)),
        Kind::Toggle,
    )]
}

fn printer_fields() -> Vec<LiveField> {
    let status = printers::get().ok();
    let default = status
        .as_ref()
        .map(|s| s.default_destination.as_str())
        .unwrap_or("—");
    let cycle = status
        .as_ref()
        .map(printers::default_options)
        .unwrap_or(&["—"]);
    let mut fields = vec![
        row(
            "Printers",
            "Default printer",
            "default",
            default,
            Kind::Cycle(cycle),
            "",
        ),
        row(
            "Printers",
            "Printer sharing",
            "sharing",
            on_off(status.as_ref().map(|s| s.sharing)),
            Kind::Toggle,
            "",
        ),
    ];
    if let Some(status) = status.as_ref() {
        for dest in &status.destinations {
            let shared = status
                .shared
                .iter()
                .find(|(name, _)| name == dest)
                .map(|(_, on)| *on)
                .unwrap_or(false);
            fields.push(row(
                "Printers",
                dest,
                format!("share:{dest}"),
                on_off(Some(shared)),
                Kind::Toggle,
                "Share this printer on the network",
            ));
            fields.push(row(
                "Printers",
                dest,
                format!("remove:{dest}"),
                "run",
                Kind::Action,
                "Remove Printer…",
            ));
        }
    }
    fields.push(row(
        "Printers",
        "Add Printer, Scanner, or Fax…",
        "add",
        "SS2Probe,socket://127.0.0.1:9",
        Kind::Action,
        "",
    ));
    fields
}

fn date_time_fields() -> Vec<LiveField> {
    let status = date_time::get().ok();
    vec![
        live(
            "timezone",
            status.as_ref().map(|s| s.timezone.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "clock",
            status.as_ref().map(|s| s.clock.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "24-hour-time",
            on_off(status.as_ref().map(|s| s.twenty_four_hour)),
            Kind::Toggle,
        ),
        live(
            "set-time-automatically",
            on_off(status.as_ref().map(|s| s.set_time_automatically)),
            Kind::Fixed,
        ),
        live(
            "set-timezone-automatically",
            on_off(status.as_ref().map(|s| s.set_timezone_automatically)),
            Kind::Fixed,
        ),
    ]
}

fn language_fields() -> Vec<LiveField> {
    let status = language_region::get().ok();
    vec![
        live(
            "locale",
            status.as_ref().map(|s| s.locale.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "languages",
            status.as_ref().map(|s| s.languages.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "calendar",
            status
                .as_ref()
                .map(|s| s.calendar.as_str())
                .unwrap_or("gregorian"),
            Kind::Fixed,
        ),
        live(
            "temperature",
            status
                .as_ref()
                .map(|s| s.temperature.as_str())
                .unwrap_or("fahrenheit"),
            Kind::Cycle(language_region::TEMPERATURE_UNITS),
        ),
        live(
            "measurement",
            status
                .as_ref()
                .map(|s| s.measurement.as_str())
                .unwrap_or("us"),
            Kind::Cycle(language_region::MEASUREMENT_SYSTEMS),
        ),
        live(
            "first-day-of-week",
            status
                .as_ref()
                .map(|s| s.first_day_of_week.as_str())
                .unwrap_or("sunday"),
            Kind::Cycle(language_region::FIRST_WEEKDAY_TOKENS),
        ),
        live(
            "date-format",
            status
                .as_ref()
                .map(|s| s.date_format.as_str())
                .unwrap_or("m-d-yy"),
            Kind::Cycle(language_region::DATE_FORMAT_TOKENS),
        ),
        live(
            "number-format",
            status
                .as_ref()
                .map(|s| s.number_format.as_str())
                .unwrap_or("comma-dot"),
            Kind::Cycle(language_region::NUMBER_FORMAT_TOKENS),
        ),
        live(
            "live-text",
            on_off(status.as_ref().map(|s| s.live_text)),
            Kind::Toggle,
        ),
    ]
}

fn software_update_fields() -> Vec<LiveField> {
    let status = software_update::get().ok();
    let mut fields = vec![live(
        "recommended",
        &status
            .as_ref()
            .map(|s| s.recommended.len().to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    )];
    if let Some(status) = status {
        for label in status.recommended {
            fields.push(live("update", &label, Kind::Fixed));
        }
    }
    fields
}

fn time_machine_fields() -> Vec<LiveField> {
    let status = time_machine::get().ok();
    vec![live(
        "destinations",
        &status
            .as_ref()
            .map(|s| s.destinations.to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    )]
}

fn storage_fields() -> Vec<LiveField> {
    Vec::new()
}

fn passwords_fields() -> Vec<LiveField> {
    let status = system_settings_core::passwords::get().ok();
    vec![
        live(
            "autofill-passwords-passkeys",
            on_off(
                status
                    .as_ref()
                    .map(|value| value.autofill_passwords_passkeys),
            ),
            Kind::Toggle,
        ),
        live(
            "autofill-from-passwords",
            on_off(status.as_ref().map(|value| value.autofill_from_passwords)),
            Kind::Toggle,
        ),
        live(
            "delete-after-use",
            on_off(status.as_ref().map(|value| value.delete_after_use)),
            Kind::Toggle,
        ),
        live(
            "set-up-codes-in",
            status
                .as_ref()
                .map(|s| s.set_up_codes_in.as_str())
                .unwrap_or("passwords"),
            Kind::Cycle(&["passwords"]),
        ),
    ]
}

fn airdrop_fields() -> Vec<LiveField> {
    let status = airdrop::get().ok();
    vec![
        live(
            "discoverable",
            status
                .as_ref()
                .map(|s| s.discoverable_mode.as_str())
                .unwrap_or("off"),
            Kind::Fixed,
        ),
        live(
            "handoff",
            on_off(status.as_ref().map(|value| value.handoff)),
            Kind::Toggle,
        ),
        live(
            "iphone-widgets",
            on_off(status.as_ref().map(|value| value.iphone_widgets)),
            Kind::Fixed,
        ),
        live(
            "airplay-receiver",
            on_off(status.as_ref().map(|value| value.airplay_receiver)),
            Kind::Fixed,
        ),
    ]
}

fn login_item_fields() -> Vec<LiveField> {
    let status = login_items::get().ok();
    vec![
        live(
            "open-at-login",
            status
                .as_ref()
                .map(|s| s.open_at_login.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "background",
            &status
                .as_ref()
                .map(|s| s.background.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "items",
            &status
                .as_ref()
                .map(|s| s.item_lines.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
    ]
}

fn apple_account_identity(
    status: Option<&apple_account::AppleAccountStatus>,
) -> Vec<LiveField> {
    vec![
        live(
            "configured",
            on_off(status.map(|s| s.configured)),
            Kind::Fixed,
        ),
        live(
            "name",
            status.map(|s| s.name.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "email",
            status.map(|s| s.email.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
    ]
}

fn apple_account_hub_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    // Settings hub is photo + name + email, then spyglass. No "Signed in".
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        fields.push(live("name", status.name.as_str(), Kind::Fixed));
        fields.push(live("email", status.email.as_str(), Kind::Fixed));
    }
    for (key, label) in apple_account::HUB_ACCOUNT {
        fields.push(row("", label, *key, "›", Kind::Enter, ""));
    }
    for (key, label) in apple_account::HUB_SERVICES {
        fields.push(row("", label, *key, "›", Kind::Enter, ""));
    }
    for device in apple_account::devices() {
        fields.push(row(
            "Devices",
            &device.name,
            format!("device:{}", device.id),
            &device.model,
            Kind::Enter,
            "",
        ));
    }
    fields.push(row(
        "",
        "Contact Key Verification",
        "apple-account-ckv",
        "›",
        Kind::Enter,
        "",
    ));
    fields.push(row(
        "",
        "Sign Out...",
        "sign-out",
        "run",
        Kind::Action,
        "",
    ));
    fields
}

fn icloud_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    let mut fields = Vec::new();
    for (token, label) in apple_account::ICLOUD_PLUS {
        fields.push(row(
            "iCloud+ Features",
            label,
            *token,
            "—",
            Kind::Fixed,
            "",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for token in apple_account::SAVED_TO_ICLOUD
        .iter()
        .copied()
        .chain(apple_account::SERVICES.iter().map(|(id, _, _)| *id))
    {
        if !seen.insert(token) {
            continue;
        }
        let on = status
            .as_ref()
            .map(|s| apple_account::service_on(s, token))
            .unwrap_or(false);
        fields.push(row(
            "Saved to iCloud",
            apple_account::service_label(token),
            token,
            on_off(Some(on)),
            Kind::Toggle,
            "",
        ));
    }
    fields.push(row(
        "Saved to iCloud",
        "Optimize Mac Storage",
        "optimize-storage",
        on_off(status.as_ref().map(|s| s.optimize_storage)),
        Kind::Toggle,
        "",
    ));
    fields
}

fn apple_account_personal_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    let mut fields = apple_account_identity(status.as_ref());
    fields.push(live(
        "birthday",
        status
            .as_ref()
            .map(|s| s.birthday.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("—"),
        Kind::Fixed,
    ));
    fields.push(live(
        "phone",
        status
            .as_ref()
            .map(|s| s.phone.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("—"),
        Kind::Fixed,
    ));
    fields
}

fn apple_account_security_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![
        live(
            "email",
            status.as_ref().map(|s| s.email.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live("recovery-contact", "—", Kind::Fixed),
        live("legacy-contact", "—", Kind::Fixed),
    ]
}

fn apple_account_payment_fields() -> Vec<LiveField> {
    apple_account_identity(apple_account::get().ok().as_ref())
}

fn apple_account_media_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![live(
        "subscriptions",
        status
            .as_ref()
            .map(|s| s.subscriptions.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("—"),
        Kind::Fixed,
    )]
}

fn apple_account_siwa_fields() -> Vec<LiveField> {
    apple_account_identity(apple_account::get().ok().as_ref())
}

fn apple_account_ckv_fields() -> Vec<LiveField> {
    vec![live("contact-key-verification", "—", Kind::Fixed)]
}

fn family_home_prefix(page_id: &str) -> &'static str {
    if page_id == "family" || page_id.starts_with("family-") {
        "family"
    } else {
        "apple-account-family"
    }
}

fn apple_account_family_fields(page_id: &str) -> Vec<LiveField> {
    let status = apple_account::get().ok();
    let prefix = family_home_prefix(page_id);
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        for member in &status.members {
            let mut field = row(
                "",
                &member.display_name,
                format!("member:{}", member.id),
                &member.role_label,
                Kind::Enter,
                "",
            );
            field.photo = member.picture.clone();
            fields.push(field);
        }
        if status.add_member {
            fields.push(row(
                "",
                apple_account::ADD_MEMBER_LABEL,
                "add-member",
                "run",
                Kind::Action,
                "",
            ));
        }
        fields.push(row(
            "",
            apple_account::RECOMMENDED_LABEL,
            format!("{prefix}-recommended"),
            &status.recommended,
            Kind::Enter,
            "",
        ));
        fields.push(row(
            "",
            apple_account::SUBSCRIPTIONS_LABEL,
            format!("{prefix}-subscriptions"),
            &status.subscriptions,
            Kind::Enter,
            "",
        ));
        fields.push(row(
            "",
            apple_account::PURCHASE_SHARING_LABEL,
            format!("{prefix}-purchase-sharing"),
            &status.purchase_sharing,
            Kind::Enter,
            "",
        ));
        fields.push(row(
            "",
            apple_account::LOCATION_SHARING_LABEL,
            format!("{prefix}-location-sharing"),
            &status.location_sharing,
            Kind::Enter,
            "",
        ));
    }
    fields
}

fn apple_account_family_member_fields(id: &str) -> Vec<LiveField> {
    let status = apple_account::get().ok();
    let member = status
        .as_ref()
        .and_then(|s| s.members.iter().find(|m| m.id == id));
    let mut field = row(
        "",
        member.map(|m| m.display_name.as_str()).unwrap_or("—"),
        if id.is_empty() {
            "member".to_string()
        } else {
            format!("member:{id}")
        },
        member.map(|m| m.role_label.as_str()).unwrap_or("—"),
        Kind::Fixed,
        "",
    );
    if let Some(member) = member {
        field.photo = member.picture.clone();
    }
    vec![
        field,
        row(
            "",
            "Ask To Buy",
            "ask-to-buy",
            on_off(member.map(|m| m.ask_to_buy)),
            Kind::Fixed,
            "",
        ),
        row(
            "",
            apple_account::PURCHASE_SHARING_LABEL,
            "purchase-sharing",
            member
                .map(|m| apple_account::purchase_sharing_status(m.purchase_sharing))
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
    ]
}

fn apple_account_family_recommended_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![
        row(
            "",
            apple_account::RECOMMENDED_LABEL,
            "recommended",
            status
                .as_ref()
                .map(|s| s.recommended.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "",
            apple_account::FAMILY_CHECKLIST_SUBTITLE,
            "family-checklist",
            "—",
            Kind::Fixed,
            "",
        ),
    ]
}

fn apple_account_family_subscriptions_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![row(
        "",
        apple_account::SUBSCRIPTIONS_LABEL,
        "subscriptions",
        status
            .as_ref()
            .map(|s| s.subscriptions.as_str())
            .unwrap_or("—"),
        Kind::Fixed,
        "",
    )]
}

fn apple_account_family_purchase_sharing_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![row(
        "",
        apple_account::PURCHASE_SHARING_LABEL,
        "purchase-sharing",
        status
            .as_ref()
            .map(|s| s.purchase_sharing.as_str())
            .unwrap_or("—"),
        Kind::Fixed,
        "",
    )]
}

fn apple_account_family_location_sharing_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![row(
        "",
        apple_account::LOCATION_SHARING_LABEL,
        "location-sharing",
        status
            .as_ref()
            .map(|s| s.location_sharing.as_str())
            .unwrap_or("—"),
        Kind::Fixed,
        "",
    )]
}

fn apple_account_device_fields(id: &str) -> Vec<LiveField> {
    let device = apple_account::devices().into_iter().find(|d| d.id == id);
    vec![
        live(
            "name",
            device.as_ref().map(|d| d.name.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "model",
            device.as_ref().map(|d| d.model.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
    ]
}

fn profiles_fields() -> Vec<LiveField> {
    let status = profiles::get().ok();
    vec![
        live(
            "installed",
            on_off(status.as_ref().map(|s| s.installed)),
            Kind::Fixed,
        ),
        live("install", "choose…", Kind::File(FileFilter::Profile)),
    ]
}

fn startup_disk_fields() -> Vec<LiveField> {
    let status = startup_disk::get().ok();
    vec![live(
        "current",
        status.as_ref().map(|s| s.current.as_str()).unwrap_or("—"),
        Kind::Fixed,
    )]
}

fn sharing_fields() -> Vec<LiveField> {
    let status = sharing_pane::get().ok();
    let local_host = status.as_ref().map(|s| {
        if s.local_hostname.is_empty() {
            "—".to_string()
        } else if s.local_hostname.ends_with(".local") {
            s.local_hostname.clone()
        } else {
            format!("{}.local", s.local_hostname)
        }
    });
    vec![
        live(
            "computer-name",
            status
                .as_ref()
                .map(|s| s.computer_name.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "local-hostname",
            local_host.as_deref().unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "screen-sharing",
            on_off(status.as_ref().map(|s| s.screen_sharing)),
            Kind::Fixed,
        ),
        live(
            "file-sharing",
            on_off(status.as_ref().map(|s| s.file_sharing)),
            Kind::Fixed,
        ),
        live(
            "media-sharing",
            on_off(status.as_ref().map(|s| s.media_sharing)),
            Kind::Fixed,
        ),
        live(
            "media-sharing-home",
            on_off(status.as_ref().map(|s| s.media_sharing_home)),
            Kind::Fixed,
        ),
        live(
            "media-sharing-guests",
            on_off(status.as_ref().map(|s| s.media_sharing_guests)),
            Kind::Fixed,
        ),
        live(
            "media-sharing-photos",
            on_off(status.as_ref().map(|s| s.media_sharing_photos)),
            Kind::Toggle,
        ),
        live(
            "library-name",
            status
                .as_ref()
                .map(|s| s.library_name.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "content-caching",
            on_off(status.as_ref().map(|s| s.content_caching)),
            Kind::Fixed,
        ),
        live(
            "remote-login",
            on_off(status.as_ref().map(|s| s.remote_login)),
            Kind::Fixed,
        ),
        live(
            "remote-application-scripting",
            on_off(status.as_ref().map(|s| s.remote_application_scripting)),
            Kind::Fixed,
        ),
        live(
            "bluetooth-sharing",
            on_off(status.as_ref().map(|s| s.bluetooth_sharing)),
            Kind::Fixed,
        ),
        live(
            "printer-sharing",
            on_off(status.as_ref().map(|s| s.printer_sharing)),
            Kind::Fixed,
        ),
        live(
            "internet-sharing",
            on_off(status.as_ref().map(|s| s.internet_sharing)),
            Kind::Fixed,
        ),
        live(
            "internet-sharing-from",
            status
                .as_ref()
                .map(|s| s.internet_sharing_from.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "internet-sharing-to",
            status
                .as_ref()
                .map(|s| s.internet_sharing_to.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "remote-management",
            on_off(status.as_ref().map(|s| s.remote_management)),
            Kind::Fixed,
        ),
    ]
}

fn presence_fields(
    status: system_settings_core::Result<account_panes::Presence>,
) -> Vec<LiveField> {
    let status = status.ok();
    vec![
        live(
            "present",
            on_off(status.as_ref().map(|s| s.present)),
            Kind::Fixed,
        ),
        live(
            "detail",
            status.as_ref().map(|s| s.detail.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
    ]
}

fn screen_time_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![
        row(
            "Limit Usage",
            "App & Website Activity",
            "screen-time-activity",
            on_off(status.as_ref().map(|value| value.screen_time_enabled)),
            Kind::Enter,
            "Turn on to see reports, Downtime, App Limits, and Always Allowed.",
        ),
        row(
            "Limit Usage",
            "Screen Distance",
            "screen-time-distance",
            on_off(status.as_ref().map(|value| value.screen_distance)),
            Kind::Enter,
            "Alerts on Face ID iPhone or iPad held too close.",
        ),
        row(
            "Communication",
            "Communication Limits",
            "screen-time-communication",
            &status
                .as_ref()
                .map(|value| screen_time::communication_policy_label(value.communication_policy))
                .unwrap_or_else(|| "—".into()),
            Kind::Enter,
            "Phone, FaceTime, Messages, and iCloud contacts.",
        ),
        row(
            "Communication",
            "Communication Safety",
            "screen-time-safety",
            on_off(status.as_ref().map(|value| {
                value.communication_safety_sending || value.communication_safety_receiving
            })),
            Kind::Enter,
            "",
        ),
        row(
            "Restrictions",
            "Content & Privacy",
            "screen-time-privacy",
            &status
                .as_ref()
                .map(|value| {
                    if value.restriction_count == 0 {
                        "off".into()
                    } else {
                        format!("{} rules", value.restriction_count)
                    }
                })
                .unwrap_or_else(|| "—".into()),
            Kind::Enter,
            "",
        ),
        row(
            "",
            "Share across devices",
            "share-across-devices",
            on_off(status.as_ref().map(|value| value.share_across_devices)),
            Kind::Toggle,
            "Sync Screen Time settings on devices signed in to iCloud.",
        ),
        row(
            "",
            "Lock Screen Time Settings",
            "lock-settings",
            on_off(status.as_ref().map(|value| value.settings_locked)),
            Kind::Toggle,
            "Use a passcode to secure Screen Time settings.",
        ),
        row(
            "",
            "Passcode",
            "lock-passcode",
            "",
            Kind::Text,
            "4-digit code used when locking Screen Time.",
        ),
    ]
}

fn screen_time_activity_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    let enabled = status
        .as_ref()
        .is_some_and(|value| value.screen_time_enabled);
    let mut fields = vec![row(
        "",
        "App & Website Activity",
        "app-website-activity",
        on_off(status.as_ref().map(|value| value.screen_time_enabled)),
        Kind::Toggle,
        "Turning this off disables reports, Downtime, App Limits, and Always Allowed.",
    )];
    if enabled {
        fields.extend([
            row(
                "Limits",
                "App Limits",
                "screen-time-limits",
                &status
                    .as_ref()
                    .map(|value| value.app_limit_count.to_string())
                    .unwrap_or_else(|| "0".into()),
                Kind::Enter,
                "",
            ),
            row(
                "Limits",
                "Downtime",
                "screen-time-downtime",
                &status
                    .as_ref()
                    .map(|value| value.downtime_count.to_string())
                    .unwrap_or_else(|| "0".into()),
                Kind::Enter,
                "",
            ),
            row(
                "Limits",
                "Always Allowed",
                "screen-time-allowed",
                &status
                    .as_ref()
                    .map(|value| value.always_allowed_count.to_string())
                    .unwrap_or_else(|| "0".into()),
                Kind::Enter,
                "",
            ),
        ]);
    }
    fields
}

fn screen_time_distance_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![row(
        "",
        "Screen Distance",
        "screen-distance",
        on_off(status.as_ref().map(|value| value.screen_distance)),
        Kind::Fixed,
        "To reduce eye strain, Screen Distance alerts when a Face ID iPhone or iPad is held too close.",
    )]
}

fn screen_time_communication_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![
        row(
            "",
            "During Screen Time",
            "communication-limits",
            &status
                .as_ref()
                .map(|value| screen_time::communication_policy_label(value.communication_policy))
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
            "Limits apply to Phone, FaceTime, Messages, and iCloud contacts.",
        ),
        row(
            "",
            "During Downtime",
            "communication-while-limited",
            &status
                .as_ref()
                .map(|value| {
                    screen_time::communication_policy_label(
                        value.communication_while_limited_policy,
                    )
                })
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
            "",
        ),
    ]
}

fn screen_time_safety_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![
        row(
            "",
            "Communication Safety",
            "communication-safety",
            on_off(status.as_ref().map(|value| {
                value.communication_safety_sending || value.communication_safety_receiving
            })),
            Kind::Fixed,
            "Detects sensitive photos and videos before they are sent or viewed.",
        ),
        row(
            "",
            "Notifications",
            "communication-safety-notification",
            on_off(
                status
                    .as_ref()
                    .map(|value| value.communication_safety_notification),
            ),
            Kind::Fixed,
            "",
        ),
    ]
}

fn screen_time_privacy_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    let mut fields = vec![row(
        "",
        "Content & Privacy",
        "content-privacy",
        &status
            .as_ref()
            .map(|value| {
                if value.restriction_count == 0 {
                    "off".into()
                } else {
                    format!("{} rules", value.restriction_count)
                }
            })
            .unwrap_or_else(|| "—".into()),
        Kind::Fixed,
        "",
    )];
    if let Some(status) = status.as_ref() {
        if status.restrictions.is_empty() {
            fields.push(row(
                "Rules",
                "none",
                "content-privacy-empty",
                "off",
                Kind::Fixed,
                "",
            ));
        }
        for (index, rule) in status.restrictions.iter().enumerate() {
            fields.push(row(
                "Rules",
                rule,
                format!("content-privacy:{index}"),
                "on",
                Kind::Fixed,
                "",
            ));
        }
    }
    fields
}

fn screen_time_limits_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    let mut fields = vec![row(
        "",
        "App Limits",
        "app-limits",
        &status
            .as_ref()
            .map(|value| value.app_limit_count.to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
        "Daily time limits reset at midnight.",
    )];
    if let Some(status) = status.as_ref() {
        if status.app_limits.is_empty() {
            fields.push(row(
                "Limits",
                "none",
                "app-limits-empty",
                "off",
                Kind::Fixed,
                "",
            ));
        }
        for (index, limit) in status.app_limits.iter().enumerate() {
            fields.push(row(
                "Limits",
                limit,
                format!("app-limit:{index}"),
                "on",
                Kind::Fixed,
                "",
            ));
        }
    }
    fields
}

fn screen_time_downtime_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![row(
        "",
        "Downtime",
        "downtime",
        &status
            .as_ref()
            .map(|value| {
                if value.downtime_count == 0 {
                    "off".into()
                } else {
                    format!("{} schedule", value.downtime_count)
                }
            })
            .unwrap_or_else(|| "—".into()),
        Kind::Fixed,
        "Block the device on a schedule.",
    )]
}

fn screen_time_allowed_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    let mut fields = vec![row(
        "",
        "Always Allowed",
        "always-allowed",
        &status
            .as_ref()
            .map(|value| value.always_allowed_count.to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
        "Apps available during Downtime or after an App Limit.",
    )];
    if let Some(status) = status.as_ref() {
        if status.always_allowed.is_empty() {
            fields.push(row(
                "Apps",
                "none",
                "always-allowed-empty",
                "off",
                Kind::Fixed,
                "",
            ));
        }
        for (index, app) in status.always_allowed.iter().enumerate() {
            fields.push(row(
                "Apps",
                app,
                format!("always-allowed:{index}"),
                "on",
                Kind::Fixed,
                "",
            ));
        }
    }
    fields
}

fn sound_fields() -> Vec<LiveField> {
    let status = sound::get().ok();
    let fields = vec![
        live(
            "alert-sound",
            status
                .as_ref()
                .map(|value| value.alert_sound.as_str())
                .unwrap_or("Boop"),
            Kind::Cycle(sound::ALERT_SOUNDS),
        ),
        live("play-alert", "play", Kind::Action),
        live(
            "alert-volume",
            &status
                .as_ref()
                .map(|value| value.alert_volume.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Text,
        ),
        live(
            "boot-chime",
            on_off(status.as_ref().map(|value| value.play_boot_chime)),
            Kind::Fixed,
        ),
        live(
            "ui-effects",
            on_off(status.as_ref().map(|value| value.play_ui_sound_effects)),
            Kind::Toggle,
        ),
        live(
            "volume-feedback",
            on_off(status.as_ref().map(|value| value.play_volume_feedback)),
            Kind::Toggle,
        ),
        live(
            "alert-device",
            status
                .as_ref()
                .and_then(|value| value.alert_device.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        row(
            "Output & Input",
            "Output",
            "sound-output",
            status
                .as_ref()
                .and_then(|value| value.default_output.as_deref())
                .unwrap_or("—"),
            Kind::Enter,
            "",
        ),
        row(
            "Output & Input",
            "Input",
            "sound-input",
            status
                .as_ref()
                .and_then(|value| value.default_input.as_deref())
                .unwrap_or("—"),
            Kind::Enter,
            "",
        ),
    ];
    fields
}

fn sound_output_fields() -> Vec<LiveField> {
    let status = sound::get().ok();
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        for device in &status.output_devices {
            let value = if device.is_default {
                format!("selected · {}", device.transport)
            } else {
                device.transport.clone()
            };
            fields.push(row(
                "Output",
                &device.name,
                format!("default-output:{}", device.name),
                &value,
                Kind::Action,
                "",
            ));
        }
        fields.push(live(
            "output-volume",
            &status.output_volume.to_string(),
            Kind::Text,
        ));
        fields.push(live(
            "output-muted",
            on_off(Some(status.output_muted)),
            Kind::Toggle,
        ));
    }
    fields
}

fn sound_input_fields() -> Vec<LiveField> {
    let status = sound::get().ok();
    let mut fields = Vec::new();
    if let Some(status) = status.as_ref() {
        for device in &status.input_devices {
            let value = if device.is_default {
                format!("selected · {}", device.transport)
            } else {
                device.transport.clone()
            };
            fields.push(row(
                "Input",
                &device.name,
                format!("default-input:{}", device.name),
                &value,
                Kind::Action,
                "",
            ));
        }
        fields.push(live(
            "input-volume",
            &status.input_volume.to_string(),
            Kind::Fixed,
        ));
    }
    fields
}

fn on_off(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "on",
        Some(false) => "off",
        None => "—",
    }
}

fn dash(value: &str) -> &str {
    if value.is_empty() {
        "—"
    } else {
        value
    }
}

fn notification_fields() -> Vec<LiveField> {
    let status = notifications::get().ok();
    let mut fields = vec![
        row(
            "Notifications",
            "Show previews",
            "content-visibility",
            status
                .as_ref()
                .map(|value| value.content_visibility.as_str())
                .unwrap_or("always"),
            Kind::Cycle(&["always", "when-unlocked", "never"]),
            "",
        ),
        row(
            "Notifications",
            "Notification grouping",
            "sort-order",
            status
                .as_ref()
                .map(|value| value.sort_order.as_str())
                .unwrap_or("automatic"),
            Kind::Cycle(&["automatic", "by-app", "off"]),
            "",
        ),
        row(
            "Notifications",
            "Summarize notifications",
            "summarize-previews",
            on_off(status.as_ref().map(|value| value.summarize_previews)),
            Kind::Toggle,
            "",
        ),
        row(
            "Notifications",
            "Play sounds for notifications from iPhone",
            "forwarded-sounds",
            on_off(status.as_ref().map(|value| value.play_forwarded_notification_sounds)),
            Kind::Toggle,
            "",
        ),
        row(
            "Notifications",
            "Show when display is sleeping",
            "allow-when-sleeping",
            on_off(status.as_ref().map(|value| value.allow_when_display_sleeping)),
            Kind::Toggle,
            "",
        ),
        row(
            "Notifications",
            "Show when screen is locked",
            "allow-when-locked",
            on_off(status.as_ref().map(|value| value.allow_when_locked)),
            Kind::Toggle,
            "",
        ),
        row(
            "Notifications",
            "Show when mirroring or sharing the display",
            "allow-when-mirroring",
            on_off(status.as_ref().map(|value| value.allow_when_mirroring)),
            Kind::Toggle,
            "",
        ),
    ];
    if let Some(status) = status {
        for (bundle, style) in status.per_app_alert_styles {
            fields.push(row(
                "App Notifications",
                &bundle,
                format!("app:{bundle}"),
                &style,
                Kind::Toggle,
                "",
            ));
        }
    }
    fields
}

fn focus_fields() -> Vec<LiveField> {
    let focus = focus::get().ok();
    let active_name = focus
        .as_ref()
        .and_then(|status| status.modes.iter().find(|mode| mode.active))
        .map(|mode| mode.name.as_str())
        .unwrap_or("none");
    let mut fields = vec![
        live("active-mode", active_name, Kind::Fixed),
        live(
            "share-across-devices",
            on_off(focus.as_ref().map(|status| status.share_across_devices)),
            Kind::Fixed,
        ),
    ];
    if let Some(status) = focus {
        for mode in status.modes {
            let id = mode.identifier;
            fields.push(row(
                &mode.name,
                "Show in Focus list",
                format!("visible:{id}"),
                if mode.visible { "on" } else { "off" },
                Kind::Toggle,
                "",
            ));
            fields.push(row(
                &mode.name,
                "Dim Lock Screen",
                format!("dims-lock-screen:{id}"),
                if mode.dims_lock_screen { "on" } else { "off" },
                Kind::Toggle,
                "",
            ));
            fields.push(row(
                &mode.name,
                "Hide notification badges",
                format!("hide-badges:{id}"),
                if mode.hides_application_badges {
                    "on"
                } else {
                    "off"
                },
                Kind::Toggle,
                "",
            ));
            if mode.trigger_count > 0 {
                fields.push(row(
                    &mode.name,
                    "Schedule",
                    format!("schedule:{id}"),
                    if mode.schedule_enabled { "on" } else { "off" },
                    Kind::Toggle,
                    "",
                ));
            }
        }
    }
    fields
}

fn vpn_fields() -> Vec<LiveField> {
    let status = vpn::get().ok();
    let mut fields = Vec::new();
    if let Some(status) = status {
        for configuration in status.configurations {
            fields.push(row(
                "",
                &configuration.name,
                format!("session:{}", configuration.name),
                on_off(Some(configuration.connected)),
                Kind::Toggle,
                "",
            ));
        }
    }
    fields.push(row(
        "",
        "Add VPN Configuration…",
        "add-configuration",
        "›",
        Kind::Fixed,
        "",
    ));
    fields
}

fn network_fields() -> Vec<LiveField> {
    let n = network::get().ok();
    let mut fields = vec![
        live(
            "active-interface",
            n.as_ref()
                .and_then(|s| s.active_interface.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "ipv4-address",
            n.as_ref()
                .and_then(|s| s.ipv4_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "default-gateway",
            n.as_ref()
                .and_then(|s| s.default_gateway.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "firewall",
            if n.as_ref().map(|s| s.firewall_enabled).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "firewall-block-all",
            if n.as_ref().map(|s| s.firewall_block_all).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "firewall-allow-signed",
            if n.as_ref().map(|s| s.firewall_allow_signed).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "firewall-allow-signed-app",
            if n.as_ref()
                .map(|s| s.firewall_allow_signed_app)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "firewall-apps",
            &n.as_ref()
                .map(|s| s.firewall_apps.len().to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "firewall-stealth",
            if n.as_ref().map(|s| s.firewall_stealth).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
    ];
    if let Some(status) = &n {
        for app in &status.firewall_apps {
            let name = app
                .path
                .rsplit('/')
                .next()
                .unwrap_or(&app.path)
                .to_string();
            fields.push(row(
                "Firewall Options",
                &name,
                format!("firewall-app-incoming:{}", app.path),
                if app.incoming_allowed { "on" } else { "off" },
                Kind::Toggle,
                &app.path,
            ));
        }
    }
    fields.push(live(
        "services",
        &n.as_ref()
            .map(|s| s.services.len().to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    ));
    if let Some(status) = &n {
        for service in &status.services {
            // Wi-Fi stays on the Wi-Fi pane; flipping it here would drop the host.
            if service.name == "Wi-Fi" {
                continue;
            }
            fields.push(live(
                &format!("service-enable:{}", service.name),
                if service.enabled { "on" } else { "off" },
                Kind::Toggle,
            ));
        }
    }
    fields
}

fn bluetooth_fields() -> Vec<LiveField> {
    let status = bluetooth::get().ok();
    let mut fields = vec![
        row(
            "",
            "Bluetooth",
            "power",
            on_off(status.as_ref().map(|value| value.power)),
            Kind::Toggle,
            "",
        ),
        row(
            "",
            "Discoverable",
            "discoverable",
            on_off(status.as_ref().map(|value| value.discoverable)),
            Kind::Toggle,
            "",
        ),
    ];
    if let Some(status) = status {
        for device in status.devices {
            fields.push(row(
                "My Devices",
                &device.name,
                format!("device:{}", device.address),
                on_off(Some(device.connected)),
                Kind::Toggle,
                "",
            ));
        }
    }
    fields.push(row(
        "",
        "Advanced…",
        "bluetooth-advanced",
        "›",
        Kind::Enter,
        "",
    ));
    fields
}

fn bluetooth_advanced_fields() -> Vec<LiveField> {
    let status = bluetooth::get().ok();
    let mut fields = vec![
        row(
            "Advanced",
            "Bluetooth address",
            "address",
            status
                .as_ref()
                .and_then(|value| value.address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "Advanced",
            "Open Bluetooth setup assistant if no keyboard is detected",
            "auto-seek-keyboard",
            on_off(status.as_ref().map(|value| value.auto_seek_keyboard)),
            Kind::Fixed,
            "",
        ),
        row(
            "Advanced",
            "Open Bluetooth setup assistant if no mouse or trackpad is detected",
            "auto-seek-pointing",
            on_off(status.as_ref().map(|value| value.auto_seek_pointing)),
            Kind::Fixed,
            "",
        ),
    ];
    if let Some(status) = status {
        if !status.serial_ports.is_empty() {
            fields.push(row(
                "Advanced",
                "Bluetooth serial ports",
                "serial-ports",
                &status.serial_ports.join(", "),
                Kind::Fixed,
                "",
            ));
        }
    }
    fields
}

fn battery_fields() -> Vec<LiveField> {
    let status = battery::get().ok();
    let history = battery::usage_history().ok();
    let charging = status
        .as_ref()
        .map(|battery| {
            if battery.charged {
                "charged"
            } else if battery.charging {
                "charging"
            } else {
                "on-battery"
            }
        })
        .unwrap_or("—");
    vec![
        live(
            "low-power-mode",
            status
                .as_ref()
                .map(|battery| battery.low_power_mode_setting.as_str())
                .unwrap_or("never"),
            Kind::Cycle(battery::LOW_POWER_MODES),
        ),
        live(
            "health",
            status
                .as_ref()
                .and_then(|battery| battery.health.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live("charging", charging, Kind::Fixed),
        row(
            "Usage History",
            "Usage History",
            "usage-period",
            history
                .as_ref()
                .map(|usage| usage.period.as_str())
                .unwrap_or("last-24-hours"),
            Kind::Cycle(battery::USAGE_PERIODS),
            history
                .as_ref()
                .map(|usage| format!("{}  {}", usage.last_charged_line, usage.last_charged_when))
                .unwrap_or_default()
                .as_str(),
        ),
        row("", "Options…", "battery-options", "›", Kind::Enter, ""),
    ]
}

fn battery_options_fields() -> Vec<LiveField> {
    let status = battery::get().ok();
    let on_off = |on: bool| if on { "on" } else { "off" };
    vec![
        row(
            "Options",
            "Optimized Battery Charging",
            "optimized-charging",
            on_off(
                status
                    .as_ref()
                    .is_some_and(|battery| battery.optimized_charging),
            ),
            Kind::Toggle,
            "",
        ),
        row(
            "Options",
            "Slightly dim the display on battery",
            "slightly-dim-display-on-battery",
            on_off(
                status
                    .as_ref()
                    .is_some_and(|battery| battery.slightly_dim_display_on_battery),
            ),
            Kind::Toggle,
            "",
        ),
        row(
            "Options",
            "Prevent automatic sleeping on power adapter when the display is off",
            "prevent-sleep-on-power-adapter",
            on_off(
                status
                    .as_ref()
                    .is_some_and(|battery| battery.prevent_sleep_on_power_adapter),
            ),
            Kind::Toggle,
            "",
        ),
        row(
            "Options",
            "Put hard disks to sleep when possible",
            "put-hard-disks-to-sleep",
            status
                .as_ref()
                .map(|battery| battery.put_hard_disks_to_sleep.as_str())
                .unwrap_or("always"),
            Kind::Cycle(battery::POWER_SOURCE_MODES),
            "",
        ),
        row(
            "Options",
            "Wake for network access",
            "wake-for-network-access",
            status
                .as_ref()
                .map(|battery| battery.wake_for_network_access.as_str())
                .unwrap_or("never"),
            Kind::Cycle(battery::POWER_SOURCE_MODES),
            "While sleeping, your Mac can receive incoming network traffic, such as iMessages and other iCloud updates, to keep your applications up to date.",
        ),
        row(
            "Options",
            "Optimize video streaming while on battery",
            "optimize-video-streaming-on-battery",
            on_off(
                status
                    .as_ref()
                    .is_some_and(|battery| battery.optimize_video_streaming_on_battery),
            ),
            Kind::Toggle,
            "To increase battery life, your Mac will stream high-dynamic-range (HDR) video in standard-dynamic-range (SDR).",
        ),
    ]
}

fn wifi_fields() -> Vec<LiveField> {
    let w = std::thread::scope(|scope| {
        let status = scope.spawn(wifi::get);
        scope.spawn(wifi::prefetch_details);
        status.join().ok().and_then(|status| status.ok())
    });
    let scan = wifi::cached_scan().unwrap_or_default();
    wifi::request_scan();
    let current = w
        .as_ref()
        .and_then(|status| status.current_network.clone())
        .unwrap_or_default();
    let power = w.as_ref().is_some_and(|status| status.power);
    let mut fields = vec![row(
        "",
        "Wi-Fi",
        "power",
        on_off(w.as_ref().map(|status| status.power)),
        Kind::Toggle,
        "",
    )];
    if power {
        if !current.is_empty() {
            fields.push(row(
                "",
                &current,
                "current-network",
                "connected",
                Kind::Fixed,
                "",
            ));
            fields.push(row(
                "",
                "Details…",
                "wifi-details",
                "›",
                Kind::Enter,
                "",
            ));
        }
        let other_networks: Vec<_> = scan
            .iter()
            .filter(|network| !network.personal_hotspot && network.ssid != current)
            .cloned()
            .collect();
        let personal_hotspots: Vec<_> = scan
            .iter()
            .filter(|network| network.personal_hotspot)
            .cloned()
            .collect();
        for network in other_networks {
            let label = if network.ssid.is_empty() {
                "—"
            } else {
                network.ssid.as_str()
            };
            fields.push(row(
                "Other Networks",
                label,
                format!("join-network:{}", network.ssid),
                dash(&network.security),
                Kind::Fixed,
                "",
            ));
        }
        for network in personal_hotspots {
            let label = if network.ssid.is_empty() {
                "—"
            } else {
                network.ssid.as_str()
            };
            fields.push(row(
                "Personal Hotspots",
                label,
                format!("join-network:{}", network.ssid),
                "—",
                Kind::Fixed,
                "",
            ));
        }
    }
    fields.push(row(
        "",
        "Ask to join networks",
        "ask-to-join-networks",
        &wifi::ask_join_networks_mode().unwrap_or_else(|_| "notify".into()),
        Kind::Cycle(&["notify", "ask", "off"]),
        "",
    ));
    fields.push(row(
        "",
        "Ask to join hotspots",
        "auto-hotspot",
        &wifi::auto_hotspot_mode().unwrap_or_else(|_| "Automatic".into()),
        Kind::Cycle(&["Automatic", "AskToJoin", "Never"]),
        "",
    ));
    fields.push(row(
        "",
        "Advanced…",
        "wifi-advanced",
        "›",
        Kind::Enter,
        "",
    ));
    fields
}

fn wifi_details_fields() -> Vec<LiveField> {
    let status = wifi::get().ok();
    let current = status
        .as_ref()
        .and_then(|value| value.current_network.clone())
        .unwrap_or_default();
    let known = wifi::known_networks()
        .ok()
        .and_then(|networks| networks.into_iter().find(|network| network.ssid == current));
    let http = wifi::web_proxy_endpoint_get().ok();
    let https = wifi::secure_web_proxy_endpoint_get().ok();
    let socks = wifi::socks_proxy_endpoint_get().ok();
    let dns_servers = wifi::dns_servers_get().unwrap_or_default().join(", ");
    let search_domains = wifi::search_domains_get().unwrap_or_default().join(", ");
    let proxy_bypass = wifi::proxy_bypass_domains_get()
        .unwrap_or_default()
        .join(", ");
    let hardware_manual = wifi::hardware_manual_get().unwrap_or(false);
    let hardware_mtu = wifi::hardware_mtu_get().unwrap_or(1500);
    let ipv4_config = wifi::ipv4_config_get().unwrap_or_else(|_| "unknown".into());
    let ipv4_manual = format!(
        "{},{},{}",
        wifi::ipv4_address_get().ok().flatten().unwrap_or_default(),
        wifi::ipv4_subnet_mask_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
        wifi::ipv4_router_get().ok().flatten().unwrap_or_default()
    );
    let dhcp_client_id = wifi::dhcp_client_id_get()
        .ok()
        .flatten()
        .unwrap_or_default();
    let ipv6_config = wifi::ipv6_config_get().unwrap_or_else(|_| "unknown".into());
    let ipv6_manual = format!(
        "{},{},{}",
        wifi::ipv6_address_get().ok().flatten().unwrap_or_default(),
        wifi::ipv6_prefix_length_get()
            .ok()
            .flatten()
            .map(|value| value.to_string())
            .unwrap_or_default(),
        wifi::ipv6_router_get().ok().flatten().unwrap_or_default()
    );
    let netbios_name = wifi::netbios_name_get();
    let workgroup = wifi::workgroup_get();
    let wins_servers = wifi::wins_servers_get().join(", ");
    let profiles_8021x = wifi::profiles_8021x_get().unwrap_or_default().join(", ");
    let managed_wifi_profiles = wifi::managed_wifi_profiles_get()
        .unwrap_or_default()
        .join(", ");
    let mut fields = vec![
        row(
            "Summary",
            "IP address",
            "ipv4-address",
            status
                .as_ref()
                .and_then(|value| value.ipv4_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "Summary",
            "Router",
            "router",
            status
                .as_ref()
                .and_then(|value| value.router.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
        row(
            "Summary",
            "Wi-Fi address",
            "wifi-address",
            status
                .as_ref()
                .and_then(|value| value.wifi_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
    ];
    if let Some(network) = known {
        fields.extend([
            row(
                "Summary",
                "Automatically join this network",
                format!("auto-join:{}", network.ssid),
                on_off(Some(network.auto_join)),
                Kind::Toggle,
                "",
            ),
            row(
                "Summary",
                "Private Wi-Fi address",
                format!("private-address:{}", network.ssid),
                network.private_address_mode.as_deref().unwrap_or("default"),
                Kind::Cycle(&["default", "fixed", "rotating", "off"]),
                "",
            ),
            row(
                "Summary",
                "Low data mode",
                format!("low-data-mode:{}", network.ssid),
                on_off(Some(network.low_data_mode)),
                Kind::Toggle,
                "",
            ),
            row(
                "Summary",
                "Limit IP address tracking",
                format!("limit-ip-tracking:{}", network.ssid),
                on_off(Some(network.limit_ip_tracking)),
                Kind::Toggle,
                "",
            ),
        ]);
    }
    fields.extend([
        row(
            "TCP/IP",
            "Configure IPv4",
            "ipv4-config",
            &ipv4_config,
            Kind::Cycle(&["dhcp", "dhcp-manual", "manual", "off"]),
            "",
        ),
        row(
            "TCP/IP",
            "IP address",
            "ipv4-manual",
            dash(&ipv4_manual),
            Kind::Text,
            "",
        ),
        row(
            "TCP/IP",
            "Renew DHCP Lease",
            "renew-dhcp-lease",
            "run",
            Kind::Action,
            "",
        ),
        row(
            "TCP/IP",
            "DHCP client ID (if required)",
            "dhcp-client-id",
            dash(&dhcp_client_id),
            Kind::Text,
            "",
        ),
        row(
            "TCP/IP",
            "Configure IPv6",
            "ipv6-config",
            &ipv6_config,
            Kind::Cycle(&["automatic", "manual", "link-local"]),
            "",
        ),
        row(
            "TCP/IP",
            "IPv6 address",
            "ipv6-manual",
            dash(&ipv6_manual),
            Kind::Text,
            "",
        ),
        row(
            "DNS",
            "Encrypted DNS Servers or IP addresses",
            "dns-servers",
            dash(&dns_servers),
            Kind::Text,
            "",
        ),
        row(
            "DNS",
            "Search Domains",
            "search-domains",
            dash(&search_domains),
            Kind::Text,
            "",
        ),
        row(
            "WINS",
            "NetBIOS name",
            "netbios-name",
            dash(&netbios_name),
            Kind::Text,
            "",
        ),
        row(
            "WINS",
            "Workgroup",
            "workgroup",
            dash(&workgroup),
            Kind::Text,
            "",
        ),
        row(
            "WINS",
            "WINS Servers",
            "wins-servers",
            dash(&wins_servers),
            Kind::Text,
            "",
        ),
        row(
            "802.1X",
            "802.1X profiles",
            "8021x-profiles",
            if profiles_8021x.is_empty() {
                "—"
            } else {
                &profiles_8021x
            },
            Kind::Fixed,
            "",
        ),
        row(
            "Proxies",
            "Auto proxy discovery",
            "proxy-auto-discovery",
            on_off(Some(wifi::proxy_auto_discovery_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "Automatic proxy configuration",
            "proxy-auto-config",
            on_off(Some(wifi::proxy_auto_config_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "Proxy configuration file URL",
            "proxy-auto-config-url",
            wifi::proxy_auto_config_url_get()
                .ok()
                .flatten()
                .as_deref()
                .unwrap_or("—"),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "Web proxy (HTTP)",
            "proxy-http",
            on_off(Some(wifi::web_proxy_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "Web proxy server",
            "proxy-http-server",
            http.as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "Web proxy port",
            "proxy-http-port",
            &http
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "Secure web proxy (HTTPS)",
            "proxy-https",
            on_off(Some(wifi::secure_web_proxy_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "Secure web proxy server",
            "proxy-https-server",
            https
                .as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "Secure web proxy port",
            "proxy-https-port",
            &https
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "SOCKS proxy",
            "proxy-socks",
            on_off(Some(wifi::socks_proxy_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "SOCKS proxy server",
            "proxy-socks-server",
            socks
                .as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "SOCKS proxy port",
            "proxy-socks-port",
            &socks
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
            "",
        ),
        row(
            "Proxies",
            "Exclude simple hostnames",
            "proxy-exclude-simple",
            on_off(Some(wifi::proxy_exclude_simple_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Proxies",
            "Bypass proxy settings for these hosts & domains",
            "proxy-bypass",
            dash(&proxy_bypass),
            Kind::Text,
            "",
        ),
        row(
            "Hardware",
            "Configure",
            "hardware-config",
            if hardware_manual { "manual" } else { "automatic" },
            Kind::Cycle(&["automatic", "manual"]),
            "",
        ),
        row(
            "Hardware",
            "MTU",
            "hardware-mtu",
            if hardware_mtu == 1500 {
                "standard"
            } else {
                "custom"
            },
            Kind::Cycle(&["standard", "custom"]),
            "",
        ),
        row(
            "Hardware",
            "Custom MTU",
            "hardware-mtu-custom",
            &hardware_mtu.to_string(),
            Kind::Text,
            "",
        ),
        row(
            "Hardware",
            "MAC address",
            "hardware-address",
            status
                .as_ref()
                .and_then(|value| value.hardware_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
    ]);
    if !managed_wifi_profiles.is_empty() {
        fields.push(row(
            "802.1X",
            "Managed network profile",
            "managed-wifi-profiles",
            &managed_wifi_profiles,
            Kind::Fixed,
            "",
        ));
    }
    fields
}

fn wifi_advanced_fields() -> Vec<LiveField> {
    let status = wifi::get().ok();
    let mut fields = vec![
        row(
            "Advanced",
            "Change networks",
            "require-admin-network-change",
            on_off(Some(wifi::require_admin_network_change_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Advanced",
            "Turn Wi-Fi on or off",
            "require-admin-power-toggle",
            on_off(Some(wifi::require_admin_power_toggle_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Advanced",
            "Show legacy networks and options",
            "show-legacy-networks",
            on_off(Some(wifi::legacy_networks_get().unwrap_or(false))),
            Kind::Toggle,
            "",
        ),
        row(
            "Advanced",
            "Wi-Fi MAC address",
            "wifi-address",
            status
                .as_ref()
                .and_then(|value| value.wifi_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
            "",
        ),
    ];
    if let Ok(networks) = wifi::known_networks() {
        for network in networks {
            fields.push(row(
                "Known Networks",
                &network.ssid,
                format!("auto-join:{}", network.ssid),
                on_off(Some(network.auto_join)),
                Kind::Toggle,
                "",
            ));
        }
    }
    fields
}

fn format_saver_delay(seconds: i32) -> String {
    if seconds <= 0 {
        return "never".into();
    }
    if seconds % 3600 == 0 {
        return format!("{}h", seconds / 3600);
    }
    if seconds % 60 == 0 {
        return format!("{}m", seconds / 60);
    }
    format!("{seconds}s")
}

fn short_url(url: Option<&str>) -> String {
    match url {
        None => "—".into(),
        Some(u) => {
            let p = u.strip_prefix("file://").unwrap_or(u);
            PathTail(p).to_string()
        }
    }
}

struct PathTail<'a>(&'a str);

impl std::fmt::Display for PathTail<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self.0.rsplit('/').next().unwrap_or(self.0);
        if name.len() > 28 {
            write!(f, "…{}", &name[name.len() - 24..])
        } else {
            write!(f, "{name}")
        }
    }
}

fn page(id: &'static str, label: &'static str, fields: Vec<LiveField>) -> Page {
    Page {
        id,
        label,
        store: id,
        parent: None,
        fields,
    }
}

fn hosted(
    id: &'static str,
    label: &'static str,
    store: &'static str,
    fields: Vec<LiveField>,
) -> Page {
    Page {
        id,
        label,
        store,
        parent: Some("general"),
        fields,
    }
}

fn sidebar_indices(pages: &[Page]) -> Vec<usize> {
    pages
        .iter()
        .enumerate()
        .filter(|(_, page)| page.parent.is_none() && sidebar::shown(page.id))
        .map(|(index, _)| index)
        .collect()
}

fn current_page(state: &State) -> &Page {
    match state.child {
        Some(index) => &state.pages[index],
        None => &state.pages[state.nav],
    }
}

fn current_page_mut(state: &mut State) -> &mut Page {
    match state.child {
        Some(index) => &mut state.pages[index],
        None => &mut state.pages[state.nav],
    }
}

fn enter_section(state: &mut State, id: &str) -> bool {
    let Some(index) = state.pages.iter().position(|page| page.id == id) else {
        return false;
    };
    if state.pages[index].parent.is_some() {
        if let Some(parent) = state.pages[index].parent {
            if let Some(nav) = state.pages.iter().position(|page| page.id == parent) {
                state.nav = nav;
            }
        }
        state.child = Some(index);
    } else {
        state.nav = index;
        state.child = None;
    }
    state.field = 0;
    true
}

fn live(key: impl Into<String>, value: &str, kind: Kind) -> LiveField {
    LiveField {
        key: key.into(),
        value: value.into(),
        kind,
        revealed: false,
        label: String::new(),
        group: String::new(),
        hint: String::new(),
        photo: String::new(),
    }
}

fn row(
    group: &str,
    label: &str,
    key: impl Into<String>,
    value: &str,
    kind: Kind,
    hint: &str,
) -> LiveField {
    LiveField {
        key: key.into(),
        value: value.into(),
        kind,
        revealed: false,
        label: label.into(),
        group: group.into(),
        hint: hint.into(),
        photo: String::new(),
    }
}

fn field_writable(field: &LiveField, meta: Option<&catalog::CatalogItem>) -> bool {
    if matches!(field.kind, Kind::Enter) {
        return true;
    }
    meta.map(|item| item.access == Access::Set)
        .unwrap_or(!matches!(field.kind, Kind::Fixed | Kind::Enter))
}

fn picker_mode(key: &str, opts: &[&str]) -> &'static str {
    if key.starts_with("hot-corner")
        || key.starts_with("grant:")
        || opts.len() > 4
        || matches!(
            key,
            "title-bar-double-click"
                | "minimize-effect"
                | "click-wallpaper"
                | "stage-manager-windows"
                | "dim-widgets"
                | "prefer-tabs"
                | "secondary-click"
                | "look-up"
                | "globe"
                | "dictation-shortcut"
                | "alert-sound"
                | "accent"
                | "highlight"
                | "start-screen-saver"
                | "display-off-on-battery"
                | "display-off-on-power-adapter"
                | "require-password"
                | "hide-menu-bar"
                | "night-shift"
                | "listen-for"
                | "siri-responses"
                | "login-window"
                | "content-visibility"
                | "sort-order"
                | "default-browser"
                | "resolution"
                | "zoom"
                | "cursor-size"
                | "gatekeeper-source"
        )
    {
        "menu"
    } else {
        "chips"
    }
}

fn wrap(index: usize, len: usize, delta: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let n = len as i32;
    (((index as i32 + delta) % n) + n) as usize % len
}

fn nudge(field: &mut LiveField, delta: i32) {
    match field.kind {
        Kind::Fixed | Kind::Text | Kind::Action | Kind::File(_) | Kind::Enter => {}
        Kind::Toggle => {
            field.value = if field.value == "on" { "off" } else { "on" }.into();
        }
        Kind::Cycle(opts) => {
            let i = opts.iter().position(|o| *o == field.value).unwrap_or(0);
            field.value = opts[wrap(i, opts.len(), delta)].into();
        }
        Kind::Slider => {
            let current = slider_level(&field.value);
            let next = (current + delta as f32 * 0.05).clamp(0.0, 1.0);
            field.value = format!("{}", (next * 100.0).round() as i32);
        }
    }
}

fn slider_level(value: &str) -> f32 {
    match value {
        "dim" => 0.25,
        "medium" => 0.55,
        "bright" => 0.85,
        // Numeric Kind::Slider values use the public 0…100 percent contract.
        raw => match raw.parse::<f32>() {
            Ok(number) if number.is_finite() => (number / 100.0).clamp(0.0, 1.0),
            Err(_) => 0.55,
            Ok(_) => 0.55,
        },
    }
}

#[cfg(test)]
mod slider_percent_tests {
    use super::slider_level;

    #[test]
    fn slider_level_reads_numeric_values_as_percentages() {
        for (input, expected) in [("0", 0.0), ("1", 0.01), ("50", 0.5), ("100", 1.0)] {
            assert!((slider_level(input) - expected).abs() < f32::EPSILON, "{input}");
        }
    }
}

fn enroll_window_is_key() -> bool {
    unsafe {
        let cls = |name: &CStr| objc_getClass(name.as_ptr());
        let sel = |name: &CStr| sel_registerName(name.as_ptr());
        let app = {
            let send: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
                std::mem::transmute(objc_msgSend as *const ());
            send(cls(c"NSApplication"), sel(c"sharedApplication"))
        };
        if app.is_null() {
            return true;
        }
        let send: unsafe extern "C" fn(ObjcId, Sel) -> u8 =
            std::mem::transmute(objc_msgSend as *const ());
        send(app, sel(c"isActive")) != 0
    }
}

fn file_prompt(key: &str) -> &'static str {
    match key {
        "desktop" => "Choose desktop wallpaper",
        "idle" => "Choose lock / idle image",
        "import-photo" => "Add photo to Wallpaper",
        "unblock" => "Choose a quarantined file to Open Anyway",
        "install" => "Choose a configuration profile",
        key if key.starts_with("add:") => "Choose an application",
        _ => "Choose a file",
    }
}

fn choose_file(prompt: &str, filter: FileFilter) -> Option<String> {
    let types: &[&str] = match filter {
        FileFilter::Image => &["public.image"],
        FileFilter::App => &[
            "com.apple.application-bundle",
            "com.apple.application",
            "public.unix-executable",
            "app",
        ],
        FileFilter::Profile => &["com.apple.mobileconfig", "public.xml", "mobileconfig"],
        FileFilter::Any => &[],
    };
    ns_open_panel(prompt, types)
}

type ObjcId = *mut c_void;
type Sel = *mut c_void;

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> ObjcId;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> ObjcId;
    fn objc_autoreleasePoolPop(pool: ObjcId);
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

fn ns_open_panel(prompt: &str, types: &[&str]) -> Option<String> {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let out = ns_open_panel_in_pool(prompt, types);
        objc_autoreleasePoolPop(pool);
        out
    }
}

fn ns_open_panel_in_pool(prompt: &str, types: &[&str]) -> Option<String> {
    unsafe {
        let cls = |name: &CStr| objc_getClass(name.as_ptr());
        let sel = |name: &CStr| sel_registerName(name.as_ptr());
        let msg0 = |obj: ObjcId, name: &CStr| -> ObjcId {
            let send: unsafe extern "C" fn(ObjcId, Sel) -> ObjcId =
                std::mem::transmute(objc_msgSend as *const ());
            send(obj, sel(name))
        };
        let msg1 = |obj: ObjcId, name: &CStr, arg: ObjcId| -> ObjcId {
            let send: unsafe extern "C" fn(ObjcId, Sel, ObjcId) -> ObjcId =
                std::mem::transmute(objc_msgSend as *const ());
            send(obj, sel(name), arg)
        };
        let msg_bool = |obj: ObjcId, name: &CStr, arg: u8| {
            let send: unsafe extern "C" fn(ObjcId, Sel, u8) =
                std::mem::transmute(objc_msgSend as *const ());
            send(obj, sel(name), arg);
        };
        let nsstring = |text: &str| -> Option<ObjcId> {
            let c = CString::new(text).ok()?;
            let send: unsafe extern "C" fn(ObjcId, Sel, *const c_char) -> ObjcId =
                std::mem::transmute(objc_msgSend as *const ());
            let s = send(cls(c"NSString"), sel(c"stringWithUTF8String:"), c.as_ptr());
            (!s.is_null()).then_some(s)
        };

        let _app = msg0(cls(c"NSApplication"), c"sharedApplication");
        let panel = msg0(cls(c"NSOpenPanel"), c"openPanel");
        if panel.is_null() {
            return None;
        }
        msg_bool(panel, c"setCanChooseFiles:", 1);
        msg_bool(panel, c"setCanChooseDirectories:", 0);
        msg_bool(panel, c"setAllowsMultipleSelection:", 0);
        if let Some(message) = nsstring(prompt) {
            let _ = msg1(panel, c"setMessage:", message);
        }
        if !types.is_empty() {
            let arr = msg0(cls(c"NSMutableArray"), c"array");
            if !arr.is_null() {
                for item in types {
                    if let Some(s) = nsstring(item) {
                        let send: unsafe extern "C" fn(ObjcId, Sel, ObjcId) =
                            std::mem::transmute(objc_msgSend as *const ());
                        send(arr, sel(c"addObject:"), s);
                    }
                }
                let _ = msg1(panel, c"setAllowedFileTypes:", arr);
            }
        }
        let run: unsafe extern "C" fn(ObjcId, Sel) -> isize =
            std::mem::transmute(objc_msgSend as *const ());
        if run(panel, sel(c"runModal")) != 1 {
            return None;
        }
        let urls = msg0(panel, c"URLs");
        if urls.is_null() {
            return None;
        }
        let at: unsafe extern "C" fn(ObjcId, Sel, usize) -> ObjcId =
            std::mem::transmute(objc_msgSend as *const ());
        let url = at(urls, sel(c"objectAtIndex:"), 0);
        if url.is_null() {
            return None;
        }
        let path = msg0(url, c"path");
        if path.is_null() {
            return None;
        }
        let utf8: unsafe extern "C" fn(ObjcId, Sel) -> *const c_char =
            std::mem::transmute(objc_msgSend as *const ());
        let ptr = utf8(path, sel(c"UTF8String"));
        if ptr.is_null() {
            return None;
        }
        let text = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        (!text.is_empty()).then_some(text)
    }
}

fn apply(page_id: &str, field: &LiveField) {
    if !field_writable(field, catalog::find(page_id, &field.key)) {
        return;
    }
    let result = if page_id == "touch-id" && field.key == "enroll" && field.value == "run" {
        touch_id::start_graphical_enroll::<SlintEnrollHost>("")
    } else {
        catalog::apply(page_id, &field.key, &field.value)
    };
    if let Err(e) = result {
        if matches!(field.key.as_str(), "auth" | "new-password" | "verify" | "add-password")
            || field.value == "run"
        {
            eprintln!("{} {} -> {e}", page_id, field.key);
        } else {
            eprintln!("{} {} -> {}: {e}", page_id, field.key, field.value);
        }
    }
}

fn presence_status(id: &str) -> Option<system_settings_core::Result<account_panes::Presence>> {
    Some(match id {
        "follow-up" => account_panes::follow_up(),
        "class-progress" => account_panes::class_progress(),
        "classroom" => account_panes::classroom(),
        "internet-accounts" => account_panes::internet_accounts(),
        "game-center" => account_panes::game_center(),
        "wallet" => account_panes::wallet(),
        "headphones" => account_panes::headphones(),
        "game-controllers" => account_panes::game_controllers(),
        "cds-dvds" => account_panes::cds_dvds(),
        "home" => account_panes::home(),
        "coverage" => account_panes::coverage(),
        "transfer-reset" => account_panes::transfer_reset(),
        _ => return None,
    })
}

fn page_fields(id: &str, print: &str, user: &str, device: &str, member: &str) -> Option<Vec<LiveField>> {
    if let Some(status) = presence_status(id) {
        return Some(presence_fields(status));
    }
    Some(match id {
        "appearance" => appearance_fields(),
        "privacy" => privacy_fields(),
        id if id.starts_with("privacy-") => privacy_subpage_fields(id).unwrap_or_default(),
        "about" => about_fields(),
        "general" => general_hub(),
        "trackpad" => trackpad_fields(),
        "accessibility" => accessibility_fields(),
        "sound" => sound_fields(),
        "sound-output" => sound_output_fields(),
        "sound-input" => sound_input_fields(),
        "screen-time" => screen_time_fields(),
        "screen-time-activity" => screen_time_activity_fields(),
        "screen-time-distance" => screen_time_distance_fields(),
        "screen-time-communication" => screen_time_communication_fields(),
        "screen-time-safety" => screen_time_safety_fields(),
        "screen-time-privacy" => screen_time_privacy_fields(),
        "screen-time-limits" => screen_time_limits_fields(),
        "screen-time-downtime" => screen_time_downtime_fields(),
        "screen-time-allowed" => screen_time_allowed_fields(),
        "touch-id" => touch_id_fields(),
        "touch-id-password" => touch_id_password_fields(),
        "touch-id-print" => touch_id_print_fields(print),
        "touch-id-enroll" => touch_id_enroll_fields(),
        "users-groups" => users_fields(),
        "users-groups-user" => users_user_fields(user),
        "users-groups-add" => users_add_fields(),
        "users-groups-picture" => users_picture_fields(user),
        "printers" => printer_fields(),
        "apple-account" => apple_account_hub_fields(),
        "icloud" | "apple-account-icloud" => icloud_fields(),
        "apple-account-personal" => apple_account_personal_fields(),
        "apple-account-security" => apple_account_security_fields(),
        "apple-account-payment" => apple_account_payment_fields(),
        "apple-account-family" | "family" => apple_account_family_fields(id),
        "apple-account-family-member" | "family-member" => {
            apple_account_family_member_fields(member)
        }
        "apple-account-family-recommended" | "family-recommended" => {
            apple_account_family_recommended_fields()
        }
        "apple-account-family-subscriptions" | "family-subscriptions" => {
            apple_account_family_subscriptions_fields()
        }
        "apple-account-family-purchase-sharing" | "family-purchase-sharing" => {
            apple_account_family_purchase_sharing_fields()
        }
        "apple-account-family-location-sharing" | "family-location-sharing" => {
            apple_account_family_location_sharing_fields()
        }
        "apple-account-media" => apple_account_media_fields(),
        "apple-account-siwa" => apple_account_siwa_fields(),
        "apple-account-ckv" => apple_account_ckv_fields(),
        "apple-account-device" => apple_account_device_fields(device),
        "wallpaper" => wallpaper_fields(),
        "battery" => battery_fields(),
        "battery-options" => battery_options_fields(),
        "keyboard" => keyboard_fields(),
        "keyboard-text-input" => keyboard_text_input_fields(),
        "keyboard-input-sources" => keyboard_input_sources_fields(),
        "keyboard-shortcuts" => keyboard_shortcuts_fields(),
        "wifi" => wifi_fields(),
        "wifi-details" => wifi_details_fields(),
        "wifi-advanced" => wifi_advanced_fields(),
        "bluetooth" => bluetooth_fields(),
        "bluetooth-advanced" => bluetooth_advanced_fields(),
        "network" => network_fields(),
        "vpn" => vpn_fields(),
        "siri" => siri_fields(),
        "desktop-dock" => dock_fields(),
        "displays" => display_fields(),
        "menu-bar" => menu_bar_fields(),
        "spotlight" => spotlight_fields(),
        "notifications" => notification_fields(),
        "focus" => focus_fields(),
        "lock-screen" => lock_screen_fields(),
        "mouse" => mouse_fields(),
        "software-update" => software_update_fields(),
        "storage" => storage_fields(),
        "passwords" => passwords_fields(),
        "airdrop-handoff" => airdrop_fields(),
        "date-time" => date_time_fields(),
        "language-region" => language_fields(),
        "login-items" => login_item_fields(),
        "sharing" => sharing_fields(),
        "startup-disk" => startup_disk_fields(),
        "time-machine" => time_machine_fields(),
        "profiles" => profiles_fields(),
        _ => return None,
    })
}

fn schedule_enroll_refresh(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let w = ui.as_weak();
    let s = state.clone();
    Timer::single_shot(std::time::Duration::from_millis(200), move || {
        if let Some(ui) = w.upgrade() {
            let on_wizard = {
                let st = s.borrow();
                current_page(&st).id == "touch-id-enroll"
            };
            let running = touch_id::enroll_in_progress();
            let phase = touch_id::enroll_progress().phase;
            let key = enroll_window_is_key();
            if on_wizard {
                ui.set_enroll_window_key(key);
                if matches!(phase.as_str(), "place" | "edges") && !key {
                    SlintEnrollHost::report_unfocused();
                }
            }
            if on_wizard {
                let mut st = s.borrow_mut();
                refresh(&mut st);
                paint(&ui, &st);
            } else if !running {
                return;
            }
            if running || matches!(phase.as_str(), "place" | "edges") {
                schedule_enroll_refresh(&ui, &s);
            }
        }
    });
}

fn schedule_wifi_fill(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    if wifi::cached_scan().is_some() {
        return;
    }
    let w = ui.as_weak();
    let s = state.clone();
    Timer::single_shot(std::time::Duration::from_millis(750), move || {
        if let Some(ui) = w.upgrade() {
            let mut st = s.borrow_mut();
            if current_page(&st).id != "wifi" {
                return;
            }
            refresh(&mut st);
            paint(&ui, &st);
        }
    });
}

fn refresh(st: &mut State) {
    // Re-read only the current page. Full seed() used to shell out every pane
    // at launch (Wi-Fi scan, sfltool, helpers) and could freeze Slint.
    let id = current_page(st).id;
    let print = st.touch_id_print.clone();
    let user = st.users_groups_user.clone();
    let device = st.apple_account_device.clone();
    let member = st.apple_account_member.clone();
    if let Some(fields) = page_fields(id, &print, &user, &device, &member) {
        current_page_mut(st).fields = fields;
    }
    let n = current_page(st).fields.len();
    st.field = if n == 0 { 0 } else { st.field.min(n - 1) };
}

fn empty_options() -> ModelRc<SharedString> {
    thread_local! {
        static EMPTY: ModelRc<SharedString> =
            ModelRc::new(VecModel::from(Vec::<SharedString>::new()));
    }
    EMPTY.with(Clone::clone)
}

fn cycle_options(opts: &'static [&'static str]) -> ModelRc<SharedString> {
    thread_local! {
        static CACHE: RefCell<HashMap<usize, ModelRc<SharedString>>> =
            RefCell::new(HashMap::new());
    }
    let key = opts.as_ptr() as usize;
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                ModelRc::new(VecModel::from(
                    opts.iter().map(|token| s(token)).collect::<Vec<_>>(),
                ))
            })
            .clone()
    })
}

fn paint(ui: &AppWindow, state: &State) {
    let sidebar = &state.sidebar;
    let picture = apple_account::picture_path();
    let account_photo = picture
        .as_ref()
        .map(|path| load_cached_image(&path.to_string_lossy()))
        .unwrap_or_default();
    let family_photos = apple_account::get()
        .ok()
        .map(|status| {
            status
                .members
                .into_iter()
                .filter(|member| !member.picture.is_empty())
                .take(3)
                .map(|member| load_cached_image(&member.picture))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let nav = sidebar
        .iter()
        .enumerate()
        .map(|(i, &index)| {
            let page = &state.pages[index];
            let group = sidebar::group(page.id);
            let prev = i
                .checked_sub(1)
                .and_then(|j| sidebar.get(j))
                .and_then(|p| sidebar::group(state.pages[*p].id));
            let (show_photo, photos) = match page.id {
                "apple-account" => (
                    picture.is_some(),
                    vec![account_photo.clone()],
                ),
                "family" => (!family_photos.is_empty(), family_photos.clone()),
                _ => (false, Vec::new()),
            };
            NavItem {
                id: s(page.id),
                label: s(page.label),
                show_group: i > 0 && group != prev,
                show_photo,
                photo: photos.first().cloned().unwrap_or_default(),
                photo_b: photos.get(1).cloned().unwrap_or_default(),
                photo_c: photos.get(2).cloned().unwrap_or_default(),
                photo_count: photos.len() as i32,
            }
        })
        .collect::<Vec<_>>();
    ui.set_nav(ModelRc::new(VecModel::from(nav)));
    let page = current_page(state);
    let mut last_group = String::new();
    let mut fields = Vec::with_capacity(page.fields.len());
    for f in &page.fields {
        let meta = catalog::find(page.store, &f.key);
        let group = if !f.group.is_empty() {
            f.group.as_str()
        } else {
            meta.map(|item| item.subsection).unwrap_or("")
        };
        let display = if !f.label.is_empty() {
            f.label.as_str()
        } else {
            meta.map(|item| item.label).unwrap_or(f.key.as_str())
        };
        let writable = field_writable(f, meta);
        let sensitive = meta.map(|item| item.sensitive).unwrap_or(f.key == "serial");
        let show_group = group != last_group && !group.is_empty();
        if !group.is_empty() {
            last_group = group.to_string();
        }
        let shown = if sensitive && !f.revealed {
            catalog::mask_secret(&f.value)
        } else {
            f.value.as_str()
        };
        let (picker, options) = match f.kind {
            Kind::Cycle(opts) => (s(picker_mode(&f.key, opts)), cycle_options(opts)),
            Kind::Slider => (s("slider"), empty_options()),
            _ => (s(""), empty_options()),
        };
        fields.push(Field {
            key: s(display),
            value: s(shown),
            group: s(group),
            hint: s(if show_group { f.hint.as_str() } else { "" }),
            writable,
            sensitive,
            revealed: f.revealed,
            editable: matches!(f.kind, Kind::Text),
            show_group,
            picker,
            options,
            level: slider_level(shown),
            show_photo: !f.photo.is_empty(),
            photo: if f.photo.is_empty() {
                slint::Image::default()
            } else {
                load_cached_image(&f.photo)
            },
        });
    }

    let nav_index = sidebar
        .iter()
        .position(|&index| index == state.nav)
        .unwrap_or(0);
    let parent_title = state
        .child
        .and_then(|_| current_page(state).parent)
        .and_then(|id| state.pages.iter().find(|page| page.id == id))
        .map(|page| page.label)
        .unwrap_or("");

    ui.set_slide_field(-1);
    ui.set_fields(ModelRc::new(VecModel::from(fields)));
    ui.set_selected_id(s(page.id));
    ui.set_page_title(s(page.label));
    ui.set_parent_title(s(parent_title));
    ui.set_nested(state.child.is_some());
    ui.set_nav_index(nav_index as i32);
    ui.set_field_index(state.field as i32);
    paint_wallpaper(ui, page.id);
    paint_account_photo(ui, page.id);
    paint_battery(ui, page.id);
    paint_storage(ui, page.id);
    paint_enroll(ui, page.id, &state.touch_id_delete);
    let (demo_key, demo_value) = page
        .fields
        .get(state.field)
        .map(|f| (f.key.as_str(), f.value.as_str()))
        .unwrap_or(("", ""));
    paint_trackpad(ui, page.id, demo_key, demo_value);
}

fn paint_enroll(ui: &AppWindow, page_id: &str, pending_delete: &str) {
    let enroll = page_id == "touch-id-enroll";
    let delete_auth = !pending_delete.is_empty();
    let show = enroll || delete_auth;
    if !show && !ui.get_show_enroll() {
        return;
    }
    ui.set_show_enroll(show);
    if !show {
        ui.set_enroll_percent(0);
        ui.set_enroll_phase(s(""));
        ui.set_enroll_prompt(s(""));
        ui.set_enroll_detail(s(""));
        ui.set_enroll_password(s(""));
        ui.set_enroll_name(s(""));
        return;
    }
    if delete_auth && !enroll {
        ui.set_enroll_window_key(enroll_window_is_key());
        ui.set_enroll_percent(0);
        ui.set_enroll_phase(s("auth"));
        ui.set_enroll_user(s(&touch_id::login_short_name()));
        ui.set_enroll_prompt(s(&touch_id::delete_password_prompt()));
        ui.set_enroll_detail(s(""));
        ui.set_enroll_name(s(""));
        return;
    }
    ui.set_enroll_window_key(enroll_window_is_key());
    let progress = touch_id::enroll_progress();
    let phase = if progress.phase.is_empty() {
        "auth"
    } else {
        progress.phase.as_str()
    };
    ui.set_enroll_percent(progress.percent);
    ui.set_enroll_phase(s(phase));
    ui.set_enroll_user(s(&touch_id::login_short_name()));
    ui.set_enroll_prompt(s(if progress.prompt.is_empty() {
        "Enter the password for this user to add a fingerprint."
    } else {
        &progress.prompt
    }));
    ui.set_enroll_detail(s(&progress.detail));
    if phase == "name" && ui.get_enroll_name().is_empty() {
        let name = if progress.name.is_empty() {
            touch_id::next_fingerprint_name(
                &touch_id::get().map(|s| s.fingerprints).unwrap_or_default(),
            )
        } else {
            progress.name
        };
        ui.set_enroll_name(s(&name));
    }
}

fn paint_battery(ui: &AppWindow, page_id: &str) {
    let show = page_id == "battery";
    if !show && !ui.get_show_battery() {
        return;
    }
    ui.set_show_battery(show);
    if !show {
        ui.set_battery_level_bars(ModelRc::new(VecModel::from(Vec::<BatteryBar>::new())));
        ui.set_screen_on_bars(ModelRc::new(VecModel::from(Vec::<BatteryBar>::new())));
        ui.set_battery_status_line(s(""));
        ui.set_battery_axis(s(""));
        return;
    }
    let status = battery::get().ok();
    let history = battery::usage_history().unwrap_or(battery::UsageHistory {
        period: battery::usage_period(),
        last_charged_to: None,
        last_charged_line: String::new(),
        last_charged_when: String::new(),
        battery_level: Vec::new(),
        screen_on: Vec::new(),
        screen_on_max: 60,
        axis: String::new(),
    });
    let percent = status
        .as_ref()
        .and_then(|battery| battery.percent)
        .map(|n| format!("Battery Level: {n}%"))
        .unwrap_or_else(|| history.last_charged_line.clone());
    ui.set_battery_status_line(s(&percent));
    ui.set_battery_axis(s(&history.axis));
    let top = if history.period == "last-10-days" {
        let hours = (history.screen_on_max + 59) / 60;
        format!("{hours}h")
    } else {
        "60m".into()
    };
    ui.set_screen_on_top(s(&top));
    ui.set_screen_on_max(history.screen_on_max as i32);
    let levels: Vec<BatteryBar> = history
        .battery_level
        .iter()
        .map(|bar| BatteryBar {
            value: i32::from(bar.value),
            charging: bar.charging,
        })
        .collect();
    let screen: Vec<BatteryBar> = history
        .screen_on
        .iter()
        .map(|bar| {
            let value = if history.screen_on_max == 0 {
                0
            } else {
                ((bar.minutes * 100) / history.screen_on_max).min(100) as i32
            };
            BatteryBar {
                value,
                charging: false,
            }
        })
        .collect();
    ui.set_battery_level_bars(ModelRc::new(VecModel::from(levels)));
    ui.set_screen_on_bars(ModelRc::new(VecModel::from(screen)));
}

fn storage_hex_color(hex: &str) -> slint::Color {
    let hex = hex.trim_start_matches('#');
    u32::from_str_radix(hex, 16)
        .map(|v| {
            slint::Color::from_rgb_u8((v >> 16) as u8, ((v >> 8) & 0xff) as u8, (v & 0xff) as u8)
        })
        .unwrap_or(slint::Color::from_rgb_u8(0x6a, 0x67, 0x5c))
}

fn paint_storage(ui: &AppWindow, page_id: &str) {
    let show = page_id == "storage";
    if !show && !ui.get_show_storage() {
        return;
    }
    ui.set_show_storage(show);
    if !show {
        ui.set_storage_volume_name(SharedString::from(""));
        ui.set_storage_usage_line(SharedString::from(""));
        ui.set_storage_bar_segments(ModelRc::new(VecModel::from(Vec::<StorageBarSegment>::new())));
        ui.set_storage_recommendations(ModelRc::new(VecModel::from(
            Vec::<StorageRecommendationRow>::new(),
        )));
        ui.set_storage_categories(ModelRc::new(VecModel::from(Vec::<StorageCategoryRow>::new())));
        return;
    }
    let status = storage::get().ok();
    let Some(status) = status else {
        ui.set_storage_volume_name(s("Macintosh HD"));
        ui.set_storage_usage_line(s("—"));
        return;
    };
  if status.categories_pending {
        storage::prefetch_categories();
    }
    ui.set_storage_volume_name(s(&status.volume_name));
    ui.set_storage_usage_line(s(&status.usage_line));
    let segments: Vec<StorageBarSegment> = status
        .bar_segments
        .iter()
        .map(|seg| StorageBarSegment {
            label: s(&seg.label),
            share: seg.share as f32,
            tint: storage_hex_color(seg.tint),
        })
        .collect();
    ui.set_storage_bar_segments(ModelRc::new(VecModel::from(segments)));
    let recs: Vec<StorageRecommendationRow> = status
        .recommendations
        .iter()
        .map(|rec| {
            let on = rec.state == "on";
            let enabled = rec.state == "run" || rec.state == "off";
            StorageRecommendationRow {
                id: s(rec.id),
                title: s(rec.title),
                detail: s(rec.detail),
                action: s(&rec.action),
                enabled,
                on,
            }
        })
        .collect();
    ui.set_storage_recommendations(ModelRc::new(VecModel::from(recs)));
    let cats: Vec<StorageCategoryRow> = status
        .categories
        .iter()
        .map(|cat| StorageCategoryRow {
            id: s(&cat.id),
            label: s(&cat.label),
            size: s(&cat.size),
            separator_after: cat.separator_after,
        })
        .collect();
    ui.set_storage_categories(ModelRc::new(VecModel::from(cats)));
}

fn schedule_storage_refresh(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let w = ui.as_weak();
    let s = state.clone();
    Timer::single_shot(std::time::Duration::from_millis(800), move || {
        if let Some(ui) = w.upgrade() {
            let on_storage = {
                let st = s.borrow();
                current_page(&st).id == "storage"
            };
            if !on_storage {
                return;
            }
            storage::prefetch_categories();
            let mut st = s.borrow_mut();
            refresh(&mut st);
            paint(&ui, &st);
            let pending = storage::categories_scan_active()
                || storage::get().ok().is_some_and(|st| st.categories_pending);
            if pending {
                schedule_storage_refresh(&ui, &s);
            }
        }
    });
}

#[derive(Default)]
struct TrackpadDemoState {
    chapter: String,
    frames: Vec<String>,
    index: usize,
}

thread_local! {
    static WALLPAPER_IMAGES: RefCell<HashMap<String, slint::Image>> = RefCell::new(HashMap::new());
    static TRACKPAD_TIMER: RefCell<Option<slint::Timer>> = RefCell::new(None);
    static TRACKPAD_DEMO: RefCell<TrackpadDemoState> = RefCell::new(TrackpadDemoState::default());
}

fn paint_trackpad(ui: &AppWindow, page_id: &str, key: &str, value: &str) {
    let show = page_id == "trackpad";
    if !show && !ui.get_show_trackpad() {
        return;
    }
    ui.set_show_trackpad(show);
    if !show {
        TRACKPAD_TIMER.with(|slot| {
            if let Some(timer) = slot.borrow().as_ref() {
                timer.stop();
            }
        });
        return;
    }
    let demo = trackpad::demo_for(key, value);
    let chapter = demo.as_ref().map(|d| d.chapter.clone()).unwrap_or_default();
    let frames: Vec<String> = demo
        .map(|d| {
            d.frames
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if let Some(first) = frames.first() {
        ui.set_trackpad_demo(load_cached_image(first));
    }
    TRACKPAD_DEMO.with(|st| {
        let mut st = st.borrow_mut();
        if st.chapter != chapter {
            st.chapter = chapter;
            st.frames = frames;
            st.index = 0;
        } else if st.frames.is_empty() {
            st.frames = frames;
        }
    });
    let weak = ui.as_weak();
    TRACKPAD_TIMER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let timer = slot.get_or_insert_with(slint::Timer::default);
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(140),
            move || {
                let path = TRACKPAD_DEMO.with(|st| {
                    let mut st = st.borrow_mut();
                    if st.frames.is_empty() {
                        return None;
                    }
                    st.index = (st.index + 1) % st.frames.len();
                    Some(st.frames[st.index].clone())
                });
                if let (Some(path), Some(ui)) = (path, weak.upgrade()) {
                    ui.set_trackpad_demo(load_cached_image(&path));
                }
            },
        );
    });
}

fn load_cached_image(path: &str) -> slint::Image {
    WALLPAPER_IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(img) = cache.get(path) {
            return img.clone();
        }
        let img = load_image_file(std::path::Path::new(path));
        cache.insert(path.to_string(), img.clone());
        img
    })
}

fn load_image_file(path: &std::path::Path) -> slint::Image {
    let named = path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp"
        )
    });
    if named {
        if let Ok(img) = slint::Image::load_from_path(path) {
            if img.size().width > 0 {
                return img;
            }
        }
    }
    let Ok(bytes) = std::fs::read(path) else {
        return slint::Image::default();
    };
    let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        "jpg"
    } else {
        return slint::Image::default();
    };
    let dest = std::env::temp_dir().join(format!(
        "ss2-img-{}-{}.{}",
        std::process::id(),
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("photo")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>(),
        ext
    ));
    if std::fs::write(&dest, bytes).is_err() {
        return slint::Image::default();
    }
    slint::Image::load_from_path(&dest).unwrap_or_default()
}

fn retain_cached_images(keep: &[String]) {
    WALLPAPER_IMAGES.with(|cache| {
        cache
            .borrow_mut()
            .retain(|path, _| keep.iter().any(|k| k == path));
    });
}

fn paint_account_photo(ui: &AppWindow, page_id: &str) {
    let show = matches!(page_id, "apple-account" | "apple-account-personal");
    ui.set_show_account_photo(show);
    if !show {
        return;
    }
    let path = apple_account::get()
        .ok()
        .map(|s| s.picture)
        .filter(|p| !p.is_empty());
    if let Some(path) = path {
        ui.set_account_photo(load_cached_image(&path));
    } else {
        ui.set_account_photo(slint::Image::default());
    }
}

fn paint_wallpaper(ui: &AppWindow, page_id: &str) {
    let show = page_id == "wallpaper";
    if !show && !ui.get_show_wallpaper() {
        return;
    }
    ui.set_show_wallpaper(show);
    if !show {
        WALLPAPER_IMAGES.with(|cache| cache.borrow_mut().clear());
        ui.set_wallpaper_tiles(ModelRc::new(VecModel::from(Vec::<WallpaperTile>::new())));
        return;
    }
    let status = wallpaper::status().ok();
    let selected = status
        .as_ref()
        .map(|w| w.selection.clone())
        .unwrap_or_default();
    let mut keep = Vec::new();
    if let Some(path) = status.as_ref().and_then(|w| w.preview.as_deref()) {
        keep.push(path.to_string());
        ui.set_wallpaper_preview(load_cached_image(path));
    }
    let mut tiles = Vec::new();
    if let Ok(sections) = wallpaper::gallery() {
        for section in sections {
            let mut first = true;
            for item in section.items {
                keep.push(item.preview_path.clone());
                let preview = load_cached_image(&item.preview_path);
                tiles.push(WallpaperTile {
                    id: s(&item.id),
                    label: s(&item.label),
                    section: s(if first { section.label.as_str() } else { "" }),
                    preview,
                    selected: item.id == selected,
                    downloaded: item.downloaded,
                });
                first = false;
            }
        }
    }
    retain_cached_images(&keep);
    ui.set_wallpaper_tiles(ModelRc::new(VecModel::from(tiles)));
    let prog = wallpaper::selection_progress();
    if prog.active {
        ui.set_wallpaper_download_id(s(&prog.id));
        ui.set_wallpaper_download_percent(i32::from(prog.percent));
        ui.set_wallpaper_download_phase(s(&prog.phase));
        ui.set_wallpaper_download_detail(s(&prog.detail));
    } else if prog.phase == "error" && !prog.detail.is_empty() {
        ui.set_wallpaper_download_id(s(&prog.id));
        ui.set_wallpaper_download_percent(-1);
        ui.set_wallpaper_download_phase(s("error"));
        ui.set_wallpaper_download_detail(s(&prog.detail));
    } else {
        ui.set_wallpaper_download_id(SharedString::from(""));
        ui.set_wallpaper_download_percent(-1);
        ui.set_wallpaper_download_phase(SharedString::from(""));
        ui.set_wallpaper_download_detail(SharedString::from(""));
    }
}

fn schedule_wallpaper_refresh(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let w = ui.as_weak();
    let s = state.clone();
    Timer::single_shot(std::time::Duration::from_millis(120), move || {
        if let Some(ui) = w.upgrade() {
            let on_wallpaper = {
                let st = s.borrow();
                current_page(&st).id == "wallpaper"
            };
            let busy = wallpaper::selection_in_progress();
            if on_wallpaper || busy {
                let mut st = s.borrow_mut();
                if on_wallpaper {
                    refresh(&mut st);
                }
                paint(&ui, &st);
            }
            if busy {
                schedule_wallpaper_refresh(&ui, &s);
            }
        }
    });
}

fn open_page_from_args(pages: &[Page]) -> (usize, Option<usize>, Option<privacy::PrivacyRoute>) {
    let mut requested = None;
    let mut route = None;
    for arg in std::env::args().skip(1) {
        if let Some((_, page)) = arg.split_once("--page=") {
            requested = Some(page.to_owned());
            continue;
        }
        if arg.contains("Privacy_")
            || arg.starts_with("ss2://")
            || arg.contains("systempreferences")
        {
            match privacy::route_url(&arg) {
                Ok(found) => {
                    eprintln!("privacy route {} → {}", arg, found.group);
                    route = Some(found);
                }
                Err(error) => eprintln!("privacy route {arg}: {error}"),
            }
            requested = Some("privacy".into());
        }
    }
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--page" {
            if let Some(page) = args.next() {
                requested = Some(page);
            }
        }
    }
    let requested = requested.and_then(|id| pages.iter().position(|page| page.id == id));
    let (nav, child) = match requested {
        Some(index) if pages[index].parent.is_some() => {
            let parent = pages[index]
                .parent
                .and_then(|id| pages.iter().position(|page| page.id == id))
                .unwrap_or(0);
            (parent, Some(index))
        }
        Some(index) => (index, None),
        None => (0, None),
    };
    (nav, child, route)
}

/// Select the group a deep link asked for once the page has loaded. A client
/// from `ss2://privacy?…&client=…` wins over the group's first row.
fn apply_route(state: &mut State) {
    let Some(route) = state.route.take() else {
        return;
    };
    if route.page != "privacy" {
        return;
    }
    if let Some(child) = privacy_child_page_id(route.anchor) {
        if let Some(nav) = state.pages.iter().position(|page| page.id == "privacy") {
            state.nav = nav;
        }
        enter_section(state, child);
    }
    let (client_row, first_row) = {
        let fields = &current_page(state).fields;
        let client_row = route.client.as_ref().and_then(|client| {
            fields
                .iter()
                .position(|field| field.key.ends_with(&format!(":{client}")))
        });
        (client_row, (!fields.is_empty()).then_some(0))
    };
    if let Some(index) = client_row.or(first_row) {
        state.field = index;
    }
}

fn privacy_child_page_id(anchor: &str) -> Option<&'static str> {
  match anchor {
    "location" => Some("privacy-location"),
    "location-system-services" => Some("privacy-location"),
    "contacts" => Some("privacy-contacts"),
    "calendars" => Some("privacy-calendars"),
    "reminders" => Some("privacy-reminders"),
    "photos" => Some("privacy-photos"),
    "bluetooth" => Some("privacy-bluetooth"),
    "local-network" => Some("privacy-local-network"),
    "microphone" => Some("privacy-microphone"),
    "camera" => Some("privacy-camera"),
    "motion-fitness" => Some("privacy-motion-fitness"),
    "home" => Some("privacy-home"),
    "speech-recognition" => Some("privacy-speech-recognition"),
    "media" => Some("privacy-media"),
    "files-folders" => Some("privacy-files-folders"),
    "full-disk-access" => Some("privacy-full-disk-access"),
    "focus" => Some("privacy-focus"),
    "accessibility" => Some("privacy-accessibility"),
    "input-monitoring" => Some("privacy-input-monitoring"),
    "remote-desktop" => Some("privacy-remote-desktop"),
    "screen-recording" => Some("privacy-screen-recording"),
    "passkeys" => Some("privacy-passkeys"),
    "automation" => Some("privacy-automation"),
    "app-management" => Some("privacy-app-management"),
    "developer-tools" => Some("privacy-developer-tools"),
    "pasteboard" => Some("privacy-pasteboard"),
    "analytics" => Some("privacy-analytics"),
    "advertising" => Some("privacy-advertising"),
    "apple-intelligence-report" => Some("privacy-apple-intelligence-report"),
    "location-access-report" => Some("privacy-location-access-report"),
    "sensitive-content" => Some("privacy-security"),
    _ => None,
  }
}

fn main() -> Result<(), slint::PlatformError> {
    let _instance = single_instance::acquire().unwrap_or_else(|| {
        eprintln!("System Settings 2 is already running.");
        std::process::exit(1);
    });
    let pages = seed();
    let sidebar = sidebar_indices(&pages);
    let (nav, child, route) = open_page_from_args(&pages);
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State {
        pages,
        sidebar,
        nav,
        field: 0,
        child,
        route,
        touch_id_print: String::new(),
        touch_id_delete: String::new(),
        users_groups_user: String::new(),
        apple_account_device: String::new(),
        apple_account_member: String::new(),
    }));
    // First frame: sidebar only. Page stores (Wi-Fi scan, helpers, profiler)
    // load on the next tick so the window appears immediately.
    paint(&ui, &state.borrow());
    let first = state.clone();
    let first_ui = ui.as_weak();
    Timer::single_shot(std::time::Duration::from_millis(1), move || {
        if let Some(ui) = first_ui.upgrade() {
            let mut st = first.borrow_mut();
            refresh(&mut st);
            apply_route(&mut st);
            paint(&ui, &st);
            let wifi = current_page(&st).id == "wifi";
            drop(st);
            if wifi {
                schedule_wifi_fill(&ui, &first);
            }
        }
    });

    let bind = |ui: &AppWindow, state: &Rc<RefCell<State>>| {
        let s = state.clone();
        let w = ui.as_weak();
        ui.on_move_nav(move |delta| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                st.nav = {
                    let pos = st
                        .sidebar
                        .iter()
                        .position(|&index| index == st.nav)
                        .unwrap_or(0);
                    st.sidebar[wrap(pos, st.sidebar.len(), delta)]
                };
                st.child = None;
                st.touch_id_delete.clear();
                st.field = 0;
                refresh(&mut st);
                paint(&ui, &st);
                let wifi = current_page(&st).id == "wifi";
                drop(st);
                if wifi {
                    schedule_wifi_fill(&ui, &s);
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_move_field(move |delta| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let n = current_page(&st).fields.len();
                st.field = wrap(st.field, n, delta);
                ui.set_field_index(st.field as i32);
                let page = current_page(&st);
                let id = page.id;
                let (key, value) = page
                    .fields
                    .get(st.field)
                    .map(|f| (f.key.clone(), f.value.clone()))
                    .unwrap_or_default();
                paint_trackpad(&ui, id, &key, &value);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_nudge_value(move |delta| {
            if let Some(ui) = w.upgrade() {
                let (page_id, kind, key, writable) = {
                    let mut st = s.borrow_mut();
                    let n = current_page(&st).fields.len();
                    let idx = ui.get_field_index().max(0) as usize;
                    if idx < n {
                        st.field = idx;
                    }
                    let i = st.field;
                    let page = current_page(&st);
                    let page_id = page.store.to_string();
                    let field = page.fields.get(i);
                    let writable = field.is_some_and(|f| {
                        field_writable(f, catalog::find(&page_id, &f.key))
                    });
                    let kind = field.map(|f| f.kind);
                    let key = field.map(|f| f.key.clone()).unwrap_or_default();
                    (page_id, kind, key, writable)
                };
                if !writable {
                    return;
                }
                match kind {
                    Some(Kind::Enter) => {
                        let mut st = s.borrow_mut();
                        if let Some(name) = key.strip_prefix("print:") {
                            st.touch_id_print = name.to_string();
                            enter_section(&mut st, "touch-id-print");
                        } else if let Some(name) = key.strip_prefix("user:") {
                            st.users_groups_user = name.to_string();
                            enter_section(&mut st, "users-groups-user");
                        } else if let Some(name) = key.strip_prefix("device:") {
                            st.apple_account_device = name.to_string();
                            enter_section(&mut st, "apple-account-device");
                        } else if let Some(name) = key.strip_prefix("member:") {
                            st.apple_account_member = name.to_string();
                            let member_page = if current_page(&st).id == "family"
                                || current_page(&st).id.starts_with("family-")
                            {
                                "family-member"
                            } else {
                                "apple-account-family-member"
                            };
                            enter_section(&mut st, member_page);
                        } else {
                            enter_section(&mut st, &key);
                        }
                        let storage_page = current_page(&st).id == "storage";
                        refresh(&mut st);
                        paint(&ui, &st);
                        if storage_page {
                            storage::prefetch_categories();
                            schedule_storage_refresh(&ui, &s);
                        }
                    }
                    Some(Kind::Action) => {
                        let mut st = s.borrow_mut();
                        let i = st.field;
                        let mut enroll = false;
                        let mut enroll_run = false;
                        let mut delete_ident = None;
                        if let Some(f) = current_page(&st).fields.get(i) {
                            let snapshot = f.clone();
                            enroll = snapshot.key == "enroll";
                            enroll_run = enroll && snapshot.value == "run";
                            delete_ident = snapshot
                                .key
                                .strip_prefix("delete-fingerprint:")
                                .map(str::to_string)
                                .or_else(|| {
                                    (snapshot.key == "delete-fingerprint")
                                        .then(|| snapshot.value.clone())
                                });
                            if delete_ident.is_none() {
                                apply(&page_id, &snapshot);
                            }
                        }
                        if enroll {
                            st.touch_id_delete.clear();
                            enter_section(&mut st, "touch-id-enroll");
                        }
                        if let Some(ident) = delete_ident {
                            st.touch_id_delete = ident;
                        }
                        drop(st);
                        // Rebuild on the next tick. Same-click layout shrink
                        // (Remove Fingerprint) used to land on unlock/applepay
                        // and apply off without a password.
                        let s = s.clone();
                        let w = w.clone();
                        Timer::single_shot(std::time::Duration::from_millis(16), move || {
                            if let Some(ui) = w.upgrade() {
                                let mut st = s.borrow_mut();
                                st.field = 0;
                                refresh(&mut st);
                                paint(&ui, &st);
                                drop(st);
                                if enroll_run || touch_id::enroll_in_progress() {
                                    schedule_enroll_refresh(&ui, &s);
                                }
                            }
                        });
                    }
                    Some(Kind::Toggle | Kind::Cycle(_) | Kind::Slider) => {
                        let mut st = s.borrow_mut();
                        let i = st.field;
                        if let Some(f) = current_page_mut(&mut st).fields.get_mut(i) {
                            nudge(f, delta);
                            let snapshot = f.clone();
                            apply(&page_id, &snapshot);
                        }
                        refresh(&mut st);
                        paint(&ui, &st);
                    }
                    Some(Kind::File(filter)) => {
                        // Drop State before the Cocoa modal. Apply + paint on
                        // the next tick so NSOpenPanel can tear down first.
                        if let Some(path) = choose_file(file_prompt(&key), filter) {
                            let s = s.clone();
                            let w = w.clone();
                            let page_id = page_id.clone();
                            slint::Timer::single_shot(
                                std::time::Duration::from_millis(16),
                                move || {
                                    if let Some(ui) = w.upgrade() {
                                        let mut st = s.borrow_mut();
                                        let i = st.field;
                                        if let Some(f) = current_page_mut(&mut st).fields.get_mut(i)
                                        {
                                            f.value = path;
                                            let snapshot = f.clone();
                                            apply(&page_id, &snapshot);
                                        }
                                        refresh(&mut st);
                                        paint(&ui, &st);
                                    }
                                },
                            );
                        }
                    }
                    _ => {}
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_pick_field(move |index| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let n = current_page(&st).fields.len();
                if (index as usize) < n {
                    st.field = index as usize;
                    ui.set_field_index(st.field as i32);
                    let page = current_page(&st);
                    let id = page.id;
                    let (key, value) = page
                        .fields
                        .get(st.field)
                        .map(|f| (f.key.clone(), f.value.clone()))
                        .unwrap_or_default();
                    paint_trackpad(&ui, id, &key, &value);
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_commit_field(move |index, value| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let index = index.max(0) as usize;
                let page_id = current_page(&st).store.to_string();
                if let Some(field) = current_page_mut(&mut st).fields.get_mut(index) {
                    let next = value.to_string();
                    let accept = match field.kind {
                        Kind::Text | Kind::Slider => true,
                        Kind::Cycle(opts) => opts.iter().any(|token| *token == next),
                        _ => false,
                    };
                    if accept {
                        field.value = next;
                        let snapshot = field.clone();
                        apply(&page_id, &snapshot);
                        if matches!(snapshot.kind, Kind::Slider) {
                            return;
                        }
                        if snapshot.key == "auth" {
                            return;
                        }
                    }
                }
                refresh(&mut st);
                paint(&ui, &st);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_toggle_reveal(move |index| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let index = index.max(0) as usize;
                if let Some(field) = current_page_mut(&mut st).fields.get_mut(index) {
                    field.revealed = !field.revealed;
                }
                paint(&ui, &st);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_pick_nav(move |index| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                if let Some(&nav) = st.sidebar.get(index as usize) {
                    st.nav = nav;
                    st.child = None;
                    st.touch_id_delete.clear();
                    st.field = 0;
                    refresh(&mut st);
                    paint(&ui, &st);
                    let page_id = current_page(&st).id;
                    let wifi = page_id == "wifi";
                    let storage_page = page_id == "storage";
                    drop(st);
                    if wifi {
                        schedule_wifi_fill(&ui, &s);
                    }
                    if storage_page {
                        storage::prefetch_categories();
                        schedule_storage_refresh(&ui, &s);
                    }
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_storage_action(move |id| {
            if let Some(ui) = w.upgrade() {
                let token = id.to_string();
                let (key, next) = if let Some(cat) = token.strip_prefix("category:") {
                    (format!("category:{cat}"), "run")
                } else {
                    (token, "run".into())
                };
                if let Err(error) = storage::apply_field(&key, &next) {
                    eprintln!("storage action {key} -> {error}");
                }
                let mut st = s.borrow_mut();
                refresh(&mut st);
                paint(&ui, &st);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_pick_wallpaper(move |id| {
            if let Some(ui) = w.upgrade() {
                if wallpaper::selection_in_progress() {
                    return;
                }
                let id = id.to_string();
                std::thread::spawn(move || {
                    if let Err(error) = wallpaper::apply_field("selection", &id) {
                        eprintln!("wallpaper selection -> {error}");
                    }
                });
                schedule_wallpaper_refresh(&ui, &s);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_leave_section(move || {
            if let Some(ui) = w.upgrade() {
                let _ = touch_id::apply_field("enroll", "done");
                let mut st = s.borrow_mut();
                st.child = None;
                st.touch_id_delete.clear();
                st.field = 0;
                refresh(&mut st);
                paint(&ui, &st);
            }
        });

        ui.on_enroll_unfocused(SlintEnrollHost::report_unfocused);

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_run_enroll(move |password| {
            if let Some(ui) = w.upgrade() {
                let password = password.to_string();
                if password.is_empty() {
                    return;
                }
                let pending = s.borrow().touch_id_delete.clone();
                if !pending.is_empty() {
                    match touch_id::apply_field(
                        &format!("delete-fingerprint:{pending}"),
                        &password,
                    ) {
                        Ok(()) => {
                            let mut st = s.borrow_mut();
                            st.touch_id_delete.clear();
                            ui.set_enroll_password(SharedString::from(""));
                            refresh(&mut st);
                            paint(&ui, &st);
                        }
                        Err(e) => {
                            ui.set_enroll_detail(SharedString::from(e.to_string()));
                            ui.set_enroll_password(SharedString::from(""));
                        }
                    }
                    return;
                }
                if let Err(e) = touch_id::start_graphical_enroll::<SlintEnrollHost>(&password) {
                    eprintln!("touch-id enroll -> {e}");
                }
                let mut st = s.borrow_mut();
                refresh(&mut st);
                paint(&ui, &st);
                drop(st);
                if touch_id::enroll_in_progress() {
                    schedule_enroll_refresh(&ui, &s);
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_finish_enroll(move |name| {
            if let Some(ui) = w.upgrade() {
                let name = name.to_string();
                if !name.trim().is_empty() {
                    if let Err(e) = touch_id::apply_field("enroll-name", &name) {
                        ui.set_enroll_detail(SharedString::from(e.to_string()));
                        return;
                    }
                }
                let _ = touch_id::apply_field("enroll", "done");
                let mut st = s.borrow_mut();
                st.child = None;
                st.field = 0;
                refresh(&mut st);
                paint(&ui, &st);
            }
        });
    };

    bind(&ui, &state);

    ui.run()
}
