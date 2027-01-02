//! Where each control lives: section → subsection → key, and whether it is
//! a live write (`Set`) or a report-only value (`Get`).
//!
//! Slint and `ss2` both read this table. Writes go through [`apply`].

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::{
    accessibility, account_panes, airdrop, appearance, apple_account, battery, bluetooth,
    date_time, desktop_dock, displays, focus, general, keyboard, language_region, lock_screen,
    login_items, menu_bar, mouse, network, notifications, passwords, printers, privacy, profiles,
    screen_time, sharing_pane, siri, software_update, sound, spotlight, startup_disk, storage,
    time_machine, touch_id, trackpad, users_groups, vpn, wallpaper, wifi, Result,
};

/// A committed store write vs a read-only report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Get,
    Set,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogItem {
    pub section: &'static str,
    pub subsection: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub access: Access,
    pub sensitive: bool,
}

const ITEMS: &[CatalogItem] = &[
    // General / About
    item(
        "general",
        "about",
        "name",
        "Computer name",
        Access::Set,
        false,
    ),
    item("general", "about", "model", "Model", Access::Get, false),
    item(
        "general",
        "about",
        "config",
        "Configuration",
        Access::Get,
        false,
    ),
    item(
        "general",
        "about",
        "model-id",
        "Model identifier",
        Access::Get,
        false,
    ),
    item("general", "about", "chip", "Chip", Access::Get, false),
    item("general", "about", "memory", "Memory", Access::Get, false),
    item(
        "general",
        "about",
        "serial",
        "Serial number",
        Access::Get,
        true,
    ),
    item("general", "about", "macos", "macOS", Access::Get, false),
    item("general", "about", "version", "Version", Access::Get, false),
    item("general", "about", "build", "Build", Access::Get, false),
    item("general", "about", "sip", "SIP", Access::Get, false),
    // Appearance
    item(
        "appearance",
        "theme",
        "theme",
        "Appearance",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "theme",
        "liquid-glass",
        "Liquid Glass",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "theme",
        "liquid-glass-tint-amount",
        "Liquid Glass Tint Amount",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "color",
        "accent",
        "Accent color",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "color",
        "highlight",
        "Text highlight color",
        Access::Set,
        false,
    ),
        item(
        "appearance",
        "icons",
        "icon-style",
        "Icon & widget style",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "icons",
        "icon-theme",
        "Icon theme",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "icons",
        "icon-tint",
        "Icon, widget & folder color",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "windows",
        "sidebar",
        "Sidebar icon size",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "windows",
        "wallpaper-tint",
        "Tint window background with wallpaper color",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "scroll",
        "scroll-bars",
        "Show scroll bars",
        Access::Set,
        false,
    ),
    item(
        "appearance",
        "scroll",
        "scroll-click",
        "Click in the scroll bar to",
        Access::Set,
        false,
    ),
    // Wallpaper — Settings order: current tile, color extras, style, all Spaces
    item(
        "wallpaper",
        "desktop",
        "selection",
        "Wallpaper",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "color",
        "Colors",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "custom-color",
        "Custom Color",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "dynamic-style",
        "Dynamic style",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "shuffle-interval",
        "Shuffle",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "shuffle-randomly",
        "Randomly",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "gradient",
        "Gradient",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "placement",
        "Fill Screen",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "all-spaces",
        "Show on all Spaces",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "desktop",
        "desktop",
        "Desktop picture",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "screen-saver",
        "idle",
        "Screen Saver picture",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "screen-saver",
        "import-photo",
        "Import photo",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "screen-saver",
        "saver-delay",
        "Show Screen Saver after",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "screen-saver",
        "lock-screen-settings",
        "Lock Screen Settings",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "screen-saver",
        "saver-mode",
        "Screen Saver mode",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "clock",
        "clock-font",
        "Clock font",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "clock",
        "clock-weight",
        "Weight",
        Access::Set,
        false,
    ),
    item(
        "wallpaper",
        "clock",
        "clock-large",
        "Show large clock",
        Access::Set,
        false,
    ),
    // Wi-Fi
    item("wifi", "radio", "power", "Wi-Fi", Access::Set, false),
    item(
        "wifi",
        "network",
        "ask-to-join-networks",
        "Ask to join networks",
        Access::Set,
        false,
    ),
    item(
        "wifi",
        "network",
        "auto-hotspot",
        "Ask to join hotspots",
        Access::Set,
        false,
    ),
    item(
        "wifi",
        "network",
        "current-network",
        "Current network",
        Access::Get,
        false,
    ),
    item(
        "wifi",
        "status",
        "interface",
        "Interface",
        Access::Get,
        false,
    ),
    // Bluetooth
    item(
        "bluetooth",
        "radio",
        "power",
        "Bluetooth",
        Access::Set,
        false,
    ),
    item(
        "bluetooth",
        "radio",
        "discoverable",
        "Discoverable",
        Access::Set,
        false,
    ),
    item(
        "bluetooth",
        "devices",
        "connect",
        "Connect device",
        Access::Set,
        false,
    ),
    item(
        "bluetooth",
        "devices",
        "disconnect",
        "Disconnect device",
        Access::Set,
        false,
    ),
    item(
        "bluetooth",
        "status",
        "address",
        "Bluetooth address",
        Access::Get,
        false,
    ),
    item(
        "bluetooth",
        "status",
        "devices",
        "My Devices",
        Access::Get,
        false,
    ),
    // Battery
    item(
        "battery",
        "power",
        "low-power-mode",
        "Low Power Mode",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "power",
        "optimized-charging",
        "Optimized Battery Charging",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "options",
        "slightly-dim-display-on-battery",
        "Slightly dim the display on battery",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "options",
        "prevent-sleep-on-power-adapter",
        "Prevent automatic sleeping on power adapter when the display is off",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "options",
        "put-hard-disks-to-sleep",
        "Put hard disks to sleep when possible",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "options",
        "wake-for-network-access",
        "Wake for network access",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "options",
        "optimize-video-streaming-on-battery",
        "Optimize video streaming while on battery",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "status",
        "health",
        "Battery Health",
        Access::Get,
        false,
    ),
    item(
        "battery",
        "status",
        "charging",
        "Charging",
        Access::Get,
        false,
    ),
    item(
        "battery",
        "status",
        "percent",
        "Battery Level",
        Access::Get,
        false,
    ),
    item(
        "battery",
        "usage",
        "usage-period",
        "Usage History",
        Access::Set,
        false,
    ),
    item(
        "battery",
        "status",
        "on-ac-power",
        "On AC power",
        Access::Get,
        false,
    ),
    // Network / VPN
    item(
        "network",
        "firewall",
        "firewall",
        "Firewall",
        Access::Set,
        false,
    ),
    item(
        "network",
        "firewall",
        "firewall-stealth",
        "Stealth mode",
        Access::Set,
        false,
    ),
    item(
        "network",
        "firewall",
        "firewall-block-all",
        "Block all incoming connections",
        Access::Set,
        false,
    ),
    item(
        "network",
        "firewall",
        "firewall-allow-signed",
        "Automatically allow built-in signed software",
        Access::Set,
        false,
    ),
    item(
        "network",
        "firewall",
        "firewall-allow-signed-app",
        "Automatically allow downloaded signed software",
        Access::Set,
        false,
    ),
    item(
        "network",
        "firewall",
        "firewall-apps",
        "Firewall applications",
        Access::Get,
        false,
    ),
    item("vpn", "session", "connect", "Connect", Access::Set, false),
    item(
        "vpn",
        "session",
        "disconnect",
        "Disconnect",
        Access::Set,
        false,
    ),
    item(
        "vpn",
        "session",
        "remove",
        "Remove configuration",
        Access::Set,
        false,
    ),
    item(
        "vpn",
        "status",
        "configurations",
        "Configurations",
        Access::Get,
        false,
    ),
    item(
        "vpn",
        "session",
        "add-configuration",
        "Add VPN Configuration…",
        Access::Get,
        false,
    ),
    // Attention
    item(
        "notifications",
        "previews",
        "summarize-previews",
        "Summarize notifications",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "previews",
        "content-visibility",
        "Show previews",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "previews",
        "sort-order",
        "Notification grouping",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "apps",
        "apps",
        "App count",
        Access::Get,
        false,
    ),
    item(
        "notifications",
        "previews",
        "forwarded-sounds",
        "Play sounds for notifications from iPhone",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "previews",
        "allow-when-sleeping",
        "Show when display is sleeping",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "previews",
        "allow-when-locked",
        "Show when screen is locked",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "previews",
        "allow-when-mirroring",
        "Show when mirroring or sharing the display",
        Access::Set,
        false,
    ),
    item(
        "notifications",
        "apps",
        "app",
        "Allow Notifications",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "effects",
        "alert-sound",
        "Alert sound",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "effects",
        "play-alert",
        "Play sound",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "effects",
        "ui-effects",
        "Play user interface sound effects",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "effects",
        "volume-feedback",
        "Play feedback when volume is changed",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "volume",
        "output-volume",
        "Output volume",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "volume",
        "output-muted",
        "Mute",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "volume",
        "alert-volume",
        "Alert volume",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "output",
        "default-output",
        "Output",
        Access::Set,
        false,
    ),
    item(
        "sound",
        "input",
        "default-input",
        "Input",
        Access::Set,
        false,
    ),
    item(
        "focus",
        "status",
        "share-across-devices",
        "Share across devices",
        Access::Get,
        false,
    ),
    item(
        "focus",
        "status",
        "active-mode",
        "Active Focus",
        Access::Get,
        false,
    ),
    item(
        "focus",
        "mode",
        "visible",
        "Show in Focus list",
        Access::Set,
        false,
    ),
    item(
        "focus",
        "mode",
        "dims-lock-screen",
        "Dim Lock Screen",
        Access::Set,
        false,
    ),
    item(
        "focus",
        "mode",
        "hide-badges",
        "Hide notification badges",
        Access::Set,
        false,
    ),
    item(
        "focus",
        "mode",
        "schedule",
        "Schedule",
        Access::Set,
        false,
    ),
    item(
        "screen-time",
        "activity",
        "enabled",
        "App & Website Activity",
        Access::Set,
        false,
    ),
    item(
        "screen-time",
        "activity",
        "app-website-activity",
        "App & Website Activity",
        Access::Set,
        false,
    ),
    item(
        "screen-time",
        "status",
        "share-across-devices",
        "Share across devices",
        Access::Set,
        false,
    ),
    item(
        "screen-time",
        "status",
        "lock-settings",
        "Lock Screen Time Settings",
        Access::Set,
        true,
    ),
    item(
        "screen-time",
        "status",
        "lock-passcode",
        "Screen Time passcode",
        Access::Set,
        true,
    ),
    item(
        "screen-time",
        "status",
        "screen-distance",
        "Screen Distance",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "status",
        "management",
        "Family / managed Screen Time",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "limits",
        "app-limits",
        "App Limits",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "limits",
        "downtime",
        "Downtime",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "limits",
        "always-allowed",
        "Always Allowed",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "restrictions",
        "content-privacy",
        "Content & Privacy",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "communication",
        "communication-limits",
        "Communication Limits",
        Access::Get,
        false,
    ),
    item(
        "screen-time",
        "communication",
        "communication-safety",
        "Communication Safety",
        Access::Get,
        false,
    ),
    // Workspace
    item(
        "desktop-dock",
        "dock",
        "size",
        "Size",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "magnification",
        "Magnification",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "orientation",
        "Dock position on screen",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "minimize-effect",
        "Minimized window animation",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "title-bar-double-click",
        "Window title bar double-click action",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "minimize-to-application",
        "Minimize windows into application icon",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "autohide",
        "Automatically hide and show the Dock",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "animate-opening",
        "Animate opening applications",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "show-process-indicators",
        "Show indicators for open applications",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "dock",
        "show-recents",
        "Show suggested and recent apps in Dock",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "tile-margins",
        "Tiled windows have margins",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "tile-option-accelerator",
        "Hold ⌥ key while dragging windows to tile",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "ask-to-keep-changes",
        "Ask to keep changes when closing documents",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "close-windows-when-quitting",
        "Close windows when quitting an application",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "mission-control",
        "rearrange-spaces",
        "Automatically rearrange Spaces based on most recent use",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "show-desktop-items",
        "Show items · On Desktop",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "show-stage-manager-items",
        "Show items · In Stage Manager",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "click-wallpaper",
        "Click wallpaper to show desktop",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "show-recent-apps",
        "Show recent apps in Stage Manager",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "stage-manager-windows",
        "Show windows from an application",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "widgets",
        "show-desktop-widgets",
        "Show Widgets · On Desktop",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "widgets",
        "show-stage-manager-widgets",
        "Show Widgets · In Stage Manager",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "widgets",
        "dim-widgets",
        "Dim widgets on desktop",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "prefer-tabs",
        "Prefer tabs when opening documents",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "tile-on-edge-drag",
        "Drag windows to left or right edge of screen to tile",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "tile-on-menu-bar",
        "Drag windows to menu bar to fill screen",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "mission-control",
        "switch-space-on-activate",
        "When switching to an application, switch to a Space with open windows for the application",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "mission-control",
        "group-windows-by-application",
        "Group windows by application",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "mission-control",
        "separate-spaces",
        "Displays have separate Spaces",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "mission-control",
        "mission-control-top-drag",
        "Drag windows to top of screen to enter Mission Control",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "hot-corners",
        "hot-corner-top-left",
        "Top Left Hot Corner",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "hot-corners",
        "hot-corner-top-right",
        "Top Right Hot Corner",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "hot-corners",
        "hot-corner-bottom-left",
        "Bottom Left Hot Corner",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "hot-corners",
        "hot-corner-bottom-right",
        "Bottom Right Hot Corner",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "desktop",
        "stage-manager",
        "Stage Manager",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "windows",
        "default-browser",
        "Default web browser",
        Access::Set,
        false,
    ),
    item(
        "desktop-dock",
        "hot-corners",
        "shortcuts",
        "Shortcuts…",
        Access::Set,
        false,
    ),
    item("displays", "status", "name", "Display", Access::Get, false),
    item(
        "displays",
        "status",
        "resolution",
        "Resolution",
        Access::Set,
        false,
    ),
    item(
        "displays",
        "display",
        "auto-brightness",
        "Automatically adjust brightness",
        Access::Set,
        false,
    ),
    item(
        "displays",
        "display",
        "brightness",
        "Brightness",
        Access::Set,
        false,
    ),
    item(
        "displays",
        "display",
        "night-shift",
        "Night Shift",
        Access::Set,
        false,
    ),
    item(
        "displays",
        "display",
        "true-tone",
        "True Tone",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "assistant-enabled",
        "Siri",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "dictation-enabled",
        "Dictation",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "apple-intelligence",
        "Turn on Apple Intelligence",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "listen-for",
        "Listen for",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "language",
        "Language",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "voice",
        "Siri Voice",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "siri-responses",
        "Siri responses",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "assistant",
        "keyboard-shortcut",
        "Keyboard shortcut",
        Access::Get,
        false,
    ),
    item(
        "siri",
        "assistant",
        "delete-history",
        "Delete Siri & Dictation History…",
        Access::Get,
        false,
    ),
    item(
        "siri",
        "suggestions",
        "learn-from",
        "Learn from this application",
        Access::Set,
        false,
    ),
    item(
        "siri",
        "suggestions",
        "show-suggestions",
        "Show Siri Suggestions",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "tracking-speed",
        "Tracking speed",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "click",
        "Click",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "quiet-click",
        "Quiet Click",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "force-click",
        "Force Click and haptic feedback",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "look-up",
        "Look up & data detectors",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "secondary-click",
        "Secondary click",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Point & Click",
        "tap-to-click",
        "Tap to click",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Scroll & Zoom",
        "natural-scrolling",
        "Natural scrolling",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Scroll & Zoom",
        "zoom-in-or-out",
        "Zoom in or out",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Scroll & Zoom",
        "smart-zoom",
        "Smart zoom",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "Scroll & Zoom",
        "rotate",
        "Rotate",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "swipe-between-pages",
        "Swipe between pages",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "swipe-between-full-screen-applications",
        "Swipe between full-screen applications",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "notification-center",
        "Notification Center",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "mission-control",
        "Mission Control",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "app-expose",
        "App Exposé",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "launchpad",
        "Launchpad",
        Access::Set,
        false,
    ),
    item(
        "trackpad",
        "More Gestures",
        "show-desktop",
        "Show Desktop",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Location Services",
        "location-enabled",
        "Location Services",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Location Services",
        "add:location",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Contacts",
        "add:contacts",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Calendars",
        "add:calendar",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Reminders",
        "add:reminders",
        "Add",
        Access::Set,
        false,
    ),
    item("privacy", "Photos", "add:photos", "Add", Access::Set, false),
    item(
        "privacy",
        "Bluetooth",
        "add:bluetooth",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Local Network",
        "add:local-network",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Microphone",
        "add:microphone",
        "Add",
        Access::Set,
        false,
    ),
    item("privacy", "Camera", "add:camera", "Add", Access::Set, false),
    item(
        "privacy",
        "Motion & Fitness",
        "add:motion",
        "Add",
        Access::Set,
        false,
    ),
    item("privacy", "Home", "add:home", "Add", Access::Set, false),
    item(
        "privacy",
        "Speech Recognition",
        "add:speech",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Media & Apple Music",
        "add:media",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Files & Folders",
        "add:documents",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Full Disk Access",
        "add:full-disk",
        "Add",
        Access::Set,
        false,
    ),
    item("privacy", "Focus", "add:focus", "Add", Access::Set, false),
    item(
        "privacy",
        "Device Control and Data Access",
        "add:accessibility",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Input Monitoring",
        "add:input-monitoring",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Remote Desktop",
        "add:remote-desktop",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Screen & System Audio Recording",
        "add:screen-recording",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Passkeys Access for Web Browsers",
        "add:passkeys",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Automation",
        "add:automation",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "App Management",
        "add:app-management",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Developer Tools",
        "add:developer",
        "Add",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Paste from Other Apps",
        "add:pasteboard",
        "Add",
        Access::Set,
        false,
    ),
    item("privacy", "tcc", "grant", "Allow", Access::Set, false),
    item("privacy", "tcc", "revoke", "No Access", Access::Set, false),
    item("privacy", "tcc", "reset", "Ask Next Time", Access::Set, false),
    item("privacy", "tcc", "remove", "Remove", Access::Set, false),
    item(
        "privacy",
        "tcc",
        "tcc-backup",
        "Newest TCC snapshot",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-backup-integrity",
        "TCC snapshot integrity",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-backup-journal-mode",
        "TCC snapshot journal mode",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-csreq",
        "TCC grants pinned to a code requirement",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-csreq-missing",
        "TCC grants without a code requirement",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-csreq-report",
        "Verify every stored TCC code requirement (explicit diagnostic)",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "tcc",
        "tcc-restore",
        "Restore a TCC snapshot (absolute path)",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-sip",
        "System Integrity Protection",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-sip-config",
        "SIP configuration mask",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "mdm-enrolled",
        "MDM enrollment",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "dep-enrolled",
        "Device Enrollment (DEP)",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "caspian-profiles",
        "Profile-managed machine",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-accessibility",
        "Profile-managed Accessibility apps",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "privacy-user",
        "Current Privacy user",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "user-admin",
        "Current user is an administrator",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-apple-intelligence-report",
        "Apple Intelligence Report forced by profile",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-diagnostic-submission",
        "Diagnostic submission forced by profile",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Managed",
        "managed-siri-server-logging",
        "Siri server logging forced by profile",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Accessories",
        "accessories",
        "Connected HID accessories",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Advanced",
        "secure-token",
        "Secure Token for the current user",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Advanced",
        "secure-token-user",
        "Secure Token user",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-share-mac",
        "Share Mac Analytics",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-managed",
        "Analytics preference is managed",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-share-siri",
        "Improve Siri & Dictation",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-assistive-voice",
        "Improve Assistive Voice Features",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-share-developers",
        "Share with App Developers",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Analytics & Improvements",
        "analytics-share-icloud",
        "Share iCloud Analytics",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-personalized",
        "Personalized Ads",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-toggle-visible",
        "Personalized Ads toggle visible",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-available",
        "Personalized Ads available",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-switch-enabled",
        "Personalized Ads switch enabled",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-disabled-reason",
        "Personalized Ads disabled reason",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-consent-ack",
        "Personalized Ads consent acknowledged version",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-consent-latest",
        "Personalized Ads consent latest version",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-onboarding",
        "Personalized Ads onboarding pending",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Apple Advertising",
        "advertising-acknowledge-consent",
        "Acknowledge Personalized Ads consent",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Apple Intelligence Report",
        "apple-intelligence-report",
        "Report Duration",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Location Access Report",
        "location-access-report",
        "Location Access Report",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "System Software",
        "system-extensions",
        "System Extensions",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "System Software",
        "system-extensions-pending",
        "System Extensions pending approval",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "System Software",
        "system-extensions-developer-mode",
        "System Extensions developer mode",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "System Software",
        "system-extensions-reboot-required",
        "System Extensions restart required",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "System Software",
        "system-extensions-policies",
        "System Extensions policies",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Advanced",
        "preferences-lock",
        "Require an administrator password to access system-wide settings",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Advanced",
        "auto-logout",
        "Log out automatically after inactivity",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "gatekeeper",
        "Allow applications from",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "gatekeeper-source",
        "Allow applications from (set)",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Security",
        "gatekeeper-assessments",
        "App assessments enabled",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "gatekeeper-developer-id",
        "Developer ID applications allowed",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "gatekeeper-notarized",
        "Notarized applications allowed",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "unblock",
        "Open Anyway",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Security",
        "firewall",
        "Firewall",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault",
        "FileVault",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-state",
        "FileVault state",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-authenticated-restart",
        "FileVault authenticated restart",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-deferred",
        "FileVault deferred enablement",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-deferred-user",
        "FileVault deferred user",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-encryption-progress",
        "FileVault encryption progress",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "filevault-users",
        "FileVault-enabled users",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "lockdown-mode",
        "Lockdown Mode",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Security",
        "lockdown-enabled-in-account",
        "Lockdown Mode enabled in account",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "lockdown-threat-notification-date",
        "Lockdown Mode threat notification date",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "lockdown-exemptions",
        "Lockdown Mode exempt contacts",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "lockdown-exemptions-error",
        "Lockdown Mode exemptions error",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "sensitive-content",
        "Sensitive Content Warning",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "sensitive-content-visible",
        "Sensitive Content Warning row visible",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "sensitive-content-label",
        "Sensitive Content Warning row label",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "sensitive-content-available",
        "Sensitive Content Warning available apps",
        Access::Get,
        false,
    ),
    item(
        "privacy",
        "Security",
        "security-improvements",
        "Background Security Improvements",
        Access::Set,
        false,
    ),
    item(
        "privacy",
        "Security",
        "privacy-indicators",
        "Privacy Indicators",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "reduce-transparency",
        "Reduce transparency",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "reduce-motion",
        "Reduce motion",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "increase-contrast",
        "Increase contrast",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "grayscale",
        "Grayscale",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "voiceover",
        "voiceover",
        "VoiceOver",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "invert-colors",
        "Invert colors",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "differentiate-without-color",
        "Differentiate without color",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "button-shapes",
        "Button shapes",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "darken-colors",
        "Increase contrast / darken colors",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "zoom",
        "zoom",
        "Zoom",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "zoom",
        "zoom-hotkeys",
        "Use keyboard shortcuts to zoom",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "hover-text",
        "Hover Text",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "cursor-size",
        "Pointer size",
        Access::Set,
        false,
    ),
    item(
        "accessibility",
        "display",
        "flash-screen",
        "Flash the screen when an alert sound occurs",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "menu-bar",
        "hide-menu-bar",
        "Automatically hide and show the menu bar",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "clock",
        "clock-show-am-pm",
        "Show AM/PM",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "clock",
        "clock-show-date",
        "Show date",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "clock",
        "clock-show-day",
        "Show day of week",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "wifi-visible",
        "Wi-Fi",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "bluetooth-visible",
        "Bluetooth",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "airdrop-visible",
        "AirDrop",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "battery-visible",
        "Battery",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "clock-visible",
        "Clock",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "focus-visible",
        "Focus",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "stage-manager-visible",
        "Stage Manager",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "screen-mirroring-visible",
        "Screen Mirroring",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "display-visible",
        "Display",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "sound-visible",
        "Sound",
        Access::Set,
        false,
    ),
    item(
        "menu-bar",
        "control-center",
        "now-playing-visible",
        "Now Playing",
        Access::Set,
        false,
    ),
    item(
        "spotlight",
        "search",
        "boot-volume-indexing",
        "Spotlight index",
        Access::Set,
        false,
    ),
    item(
        "spotlight",
        "search",
        "index",
        "Spotlight index",
        Access::Set,
        false,
    ),
    item(
        "spotlight",
        "search",
        "category",
        "Search results",
        Access::Set,
        false,
    ),
    item(
        "spotlight",
        "privacy",
        "exclude",
        "Prevent Spotlight from searching these locations",
        Access::Set,
        false,
    ),
    item(
        "spotlight",
        "privacy",
        "include",
        "Remove from Privacy list",
        Access::Set,
        false,
    ),
    // Lock & input
    item(
        "lock-screen",
        "inactivity",
        "start-screen-saver",
        "Start Screen Saver when inactive",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "inactivity",
        "display-off-on-battery",
        "Turn display off on battery when inactive",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "inactivity",
        "display-off-on-power-adapter",
        "Turn display off on power adapter when inactive",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "password",
        "require-password",
        "Require password after screen saver begins or display is turned off",
        Access::Get,
        false,
    ),
    item(
        "lock-screen",
        "guests",
        "guest-enabled",
        "Allow guests",
        Access::Get,
        false,
    ),
    item(
        "lock-screen",
        "clock",
        "clock-font",
        "Clock font",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "clock",
        "clock-weight",
        "Weight",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "clock",
        "clock-large",
        "Show large clock",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "password-hint",
        "Password hint",
        Access::Get,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "lock-message",
        "Show message when locked",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "login-window",
        "Display login window as",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "show-sleep",
        "Show Sleep button",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "show-restart",
        "Show Restart button",
        Access::Set,
        false,
    ),
    item(
        "lock-screen",
        "login",
        "show-shut-down",
        "Show Shut Down button",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "password",
        "password-set",
        "A login password has been set for this user.",
        Access::Get,
        false,
    ),
    item(
        "touch-id",
        "password",
        "auth",
        "Old password",
        Access::Set,
        true,
    ),
    item(
        "touch-id",
        "password",
        "new-password",
        "New password",
        Access::Set,
        true,
    ),
    item(
        "touch-id",
        "password",
        "verify",
        "Verify",
        Access::Set,
        true,
    ),
    item(
        "touch-id",
        "password",
        "password",
        "Change…",
        Access::Set,
        true,
    ),
    item(
        "touch-id",
        "password",
        "password-unset",
        "Remove login password",
        Access::Set,
        true,
    ),
    item(
        "touch-id",
        "touch-id",
        "enroll",
        "Add Fingerprint",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "enroll-phase",
        "Add Fingerprint",
        Access::Get,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "enroll-name",
        "Name your fingerprint",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "rename-fingerprint",
        "Name",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "delete-fingerprint",
        "Remove Fingerprint",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "unlock",
        "Use Touch ID to unlock your Mac",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "applepay",
        "Use Touch ID for Apple Pay",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "stores",
        "Use Touch ID for purchases in iTunes Store, App Store, and Apple Books",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "autofill",
        "Use Touch ID for autofilling passwords",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "touch-id",
        "fast-user-switching",
        "Use Touch ID for fast user switching",
        Access::Set,
        false,
    ),
    item(
        "touch-id",
        "apple-watch",
        "apple-watch",
        "Use Apple Watch to unlock your applications and your Mac.",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "guest",
        "Allow guests to log in to this computer",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "guest-shared-folders",
        "Allow guest users to connect to shared folders",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "login",
        "automatic-login",
        "Automatically log in as",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "allow-admin",
        "Allow this user to administer this computer",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "full-name",
        "Full name",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "add-name",
        "User name",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "add-full-name",
        "Full name",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "add-password",
        "Password",
        Access::Set,
        true,
    ),
    item(
        "users-groups",
        "users",
        "add-admin",
        "Allow this user to administer this computer",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "users",
        "add",
        "Add User…",
        Access::Set,
        true,
    ),
    item(
        "users-groups",
        "users",
        "remove",
        "Delete User…",
        Access::Set,
        true,
    ),
    item(
        "users-groups",
        "picture",
        "picture",
        "Picture",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-source",
        "Picture source",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-suggestion",
        "Suggestions",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-emoji",
        "Emoji",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-monogram",
        "Monogram",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-memoji",
        "Memoji",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-photos",
        "Photos",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "picture",
        "picture-camera",
        "Camera",
        Access::Set,
        false,
    ),
    item(
        "users-groups",
        "status",
        "users",
        "Users",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "repeat",
        "key-repeat-rate",
        "Key repeat rate",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "repeat",
        "delay-until-repeat",
        "Delay until repeat",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "backlight",
        "adjust-keyboard-brightness-in-low-light",
        "Adjust keyboard brightness in low light",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "backlight",
        "keyboard-brightness",
        "Keyboard brightness",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "backlight",
        "backlight-off-after-inactivity",
        "Turn keyboard backlight off after inactivity",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "keys",
        "press-globe-key-to",
        "Press 🌐︎ key to",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "keys",
        "keyboard-navigation",
        "Keyboard navigation",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "keys",
        "fn-state",
        "Use F1, F2, etc. keys as standard function keys",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "text-input",
        "correct-spelling-automatically",
        "Correct spelling automatically",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "text-input",
        "capitalize-words-automatically",
        "Capitalize words automatically",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "text-input",
        "add-period-with-double-space",
        "Add period with double-space",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "text-input",
        "use-smart-quotes-and-dashes",
        "Use smart quotes and dashes",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "text-input",
        "show-inline-predictive-text",
        "Show inline predictive text",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "input-sources",
        "show-input-menu-in-menu-bar",
        "Show Input menu in menu bar",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "input-sources",
        "automatically-switch-to-documents-input-source",
        "Automatically switch to a document’s input source",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "dictation",
        "dictation",
        "Dictation",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "dictation",
        "dictation-languages",
        "Languages",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "dictation",
        "dictation-shortcut",
        "Shortcut",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "dictation",
        "microphone-source",
        "Microphone source",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "shortcuts",
        "shortcut",
        "Keyboard Shortcuts",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "modifiers",
        "modifier-caps-lock",
        "Caps Lock (⇪) key",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "modifiers",
        "modifier-control",
        "Control (⌃) key",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "modifiers",
        "modifier-option",
        "Option (⌥) key",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "modifiers",
        "modifier-command",
        "Command (⌘) key",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "modifiers",
        "modifier-globe",
        "Globe (🌐︎) key",
        Access::Get,
        false,
    ),
    item(
        "keyboard",
        "shortcuts",
        "combo",
        "Shortcut combo",
        Access::Set,
        false,
    ),
    item(
        "keyboard",
        "shortcuts",
        "restore-defaults",
        "Restore Defaults",
        Access::Set,
        false,
    ),
    item(
        "mouse",
        "scroll",
        "natural-scroll",
        "Natural scrolling",
        Access::Set,
        false,
    ),
    item(
        "printers",
        "printers",
        "default",
        "Default printer",
        Access::Set,
        false,
    ),
    item(
        "printers",
        "printers",
        "sharing",
        "Printer sharing",
        Access::Set,
        false,
    ),
    item(
        "printers",
        "printers",
        "add",
        "Add Printer, Scanner, or Fax…",
        Access::Set,
        false,
    ),
    item(
        "printers",
        "printers",
        "remove",
        "Remove Printer…",
        Access::Set,
        false,
    ),
    item(
        "printers",
        "printers",
        "share",
        "Share this printer on the network",
        Access::Set,
        false,
    ),
    // General hosted
    item(
        "date-time",
        "status",
        "timezone",
        "Time zone",
        Access::Get,
        false,
    ),
    item(
        "date-time",
        "status",
        "clock",
        "Date and time",
        Access::Get,
        false,
    ),
    item(
        "date-time",
        "clock",
        "24-hour-time",
        "24-hour time",
        Access::Set,
        false,
    ),
    item(
        "date-time",
        "status",
        "set-time-automatically",
        "Set time and date automatically",
        Access::Get,
        false,
    ),
    item(
        "date-time",
        "status",
        "set-timezone-automatically",
        "Set time zone automatically using your current location",
        Access::Get,
        false,
    ),
    item(
        "language-region",
        "status",
        "locale",
        "Region",
        Access::Get,
        false,
    ),
    item(
        "language-region",
        "status",
        "languages",
        "Preferred Languages",
        Access::Get,
        false,
    ),
    item(
        "language-region",
        "status",
        "calendar",
        "Calendar",
        Access::Get,
        false,
    ),
    item(
        "language-region",
        "formats",
        "temperature",
        "Temperature",
        Access::Set,
        false,
    ),
    item(
        "language-region",
        "formats",
        "measurement",
        "Measurement system",
        Access::Set,
        false,
    ),
    item(
        "language-region",
        "formats",
        "first-day-of-week",
        "First day of week",
        Access::Set,
        false,
    ),
    item(
        "language-region",
        "formats",
        "date-format",
        "Date format",
        Access::Set,
        false,
    ),
    item(
        "language-region",
        "formats",
        "number-format",
        "Number format",
        Access::Set,
        false,
    ),
    item(
        "language-region",
        "formats",
        "live-text",
        "Live Text",
        Access::Set,
        false,
    ),
    item(
        "software-update",
        "status",
        "available",
        "Updates",
        Access::Get,
        false,
    ),
    item(
        "time-machine",
        "status",
        "destinations",
        "Backup disk",
        Access::Get,
        false,
    ),
    item(
        "storage",
        "status",
        "available",
        "Available",
        Access::Get,
        false,
    ),
    item(
        "passwords",
        "autofill",
        "autofill-passwords-passkeys",
        "AutoFill Passwords and Passkeys",
        Access::Set,
        false,
    ),
    item(
        "passwords",
        "autofill",
        "autofill-from-passwords",
        "AutoFill from",
        Access::Set,
        false,
    ),
    item(
        "passwords",
        "codes",
        "delete-after-use",
        "Delete After Use",
        Access::Set,
        false,
    ),
    item(
        "passwords",
        "codes",
        "set-up-codes-in",
        "Set Up Codes In",
        Access::Set,
        false,
    ),
    item(
        "airdrop-handoff",
        "airdrop",
        "discoverable",
        "AirDrop",
        Access::Get,
        false,
    ),
    item(
        "airdrop-handoff",
        "continuity",
        "handoff",
        "Allow Handoff between this Mac and your iCloud devices",
        Access::Set,
        false,
    ),
    item(
        "airdrop-handoff",
        "widgets",
        "iphone-widgets",
        "iPhone Widgets",
        Access::Get,
        false,
    ),
    item(
        "airdrop-handoff",
        "airplay",
        "airplay-receiver",
        "AirPlay Receiver",
        Access::Get,
        false,
    ),
    item(
        "login-items",
        "open-at-login",
        "open-at-login",
        "Open at Login",
        Access::Get,
        false,
    ),
    item(
        "login-items",
        "background",
        "background",
        "App Background Activity",
        Access::Get,
        false,
    ),
    item(
        "login-items",
        "status",
        "items",
        "Items",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "status",
        "configured",
        "Signed in",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "status",
        "name",
        "Name",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "status",
        "email",
        "Apple Account",
        Access::Get,
        true,
    ),
    item(
        "apple-account",
        "status",
        "picture",
        "Picture",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "status",
        "birthday",
        "Birthday",
        Access::Get,
        true,
    ),
    item(
        "apple-account",
        "status",
        "phone",
        "Phone",
        Access::Get,
        true,
    ),
    item(
        "apple-account",
        "family",
        "family",
        "Family",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "member",
        "Family member",
        Access::Get,
        false,
    ),
    item(
        "family",
        "status",
        "family",
        "Family",
        Access::Get,
        false,
    ),
    item(
        "family",
        "members",
        "member",
        "Family member",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "member-picture",
        "Picture",
        Access::Get,
        false,
    ),
    item(
        "family",
        "members",
        "member-picture",
        "Picture",
        Access::Get,
        false,
    ),
    item(
        "family",
        "home",
        "add-member",
        "Add Member…",
        Access::Get,
        false,
    ),
    item(
        "family",
        "home",
        "recommended",
        "Recommended for Your Family",
        Access::Get,
        false,
    ),
    item(
        "family",
        "home",
        "subscriptions",
        "Subscriptions",
        Access::Get,
        false,
    ),
    item(
        "family",
        "home",
        "purchase-sharing",
        "Purchase Sharing",
        Access::Get,
        false,
    ),
    item(
        "family",
        "home",
        "location-sharing",
        "Location Sharing",
        Access::Get,
        false,
    ),
    item(
        "family",
        "members",
        "ask-to-buy",
        "Ask To Buy",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "add-member",
        "Add Member…",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "recommended",
        "Recommended for Your Family",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "purchase-sharing",
        "Purchase Sharing",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "family",
        "location-sharing",
        "Location Sharing",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "media",
        "subscriptions",
        "Subscriptions",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "security",
        "recovery-contact",
        "Recovery Contact",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "security",
        "legacy-contact",
        "Legacy Contact",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "security",
        "contact-key-verification",
        "Contact Key Verification",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "icloud-drive",
        "iCloud Drive",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "documents",
        "Documents & Data",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "photos",
        "Photos",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "mail",
        "iCloud Mail",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "contacts",
        "Contacts",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "calendars",
        "Calendars",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "reminders",
        "Reminders",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "notes",
        "Notes",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "safari",
        "Safari",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "messages",
        "Messages",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "wallet",
        "Wallet",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "keychain",
        "Passwords & Keychain",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "find-my-mac",
        "Find My Mac",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "siri",
        "Siri",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "freeform",
        "Freeform",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "news",
        "News",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "stocks",
        "Stocks",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "home",
        "Home",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud",
        "optimize-storage",
        "Optimize Mac Storage",
        Access::Set,
        false,
    ),
    item(
        "apple-account",
        "icloud-plus",
        "private-relay",
        "Private Relay",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "icloud-plus",
        "hide-my-email",
        "Hide My Email",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "icloud-plus",
        "custom-email",
        "Custom Email",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "account",
        "sign-out",
        "Sign Out...",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "devices",
        "device",
        "Devices",
        Access::Get,
        false,
    ),
    item(
        "apple-account",
        "devices",
        "model",
        "Model",
        Access::Get,
        false,
    ),
    item(
        "icloud",
        "status",
        "configured",
        "iCloud",
        Access::Get,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "icloud-drive",
        "iCloud Drive",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "documents",
        "Documents & Data",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "photos",
        "Photos",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "mail",
        "iCloud Mail",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "contacts",
        "Contacts",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "calendars",
        "Calendars",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "reminders",
        "Reminders",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "notes",
        "Notes",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "safari",
        "Safari",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "messages",
        "Messages",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "wallet",
        "Wallet",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "keychain",
        "Passwords & Keychain",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "find-my-mac",
        "Find My Mac",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "siri",
        "Siri",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "freeform",
        "Freeform",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "news",
        "News",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "stocks",
        "Stocks",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "home",
        "Home",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud",
        "optimize-storage",
        "Optimize Mac Storage",
        Access::Set,
        false,
    ),
    item(
        "icloud",
        "icloud-plus",
        "private-relay",
        "Private Relay",
        Access::Get,
        false,
    ),
    item(
        "icloud",
        "icloud-plus",
        "hide-my-email",
        "Hide My Email",
        Access::Get,
        false,
    ),
    item(
        "icloud",
        "icloud-plus",
        "custom-email",
        "Custom Email",
        Access::Get,
        false,
    ),
    item(
        "profiles",
        "install",
        "install",
        "Install profile",
        Access::Set,
        false,
    ),
    item(
        "profiles",
        "status",
        "installed",
        "Profiles",
        Access::Get,
        false,
    ),
    item(
        "startup-disk",
        "status",
        "volume",
        "Startup disk",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "remote-login",
        "Remote Login",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "screen-sharing",
        "Screen Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "file-sharing",
        "File Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "content-caching",
        "Content Caching",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "media-sharing",
        "Media Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "media-sharing-home",
        "Home Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "media-sharing-guests",
        "Share media with guests",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "media-sharing-photos",
        "Share photos with Apple TV",
        Access::Set,
        false,
    ),
    item(
        "sharing",
        "status",
        "library-name",
        "Library Name",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "remote-application-scripting",
        "Remote Application Scripting",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "bluetooth-sharing",
        "Bluetooth Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "printer-sharing",
        "Printer Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "remote-management",
        "Remote Management",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "internet-sharing",
        "Internet Sharing",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "internet-sharing-from",
        "Share your connection from",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "internet-sharing-to",
        "To devices using",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "computer-name",
        "Computer Name",
        Access::Get,
        false,
    ),
    item(
        "sharing",
        "status",
        "local-hostname",
        "Local Hostname",
        Access::Get,
        false,
    ),
];

