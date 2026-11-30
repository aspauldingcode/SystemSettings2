//! Live System Settings sidebar on Tahoe 26.5.1 (25F80).
//!
//! Groups are `Sidebar124.plist` sections. `ordered_content` stays in plist
//! order; group 4 `sortable_content` is Settings English A–Z after General
//! (AX 2026-09-04). Hardware-absent rows stay in [`SIDEBAR`] so `ss2` /
//! catalog match — proto calls [`shown`] so the nav matches live Settings
//! on this Mac (no Follow-up / VPN / Classroom / Mouse / … when absent).
//!
//! General `hosted_bundles` (About, AutoFill & Passwords, …) are **not**
//! sidebar rows. Third-party catch-all panes (Wawona, …) are not shipped.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarPane {
    pub id: &'static str,
    pub title: &'static str,
    /// `Sidebar124.plist` group index (0 = Apple Account / Family).
    pub group: u8,
}

const fn pane(id: &'static str, title: &'static str, group: u8) -> SidebarPane {
    SidebarPane { id, title, group }
}

pub const SIDEBAR: &[SidebarPane] = &[
    pane("apple-account", "Apple Account", 0),
    pane("family", "Family", 0),
    pane("follow-up", "Follow-up", 1),
    pane("wifi", "Wi-Fi", 2),
    pane("bluetooth", "Bluetooth", 2),
    pane("network", "Network", 2),
    pane("vpn", "VPN", 2),
    pane("battery", "Battery", 2),
    pane("class-progress", "Class Progress", 3),
    pane("classroom", "Classroom", 3),
    pane("general", "General", 4),
    pane("accessibility", "Accessibility", 4),
    pane("appearance", "Appearance", 4),
    pane("siri", "Apple Intelligence & Siri", 4),
    pane("desktop-dock", "Desktop & Dock", 4),
    pane("displays", "Displays", 4),
    pane("menu-bar", "Menu Bar", 4),
    pane("spotlight", "Spotlight", 4),
    pane("wallpaper", "Wallpaper", 4),
    pane("notifications", "Notifications", 5),
    pane("sound", "Sound", 5),
    pane("focus", "Focus", 5),
    pane("screen-time", "Screen Time", 5),
    pane("lock-screen", "Lock Screen", 6),
    pane("privacy", "Privacy & Security", 6),
    pane("touch-id", "Touch ID & Password", 6),
    pane("users-groups", "Users & Groups", 6),
    pane("internet-accounts", "Internet Accounts", 7),
    pane("game-center", "Game Center", 7),
    pane("icloud", "iCloud", 7),
    pane("wallet", "Wallet & Apple Pay", 7),
    pane("headphones", "Headphones", 8),
    pane("keyboard", "Keyboard", 8),
    pane("mouse", "Mouse", 8),
    pane("trackpad", "Trackpad", 8),
    pane("game-controllers", "Game Controllers", 8),
    pane("cds-dvds", "CDs & DVDs", 8),
    pane("printers", "Printers & Scanners", 8),
    pane("home", "Home", 9),
];

pub fn title(id: &str) -> &'static str {
    SIDEBAR
        .iter()
        .find(|pane| pane.id == id)
        .map(|pane| pane.title)
        .unwrap_or("—")
}

pub fn group(id: &str) -> Option<u8> {
    SIDEBAR
        .iter()
        .find(|pane| pane.id == id)
        .map(|pane| pane.group)
}

/// Whether live Settings would show this row on the current Mac.
pub fn shown(id: &str) -> bool {
    match id {
        "follow-up" => present(crate::account_panes::follow_up()),
        "vpn" => vpn_shown(),
        "class-progress" => present(crate::account_panes::class_progress()),
        "classroom" => present(crate::account_panes::classroom()),
        "headphones" => present(crate::account_panes::headphones()),
        "mouse" => crate::mouse::attached(),
        "game-controllers" => present(crate::account_panes::game_controllers()),
        "cds-dvds" => present(crate::account_panes::cds_dvds()),
        "home" => present(crate::account_panes::home()),
        _ => SIDEBAR.iter().any(|pane| pane.id == id),
    }
}

fn present(result: crate::Result<crate::account_panes::Presence>) -> bool {
    result.map(|p| p.present).unwrap_or(false)
}

fn vpn_shown() -> bool {
    crate::vpn::get()
        .map(|status| !status.configurations.is_empty() || !status.providers.is_empty())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_matches_live_settings_order() {
        let ids: Vec<_> = SIDEBAR.iter().map(|pane| pane.id).collect();
        assert_eq!(
            ids,
            vec![
                "apple-account",
                "family",
                "follow-up",
                "wifi",
                "bluetooth",
                "network",
                "vpn",
                "battery",
                "class-progress",
                "classroom",
                "general",
                "accessibility",
                "appearance",
                "siri",
                "desktop-dock",
                "displays",
                "menu-bar",
                "spotlight",
                "wallpaper",
                "notifications",
                "sound",
                "focus",
                "screen-time",
                "lock-screen",
                "privacy",
                "touch-id",
                "users-groups",
                "internet-accounts",
                "game-center",
                "icloud",
                "wallet",
                "headphones",
                "keyboard",
                "mouse",
                "trackpad",
                "game-controllers",
                "cds-dvds",
                "printers",
                "home",
            ]
        );
        assert_eq!(title("siri"), "Apple Intelligence & Siri");
        assert_eq!(title("menu-bar"), "Menu Bar");
        assert_eq!(title("icloud"), "iCloud");
        assert_eq!(group("apple-account"), Some(0));
        assert_eq!(group("wifi"), Some(2));
        assert_eq!(group("general"), Some(4));
        assert_eq!(group("notifications"), Some(5));
        assert_eq!(group("touch-id"), Some(6));
        assert_eq!(group("keyboard"), Some(8));
        assert!(!ids.contains(&"passwords"));
    }
}
