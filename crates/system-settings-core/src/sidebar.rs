//! Live System Settings sidebar on Tahoe 26.5.1 (25F80).
//!
//! Order is `Sidebar124.plist`: `ordered_content` stays in plist order;
//! `sortable_content` is shown alphabetically by Settings English (AX
//! 2026-09-04 / `artifacts/view-dumps/boot-1788435151-swiftui.txt`).
//! Hardware-absent rows (VPN, Classroom, Headphones, …) stay in this list
//! so clients match the catalog, not only the current machine.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarPane {
    pub id: &'static str,
    pub title: &'static str,
}

pub const SIDEBAR: &[SidebarPane] = &[
    SidebarPane {
        id: "apple-account",
        title: "Apple Account",
    },
    SidebarPane {
        id: "family",
        title: "Family",
    },
    SidebarPane {
        id: "follow-up",
        title: "Follow-up",
    },
    SidebarPane {
        id: "wifi",
        title: "Wi-Fi",
    },
    SidebarPane {
        id: "bluetooth",
        title: "Bluetooth",
    },
    SidebarPane {
        id: "network",
        title: "Network",
    },
    SidebarPane {
        id: "vpn",
        title: "VPN",
    },
    SidebarPane {
        id: "battery",
        title: "Battery",
    },
    SidebarPane {
        id: "class-progress",
        title: "Class Progress",
    },
    SidebarPane {
        id: "classroom",
        title: "Classroom",
    },
    SidebarPane {
        id: "general",
        title: "General",
    },
    SidebarPane {
        id: "accessibility",
        title: "Accessibility",
    },
    SidebarPane {
        id: "appearance",
        title: "Appearance",
    },
    SidebarPane {
        id: "siri",
        title: "Apple Intelligence & Siri",
    },
    SidebarPane {
        id: "desktop-dock",
        title: "Desktop & Dock",
    },
    SidebarPane {
        id: "displays",
        title: "Displays",
    },
    SidebarPane {
        id: "menu-bar",
        title: "Menu Bar",
    },
    SidebarPane {
        id: "spotlight",
        title: "Spotlight",
    },
    SidebarPane {
        id: "wallpaper",
        title: "Wallpaper",
    },
    SidebarPane {
        id: "notifications",
        title: "Notifications",
    },
    SidebarPane {
        id: "sound",
        title: "Sound",
    },
    SidebarPane {
        id: "focus",
        title: "Focus",
    },
    SidebarPane {
        id: "screen-time",
        title: "Screen Time",
    },
    SidebarPane {
        id: "lock-screen",
        title: "Lock Screen",
    },
    SidebarPane {
        id: "privacy",
        title: "Privacy & Security",
    },
    SidebarPane {
        id: "touch-id",
        title: "Touch ID & Password",
    },
    SidebarPane {
        id: "users-groups",
        title: "Users & Groups",
    },
    SidebarPane {
        id: "internet-accounts",
        title: "Internet Accounts",
    },
    SidebarPane {
        id: "game-center",
        title: "Game Center",
    },
    SidebarPane {
        id: "icloud",
        title: "iCloud",
    },
    SidebarPane {
        id: "wallet",
        title: "Wallet & Apple Pay",
    },
    SidebarPane {
        id: "passwords",
        title: "Passwords",
    },
    SidebarPane {
        id: "headphones",
        title: "Headphones",
    },
    SidebarPane {
        id: "keyboard",
        title: "Keyboard",
    },
    SidebarPane {
        id: "mouse",
        title: "Mouse",
    },
    SidebarPane {
        id: "trackpad",
        title: "Trackpad",
    },
    SidebarPane {
        id: "game-controllers",
        title: "Game Controllers",
    },
    SidebarPane {
        id: "cds-dvds",
        title: "CDs & DVDs",
    },
    SidebarPane {
        id: "printers",
        title: "Printers & Scanners",
    },
    SidebarPane {
        id: "home",
        title: "Home",
    },
];

pub fn title(id: &str) -> &'static str {
    SIDEBAR
        .iter()
        .find(|pane| pane.id == id)
        .map(|pane| pane.title)
        .unwrap_or("—")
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
                "passwords",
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
    }
}