const fn item(
    section: &'static str,
    subsection: &'static str,
    key: &'static str,
    label: &'static str,
    access: Access,
    sensitive: bool,
) -> CatalogItem {
    CatalogItem {
        section,
        subsection,
        key,
        label,
        access,
        sensitive,
    }
}

pub fn all() -> &'static [CatalogItem] {
    ITEMS
}

fn item_index() -> &'static HashMap<(&'static str, &'static str), &'static CatalogItem> {
    static INDEX: OnceLock<HashMap<(&'static str, &'static str), &'static CatalogItem>> =
        OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(ITEMS.len());
        for item in ITEMS {
            map.insert((item.section, item.key), item);
        }
        map
    })
}

/// Catalog rows in live System Settings sidebar order, then hosted leftovers.
fn ordered_items() -> &'static Vec<&'static CatalogItem> {
    static ORDERED: OnceLock<Vec<&'static CatalogItem>> = OnceLock::new();
    ORDERED
        .get_or_init(|| {
            let mut sections: Vec<&str> =
                crate::sidebar::SIDEBAR.iter().map(|pane| pane.id).collect();
            for item in ITEMS {
                if !sections.contains(&item.section) {
                    sections.push(item.section);
                }
            }
            let mut by_section: HashMap<&str, Vec<&'static CatalogItem>> = HashMap::new();
            for item in ITEMS {
                by_section.entry(item.section).or_default().push(item);
            }
            let mut out = Vec::with_capacity(ITEMS.len());
            for section in sections {
                if let Some(rows) = by_section.get(section) {
                    out.extend(rows);
                }
            }
            out
        })
}

