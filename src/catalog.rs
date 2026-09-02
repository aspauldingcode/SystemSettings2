use slint::{Color, ModelRc, SharedString, VecModel};

use crate::{SettingGroup, SettingRow, SidebarItem};

pub struct Page {
    pub title: SharedString,
    pub icon_kind: SharedString,
    pub icon_bg: Color,
    pub kind: SharedString,
    pub groups: ModelRc<SettingGroup>,
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb_u8(r, g, b)
}

fn s(text: &str) -> SharedString {
    SharedString::from(text)
}

fn row(label: &str, detail: &str, kind: &str) -> SettingRow {
    SettingRow {
        label: s(label),
        detail: s(detail),
        row_kind: s(kind),
    }
}

fn chevron(label: &str) -> SettingRow {
    row(label, "", "chevron")
}

fn chevron_value(label: &str, detail: &str) -> SettingRow {
    row(label, detail, "chevron")
}

fn toggle(label: &str, on: bool) -> SettingRow {
    row(label, "", if on { "toggle-on" } else { "toggle-off" })
}

fn value(label: &str, detail: &str) -> SettingRow {
    row(label, detail, "value")
}

fn rows(items: Vec<SettingRow>) -> ModelRc<SettingRow> {
    ModelRc::new(VecModel::from(items))
}

fn groups(pages: Vec<Vec<SettingRow>>) -> ModelRc<SettingGroup> {
    ModelRc::new(VecModel::from(
        pages
            .into_iter()
            .map(|items| SettingGroup { rows: rows(items) })
            .collect::<Vec<_>>(),
    ))
}

fn page(title: &str, icon_kind: &str, icon_bg: Color, kind: &str, page_groups: Vec<Vec<SettingRow>>) -> Page {
    Page {
        title: s(title),
        icon_kind: s(icon_kind),
        icon_bg,
        kind: s(kind),
        groups: groups(page_groups),
    }
}

pub fn sidebar_items() -> ModelRc<SidebarItem> {
    let blue = rgb(0, 122, 255);
    let items = vec![
        item("wifi", "Wi-Fi", "wifi", blue),
        item("bluetooth", "Bluetooth", "bluetooth", blue),
        item("network", "Network", "network", blue),
        item("notifications", "Notifications", "bell", rgb(255, 59, 48)),
        item("sound", "Sound", "speaker", rgb(255, 45, 85)),
        item("focus", "Focus", "moon", rgb(88, 86, 214)),
        item("screen-time", "Screen Time", "hourglass", rgb(88, 86, 214)),
        item("general", "General", "gear", rgb(142, 142, 147)),
        item("appearance", "Appearance", "appearance", rgb(0, 122, 255)),
        item("accessibility", "Accessibility", "access", blue),
        item("control-center", "Control Center", "sliders", rgb(142, 142, 147)),
        item("siri", "Siri & Spotlight", "sparkle", rgb(48, 48, 52)),
        item("privacy", "Privacy & Security", "lock", blue),
        item("desktop", "Desktop & Dock", "desktop", rgb(90, 90, 96)),
        item("displays", "Displays", "display", blue),
        item("wallpaper", "Wallpaper", "wallpaper", rgb(50, 173, 230)),
        item("battery", "Battery", "battery", rgb(48, 209, 88)),
        item("users", "Users & Groups", "users", rgb(142, 142, 147)),
    ];
    ModelRc::new(VecModel::from(items))
}

fn item(id: &str, title: &str, icon_kind: &str, icon_bg: Color) -> SidebarItem {
    SidebarItem {
        id: s(id),
        title: s(title),
        icon_kind: s(icon_kind),
        icon_bg,
    }
}