pub fn all_in_sidebar_order() -> Vec<&'static CatalogItem> {
    ordered_items().clone()
}

pub fn sidebar_item_count() -> usize {
    ordered_items().len()
}

pub fn sidebar_item_at(index: usize) -> Option<&'static CatalogItem> {
    ordered_items().get(index).copied()
}

const PREFIX_KEYS: &[(&str, &str, &str)] = &[
    ("privacy", "grant:", "grant"),
    ("privacy", "location:", "location-enabled"),
    ("privacy", "reset:", "reset"),
    ("privacy", "remove:", "remove"),
    ("notifications", "app:", "app"),
    ("focus", "visible:", "visible"),
    ("focus", "dims-lock-screen:", "dims-lock-screen"),
    ("focus", "hide-badges:", "hide-badges"),
    ("focus", "schedule:", "schedule"),
    ("spotlight", "category:", "category"),
    ("siri", "learn-from:", "learn-from"),
    ("siri", "show-suggestions:", "show-suggestions"),
    ("sound", "default-output:", "default-output"),
    ("sound", "default-input:", "default-input"),
    ("touch-id", "delete-fingerprint:", "delete-fingerprint"),
    ("touch-id", "rename-fingerprint:", "rename-fingerprint"),
    ("touch-id", "apple-watch:", "apple-watch"),
    ("users-groups", "allow-admin:", "allow-admin"),
    ("users-groups", "full-name:", "full-name"),
    ("users-groups", "picture-suggestion:", "picture-suggestion"),
    ("users-groups", "picture-emoji:", "picture-emoji"),
    ("users-groups", "picture-monogram:", "picture-monogram"),
    ("users-groups", "picture-memoji:", "picture-memoji"),
    ("users-groups", "picture-photos:", "picture-photos"),
    ("users-groups", "picture-source:", "picture-source"),
    ("users-groups", "picture:", "picture"),
    ("users-groups", "remove:", "remove"),
    ("printers", "remove:", "remove"),
    ("printers", "share:", "share"),
    ("keyboard", "shortcut:", "shortcut"),
    ("keyboard", "combo:", "combo"),
    ("apple-account", "device:", "device"),
    ("icloud", "device:", "device"),
    ("apple-account", "member:", "member"),
    ("family", "member:", "member"),
    ("apple-account", "member-picture:", "member-picture"),
    ("family", "member-picture:", "member-picture"),
];

pub fn find(section: &str, key: &str) -> Option<&'static CatalogItem> {
    let index = item_index();
    if let Some(item) = index.get(&(section, key)) {
        return Some(*item);
    }
    for (sec, prefix, catalog_key) in PREFIX_KEYS {
        if section == *sec && key.starts_with(prefix) {
            return index.get(&(section, *catalog_key)).copied();
        }
    }
    None
}

pub fn section_items(section: &str) -> impl Iterator<Item = &'static CatalogItem> + '_ {
    ITEMS.iter().filter(move |item| item.section == section)
}

/// Fixed-width mask so a serial (or other secret) never prints in the clear.
pub fn mask_secret(_value: &str) -> &'static str {
    "••••••••"
}

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

/// One public `key=value` token, same spelling as `ss2 get`.
pub fn get_field(section: &str, key: &str) -> Result<String> {
    get_pairs(section)?
        .into_iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .ok_or(crate::Error::Unsupported("unknown get key"))
}

/// Every public pair for a page. Used by `ss2_get` and crate tests.
pub fn get_pairs(section: &str) -> Result<Vec<(String, String)>> {
    fn pair(key: &str, value: impl ToString) -> (String, String) {
        (key.to_string(), value.to_string())
    }
    match section {
        "general" => {
            // The CLI and C ABI both read general::get(); serial stays masked
            // in this generic C-facing token contract.
            let status = crate::general::get();
            let about = &status.about;
            let mut pairs = vec![
                pair("name", &about.name),
                pair("model", &about.model_name),
            ];
            if !about.model_year.is_empty() {
                pairs.push(pair("config", &about.model_year));
            }
            pairs.extend([
                pair("model-id", &about.model_id),
                pair("chip", &about.chip),
                pair("memory", &about.memory),
                pair("serial", mask_secret(&about.serial)),
                pair("macos", &about.os_name),
                pair("version", &about.os_version),
                pair("build", &about.build),
                pair("sip", status.sip),
            ]);
            for pane in crate::general::hosted_panes() {
                pairs.push(pair(&format!("hosted.{}", pane.id), pane.title));
            }
            Ok(pairs)
        }
        "appearance" => {
            let status = crate::appearance::get()?;
            Ok(vec![
                pair("theme", status.theme.as_str()),
                pair("liquid-glass", status.glass.as_str()),
                pair("liquid-glass-tint-amount", status.glass_tint_amount),
                pair("accent", status.accent.as_str()),
                pair(
                    "highlight",
                    crate::appearance::highlight_label(&status.highlight),
                ),
                pair("icon-tint", status.icon_tint),
                pair("icon-style", status.icon_style.as_str()),
                pair("icon-theme", status.icon_theme.as_str()),
                pair("sidebar", status.sidebar.as_str()),
                pair("wallpaper-tint", on_off(status.wallpaper_tint)),
                pair("scroll-bars", status.scroll_bars.as_str()),
                pair("scroll-click", status.scroll_click.as_str()),
            ])
        }
        "menu-bar" => {
            let status = crate::menu_bar::get()?;
            Ok(vec![
                pair("hide-menu-bar", status.hide_menu_bar),
                pair("clock-show-am-pm", on_off(status.clock_show_am_pm)),
                pair("clock-show-date", on_off(status.clock_show_date)),
                pair("clock-show-day", on_off(status.clock_show_day)),
                pair("wifi-visible", status.wifi_visible),
                pair("bluetooth-visible", status.bluetooth_visible),
                pair("airdrop-visible", status.airdrop_visible),
                pair("focus-visible", status.focus_visible),
                pair("stage-manager-visible", status.stage_manager_visible),
                pair("screen-mirroring-visible", status.screen_mirroring_visible),
                pair("display-visible", status.display_visible),
                pair("sound-visible", status.sound_visible),
                pair("now-playing-visible", status.now_playing_visible),
                pair("battery-visible", status.battery_visible),
                pair("clock-visible", status.clock_visible),
            ])
        }
        "displays" => {
            let status = crate::displays::get()?;
            Ok(vec![
                pair("name", status.name),
                pair("resolution", status.resolution),
                pair(
                    "auto-brightness",
                    on_off(status.automatically_adjust_brightness),
                ),
                pair("brightness", status.brightness),
                pair("night-shift", status.night_shift),
                pair("true-tone", on_off(status.true_tone)),
            ])
        }
        "passwords" => crate::passwords::pairs(),
        "airdrop-handoff" => {
            let status = crate::airdrop::get()?;
            Ok(vec![
                pair("discoverable", status.discoverable_mode),
                pair("handoff", on_off(status.handoff)),
                pair("iphone-widgets", on_off(status.iphone_widgets)),
                pair("airplay-receiver", on_off(status.airplay_receiver)),
            ])
        }
        "login-items" => {
            let status = crate::login_items::get()?;
            let mut pairs = vec![
                pair("open-at-login", status.open_at_login),
                pair("background", status.background),
                pair("items", status.item_lines),
            ];
            for item in status.background_items {
                pairs.push(pair(
                    &format!("background:{}", item.id),
                    on_off(item.enabled),
                ));
            }
            Ok(pairs)
        }
        "date-time" => {
            let status = crate::date_time::get()?;
            Ok(vec![
                pair("timezone", status.timezone),
                pair("clock", status.clock),
                pair("24-hour-time", on_off(status.twenty_four_hour)),
                pair(
                    "set-time-automatically",
                    on_off(status.set_time_automatically),
                ),
                pair(
                    "set-timezone-automatically",
                    on_off(status.set_timezone_automatically),
                ),
            ])
        }
        "language-region" => {
            let status = crate::language_region::get()?;
            Ok(vec![
                pair("locale", status.locale),
                pair("languages", status.languages),
                pair("calendar", status.calendar),
                pair("temperature", status.temperature),
                pair("measurement", status.measurement),
                pair("first-day-of-week", status.first_day_of_week),
                pair("date-format", status.date_format),
                pair("number-format", status.number_format),
                pair("live-text", on_off(status.live_text)),
            ])
        }
        "siri" => {
            let status = crate::siri::get()?;
            let mut pairs = vec![
                pair("assistant-enabled", on_off(status.assistant_enabled)),
                pair("dictation-enabled", on_off(status.dictation_enabled)),
                pair("apple-intelligence", on_off(status.apple_intelligence)),
                pair("listen-for", status.listen_for),
                pair("language", status.language),
                pair("voice", status.voice),
                pair("siri-responses", status.siri_responses),
                pair("keyboard-shortcut", status.keyboard_shortcut),
            ];
            for app in status.suggestion_apps {
                pairs.push(pair(
                    &format!("learn-from:{}", app.bundle_id),
                    on_off(app.learn_from),
                ));
                pairs.push(pair(
                    &format!("show-suggestions:{}", app.bundle_id),
                    on_off(app.show_suggestions),
                ));
            }
            Ok(pairs)
        }
        "battery" => {
            let status = crate::battery::get()?;
            Ok(vec![
                pair("low-power-mode", status.low_power_mode_setting),
                pair("optimized-charging", on_off(status.optimized_charging)),
                pair(
                    "slightly-dim-display-on-battery",
                    on_off(status.slightly_dim_display_on_battery),
                ),
                pair(
                    "prevent-sleep-on-power-adapter",
                    on_off(status.prevent_sleep_on_power_adapter),
                ),
                pair("put-hard-disks-to-sleep", status.put_hard_disks_to_sleep),
                pair("wake-for-network-access", status.wake_for_network_access),
                pair(
                    "optimize-video-streaming-on-battery",
                    on_off(status.optimize_video_streaming_on_battery),
                ),
            ])
        }
        "sound" => {
            let status = crate::sound::get()?;
            Ok(vec![
                pair("alert-sound", status.alert_sound),
                pair("alert-volume", status.alert_volume),
                pair("ui-effects", on_off(status.play_ui_sound_effects)),
                pair("volume-feedback", on_off(status.play_volume_feedback)),
                pair("output-volume", status.output_volume),
                pair("output-muted", on_off(status.output_muted)),
                pair("input-volume", status.input_volume),
                pair(
                    "default-output",
                    status.default_output.unwrap_or_else(|| "—".into()),
                ),
                pair(
                    "default-input",
                    status.default_input.unwrap_or_else(|| "—".into()),
                ),
            ])
        }
        "keyboard" => {
            let status = crate::keyboard::get()?;
            let mut pairs = vec![
                pair("key-repeat-rate", status.key_repeat_rate),
                pair("delay-until-repeat", status.delay_until_repeat),
                pair(
                    "adjust-keyboard-brightness-in-low-light",
                    on_off(status.adjust_keyboard_brightness_in_low_light),
                ),
                pair("keyboard-brightness", status.keyboard_brightness),
                pair(
                    "backlight-off-after-inactivity",
                    status.backlight_off_after_inactivity,
                ),
                pair("press-globe-key-to", status.press_globe_key_to),
                pair("keyboard-navigation", on_off(status.keyboard_navigation)),
                pair("fn-state", on_off(status.fn_state)),
                pair("dictation", on_off(status.dictation)),
                pair("dictation-shortcut", status.dictation_shortcut),
                pair("modifier-caps-lock", status.modifier_caps_lock),
                pair("modifier-control", status.modifier_control),
                pair("modifier-option", status.modifier_option),
                pair("modifier-command", status.modifier_command),
                pair("modifier-globe", status.modifier_globe),
            ];
            for shortcut in status.shortcuts {
                pairs.push(pair(
                    &format!("shortcut:{}", shortcut.id),
                    on_off(shortcut.enabled),
                ));
                pairs.push(pair(&format!("combo:{}", shortcut.id), shortcut.combo));
            }
            Ok(pairs)
        }
        _ => Err(crate::Error::Unsupported("ss2_get page")),
    }
}