pub fn page_for(id: &str) -> Page {
    let blue = rgb(0, 122, 255);
    match id {
        "account" => page(
            "Apple Account",
            "person",
            rgb(199, 199, 204),
            "account",
            vec![
                vec![
                    chevron("Name, Phone, Email"),
                    chevron("Password & Security"),
                    chevron("Payment & Shipping"),
                ],
                vec![chevron("iCloud"), chevron("Media & Purchases")],
            ],
        ),
        "bluetooth" => page(
            "Bluetooth",
            "bluetooth",
            blue,
            "standard",
            vec![
                vec![toggle("Bluetooth", true), chevron("Details")],
                vec![
                    chevron_value("Magic Keyboard", "Connected"),
                    chevron_value("Magic Trackpad", "Not Connected"),
                ],
            ],
        ),
        "network" => page(
            "Network",
            "network",
            blue,
            "standard",
            vec![
                vec![
                    chevron_value("Wi-Fi", "Connected"),
                    chevron("Ethernet"),
                    chevron("VPN"),
                    chevron("Firewall"),
                ],
                vec![chevron("Other Services"), chevron("Advanced…")],
            ],
        ),
        "notifications" => page(
            "Notifications",
            "bell",
            rgb(255, 59, 48),
            "standard",
            vec![
                vec![
                    toggle("Show Previews", true),
                    chevron_value("Notification Center", "On"),
                ],
                vec![
                    chevron("Lock Screen"),
                    chevron("Banners"),
                    chevron("Sounds"),
                ],
            ],
        ),
        "sound" => page(
            "Sound",
            "speaker",
            rgb(255, 45, 85),
            "standard",
            vec![
                vec![
                    chevron_value("Output", "MacBook Speakers"),
                    chevron_value("Input", "MacBook Microphone"),
                ],
                vec![
                    toggle("Play sound on startup", true),
                    toggle("Play user interface sound effects", true),
                ],
            ],
        ),
        "focus" => page(
            "Focus",
            "moon",
            rgb(88, 86, 214),
            "standard",
            vec![
                vec![
                    chevron("Do Not Disturb"),
                    chevron("Work"),
                    chevron("Personal"),
                    chevron("Sleep"),
                ],
                vec![chevron("Focus Status"), chevron("Share Across Devices")],
            ],
        ),
        "screen-time" => page(
            "Screen Time",
            "hourglass",
            rgb(88, 86, 214),
            "standard",
            vec![
                vec![toggle("Screen Time", false)],
                vec![
                    chevron("App Limits"),
                    chevron("Downtime"),
                    chevron("Always Allowed"),
                    chevron("Communication Limits"),
                ],
            ],
        ),
        "general" => page(
            "General",
            "gear",
            rgb(142, 142, 147),
            "standard",
            vec![
                vec![
                    chevron("About"),
                    chevron("Software Update"),
                    chevron("Storage"),
                    chevron("AppleCare & Warranty"),
                ],
                vec![
                    chevron("AirDrop & Handoff"),
                    chevron("Login Items & Extensions"),
                    chevron("Language & Region"),
                    chevron("Date & Time"),
                    chevron("Sharing"),
                    chevron("Transfer or Reset"),
                ],
            ],
        ),
        "appearance" => page(
            "Appearance",
            "appearance",
            blue,
            "appearance",
            vec![
                vec![
                    chevron_value("Accent Color", "Multicolor"),
                    chevron_value("Highlight Color", "Accent Color"),
                ],
                vec![
                    chevron_value("Sidebar icon size", "Medium"),
                    toggle("Allow wallpaper tinting in windows", true),
                    toggle("Show scroll bars", true),
                ],
            ],
        ),
        "accessibility" => page(
            "Accessibility",
            "access",
            blue,
            "standard",
            vec![
                vec![
                    chevron("VoiceOver"),
                    chevron("Zoom"),
                    chevron("Display"),
                    chevron("Spoken Content"),
                ],
                vec![
                    chevron("Voice Control"),
                    chevron("Keyboard"),
                    chevron("Pointer Control"),
                ],
            ],
        ),
        "control-center" => page(
            "Control Center",
            "sliders",
            rgb(142, 142, 147),
            "standard",
            vec![
                vec![
                    chevron_value("Wi-Fi", "Show in Menu Bar"),
                    chevron_value("Bluetooth", "Show in Menu Bar"),
                    chevron_value("Focus", "Show When Active"),
                    chevron_value("Sound", "Always Show in Menu Bar"),
                ],
                vec![chevron("Other Modules"), chevron("Menu Bar Only")],
            ],
        ),
        "siri" => page(
            "Siri & Spotlight",
            "sparkle",
            rgb(48, 48, 52),
            "standard",
            vec![
                vec![toggle("Ask Siri", false), chevron("Siri Suggestions")],
                vec![
                    chevron("Spotlight Search Results"),
                    chevron("Search Privacy"),
                ],
            ],
        ),
        "privacy" => page(
            "Privacy & Security",
            "lock",
            blue,
            "standard",
            vec![
                vec![
                    chevron("Location Services"),
                    chevron("Contacts"),
                    chevron("Calendars"),
                    chevron("Photos"),
                    chevron("Microphone"),
                    chevron("Camera"),
                ],
                vec![
                    chevron("Analytics & Improvements"),
                    chevron("Apple Advertising"),
                    chevron("FileVault"),
                    chevron("Lockdown Mode"),
                ],
            ],
        ),
        "desktop" => page(
            "Desktop & Dock",
            "desktop",
            rgb(90, 90, 96),
            "standard",
            vec![
                vec![
                    chevron_value("Dock size", "Medium"),
                    toggle("Magnification", false),
                    chevron_value("Position on screen", "Bottom"),
                    toggle("Automatically hide and show the Dock", false),
                ],
                vec![
                    toggle("Show recent applications in Dock", true),
                    chevron("Hot Corners…"),
                ],
            ],
        ),
        "displays" => page(
            "Displays",
            "display",
            blue,
            "standard",
            vec![
                vec![
                    chevron_value("Resolution", "Default"),
                    chevron_value("Brightness", "Automatic"),
                    toggle("True Tone", true),
                ],
                vec![chevron("Night Shift"), chevron("Advanced…")],
            ],
        ),
        "wallpaper" => page(
            "Wallpaper",
            "wallpaper",
            rgb(50, 173, 230),
            "standard",
            vec![
                vec![
                    chevron_value("Current", "Dynamic Sequoia"),
                    toggle("Show as screen saver", true),
                ],
                vec![chevron("Aerials"), chevron("Pictures"), chevron("Colors")],
            ],
        ),
        "battery" => page(
            "Battery",
            "battery",
            rgb(48, 209, 88),
            "standard",
            vec![
                vec![
                    value("Battery Health", "Normal"),
                    toggle("Optimized Battery Charging", true),
                ],
                vec![
                    chevron("Low Power Mode"),
                    chevron("Options…"),
                    chevron("Battery Usage"),
                ],
            ],
        ),
        "users" => page(
            "Users & Groups",
            "users",
            rgb(142, 142, 147),
            "standard",
            vec![
                vec![chevron_value("Current User", "Administrator")],
                vec![chevron("Add User…"), chevron("Login Options")],
            ],
        ),
        _ => page(
            "Wi-Fi",
            "wifi",
            blue,
            "standard",
            vec![
                vec![toggle("Wi-Fi", true), chevron_value("Network Name", "Home")],
                vec![
                    chevron("Details…"),
                    chevron("Known Networks"),
                    chevron("Advanced…"),
                ],
            ],
        ),
    }
}