/// Route a write to the section module that owns the store.
pub fn apply(section: &str, key: &str, value: &str) -> Result<()> {
    match section {
        "general" => general::apply_field(key, value),
        "appearance" => appearance::apply_field(key, value),
        "wallpaper" => wallpaper::apply_field(key, value),
        "wifi" => wifi::apply_field(key, value),
        "bluetooth" => bluetooth::apply_field(key, value),
        "battery" => battery::apply_field(key, value),
        "network" => network::apply_field(key, value),
        "vpn" => vpn::apply_field(key, value),
        "notifications" => notifications::apply_field(key, value),
        "sound" => sound::apply_field(key, value),
        "focus" => focus::apply_field(key, value),
        "screen-time" => screen_time::apply_field(key, value),
        "desktop-dock" => desktop_dock::apply_field(key, value),
        "displays" => displays::apply_field(key, value),
        "siri" => siri::apply_field(key, value),
        "trackpad" => trackpad::apply_field(key, value),
        "privacy" => privacy::apply_field(key, value),
        "accessibility" => accessibility::apply_field(key, value),
        "menu-bar" => menu_bar::apply_field(key, value),
        "spotlight" => spotlight::apply_field(key, value),
        "lock-screen" => lock_screen::apply_field(key, value),
        "touch-id" => touch_id::apply_field(key, value),
        "users-groups" => users_groups::apply_field(key, value),
        "keyboard" => keyboard::apply_field(key, value),
        "mouse" => mouse::apply_field(key, value),
        "printers" => printers::apply_field(key, value),
        "date-time" => date_time::apply_field(key, value),
        "language-region" => language_region::apply_field(key, value),
        "software-update" => software_update::apply_field(key, value),
        "time-machine" => time_machine::apply_field(key, value),
        "storage" => storage::apply_field(key, value),
        "airdrop-handoff" => airdrop::apply_field(key, value),
        "passwords" => passwords::apply_field(key, value),
        "login-items" => login_items::apply_field(key, value),
        "apple-account" | "icloud" | "family" => apple_account::apply_field(key, value),
        "profiles" => profiles::apply_field(key, value),
        "startup-disk" => startup_disk::apply_field(key, value),
        "sharing" => sharing_pane::apply_field(key, value),
        other => account_panes::apply_field(other, key, value),
    }
}

pub fn known_section(section: &str) -> bool {
    ITEMS.iter().any(|item| item.section == section)
        || matches!(
            section,
            "family"
                | "icloud"
                | "passwords"
                | "internet-accounts"
                | "game-center"
                | "wallet"
                | "headphones"
                | "game-controllers"
                | "cds-dvds"
                | "coverage"
                | "transfer-reset"
                | "follow-up"
                | "classroom"
                | "class-progress"
                | "home"
        )
}

/// Format one catalog row for CLI / docs.
pub fn format_item(item: &CatalogItem) -> String {
    let access = match item.access {
        Access::Set => "SET",
        Access::Get => "GET",
    };
    let secret = if item.sensitive { "  sensitive" } else { "" };
    format!(
        "{}/{}/{}  {}  {}{}",
        item.section, item.subsection, item.key, item.label, access, secret
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_is_sensitive_get() {
        let serial = find("general", "serial").expect("serial in catalog");
        assert_eq!(serial.subsection, "about");
        assert_eq!(serial.access, Access::Get);
        assert!(serial.sensitive);
        assert_eq!(mask_secret("FVFG2SSQQ6LT"), "••••••••");
    }

    #[test]
    fn touch_id_toggles_are_not_sensitive() {
        for key in [
            "unlock",
            "applepay",
            "stores",
            "autofill",
            "fast-user-switching",
            "apple-watch",
        ] {
            let item = find("touch-id", key).expect(key);
            assert!(!item.sensitive, "{key} is on/off, not a secret");
            assert_eq!(item.access, Access::Set);
        }
        assert!(find("touch-id", "new-password").unwrap().sensitive);
    }

    #[test]
    fn appearance_writes_are_set() {
        assert_eq!(find("appearance", "accent").unwrap().access, Access::Set);
        assert_eq!(find("appearance", "highlight").unwrap().subsection, "color");
    }

    #[test]
    fn keyboard_shortcut_prefix_resolves() {
        let item = find("keyboard", "shortcut:36").expect("shortcut prefix");
        assert_eq!(item.access, Access::Set);
        assert_eq!(item.subsection, "shortcuts");
    }

    #[test]
    fn privacy_grant_keys_resolve() {
        let grant = find("privacy", "grant:kTCCServiceCamera:com.foo").expect("grant prefix");
        assert_eq!(grant.access, Access::Set);
        assert_eq!(find("privacy", "add:camera").unwrap().subsection, "Camera");
        assert_eq!(
            find("privacy", "reset:kTCCServiceCamera:com.foo")
                .unwrap()
                .access,
            Access::Set
        );
        assert_eq!(
            find("privacy", "remove:kTCCServiceCamera:com.foo")
                .unwrap()
                .access,
            Access::Set
        );
        assert_eq!(
            find("privacy", "gatekeeper").unwrap().label,
            "Allow applications from"
        );
        let location = find("privacy", "location:com.apple.Safari").expect("location prefix");
        assert_eq!(location.access, Access::Set);
        assert_eq!(
            find("privacy", "location-enabled").unwrap().access,
            Access::Set
        );
    }

    #[test]
    fn unknown_section_apply_is_unsupported() {
        assert!(apply("not-a-pane", "x", "y").is_err());
    }

    #[test]
    fn set_keys_are_kebab_or_prefix() {
        for item in all() {
            if item.access != Access::Set {
                continue;
            }
            let key = item.key;
            assert!(
                key.chars()
                    .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == ':'),
                "SET key {key} is not kebab/prefix"
            );
            assert!(
                !key.chars().all(|ch| ch.is_ascii_digit()),
                "SET key {key} leaks a store ordinal"
            );
        }
    }

    #[test]
    fn set_keys_are_not_leftover_proto_fixed() {
        let proto = include_str!("../../../src/main.rs");
        let skip = [
            "grant",
            "revoke",
            "shortcut",
            "combo",
            "app",
            "visible",
            "dims-lock-screen",
            "hide-badges",
            "schedule",
            "category",
            "learn-from",
            "show-suggestions",
            "default-output",
            "default-input",
            "delete-fingerprint",
            "rename-fingerprint",
            "apple-watch",
            "allow-admin",
            "full-name",
            "picture-suggestion",
            "picture-emoji",
            "picture-monogram",
            "picture-memoji",
            "picture-photos",
            "picture",
            "remove",
            "share",
            "connect",
            "disconnect",
            "password-unset",
            "play-alert",
            "add:photos",
            "add:camera",
            "add:home",
            "add:focus",
        ];
        let mut leftovers = Vec::new();
        for item in all() {
            if item.access != Access::Set {
                continue;
            }
            if skip.contains(&item.key) || item.key.contains(':') {
                continue;
            }
            if all().iter().any(|other| other.key == item.key && other.access == Access::Get) {
                continue;
            }
            let needles = [
                format!("live(\n            \"{}\"", item.key),
                format!("live(\"{}\"", item.key),
                format!("            \"{}\",", item.key),
            ];
            let mut saw_field = false;
            let mut saw_writable = false;
            for needle in &needles {
                let mut rest = proto;
                while let Some(pos) = rest.find(needle.as_str()) {
                    saw_field = true;
                    // Clamp to a UTF-8 boundary: the proto contains
                    // multi-byte labels ("—"), and a raw byte slice panics.
                    let end = rest.len().min(pos + 480);
                    let end = (pos..=end)
                        .rev()
                        .find(|index| rest.is_char_boundary(*index))
                        .unwrap_or(pos);
                    let window = &rest[pos..end];
                    if window.contains("Kind::Toggle")
                        || window.contains("Kind::Cycle")
                        || window.contains("Kind::Text")
                        || window.contains("Kind::Action")
                        || window.contains("Kind::File")
                    {
                        saw_writable = true;
                    }
                    rest = &rest[pos + needle.len()..];
                }
            }
            if saw_field && !saw_writable {
                leftovers.push(item.key);
            }
        }
        assert!(
            leftovers.is_empty(),
            "SET keys leftover Kind::Fixed in proto: {leftovers:?}"
        );
    }

    #[test]
    fn set_keys_appear_in_ss2_and_proto() {
        let proto = include_str!("../../../src/main.rs");
        let cli = include_str!("../../ss2/src/main.rs");
        let skip = [
            "disconnect",
            "password-unset",
            "play-alert",
            "auth",
            "new-password",
            "verify",
            "password",
            "include",
            "index",
            "enabled",
            "add-name",
            "add-full-name",
            "add-password",
            "add-admin",
            "picture-camera",
            "dims-lock-screen",
            "schedule",
            "connect",
            "revoke",
            "advertising-acknowledge-consent",
            // CLI-only maintenance action; Settings has no restore control.
            "tcc-restore",
        ];
        let mut missing_proto = Vec::new();
        let mut missing_cli = Vec::new();
        for item in all() {
            if item.access != Access::Set {
                continue;
            }
            if skip.contains(&item.key) || item.key.contains(':') {
                continue;
            }
            if PREFIX_KEYS.iter().any(|(_, _, catalog_key)| *catalog_key == item.key) {
                continue;
            }
            if crate::apple_account::SERVICES
                .iter()
                .any(|(id, ..)| *id == item.key)
            {
                continue;
            }
            if !cli.contains(item.key) {
                missing_cli.push(item.key);
            }
            let in_proto = proto.contains(&format!("\"{}\"", item.key))
                || proto.contains(&format!("\"{}\",", item.key));
            if !in_proto {
                missing_proto.push(item.key);
            }
        }
        assert!(
            missing_cli.is_empty(),
            "SET keys missing from ss2: {missing_cli:?}"
        );
        assert!(
            missing_proto.is_empty(),
            "SET keys missing from proto: {missing_proto:?}"
        );
    }

    #[test]
    fn gated_writes_stay_get() {
        assert_eq!(find("airdrop-handoff", "discoverable").unwrap().access, Access::Get);
        assert_eq!(
            find("airdrop-handoff", "iphone-widgets").unwrap().access,
            Access::Get
        );
        assert_eq!(
            find("airdrop-handoff", "airplay-receiver").unwrap().access,
            Access::Get
        );
        assert_eq!(find("airdrop-handoff", "handoff").unwrap().access, Access::Set);
        assert_eq!(find("login-items", "open-at-login").unwrap().access, Access::Get);
        assert_eq!(find("login-items", "background").unwrap().access, Access::Get);
        assert_eq!(
            find("keyboard", "modifier-caps-lock").unwrap().access,
            Access::Get
        );
        assert_eq!(find("keyboard", "combo:52").unwrap().access, Access::Set);
    }
}
