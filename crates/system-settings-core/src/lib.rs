//! macOS settings engine. Clients (Slint, CLI, C ABI) call this crate.
//! Behavior never lives in a GUI.

pub mod accessibility;
pub mod account_panes;
pub mod airdrop;
pub mod appearance;
pub mod apple_account;
pub mod battery;
pub mod bluetooth;
mod cabi;
mod corewlan;
pub mod date_time;
pub mod desktop_dock;
pub mod displays;
mod error;
pub mod focus;
pub mod general;
pub mod inject;
pub mod keyboard;
pub mod language_region;
pub mod lock_screen;
pub mod login_items;
pub mod menu_bar;
pub mod mouse;
pub mod network;
pub mod notifications;
mod notify;
mod prefs;
pub mod printers;
pub mod privacy;
pub mod profiles;
pub mod screen_time;
mod sharing;
pub mod sharing_pane;
pub mod sip;
pub mod siri;
mod skylight;
pub mod software_update;
pub mod sound;
pub mod spotlight;
pub mod startup_disk;
pub mod storage;
pub mod time_machine;
pub mod touch_id;
pub mod trackpad;
mod user_store;
pub mod users_groups;
pub mod vpn;
pub mod wallpaper;
pub mod wifi;

pub use appearance::{
    AccentColor, Appearance, GlassStyle, IconStyle, IconTheme, ScrollBarClick, ScrollBars,
    SidebarIconSize, Theme,
};
pub use error::{Error, Result};
pub use general::{About, General, HostedPane};
pub use inject::{can_inject, launch_settings_with_hook};
pub use sip::{sip_status, SipStatus};
pub use wallpaper::{ClockAppearance, Placement, ScreenSaverMode, WallpaperStatus};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static APPEARANCE_LOCK: Mutex<()> = Mutex::new(());
    static WALLPAPER_LOCK: Mutex<()> = Mutex::new(());
    static WIFI_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn stores_match_settings_keys() {
        assert_eq!(wallpaper::parse_idle_seconds("20m"), 1200);
        assert_eq!(wallpaper::parse_idle_seconds("never"), 0);
        assert_eq!(wallpaper::parse_idle_seconds("1h"), 3600);
        assert_eq!(
            appearance::highlight_label("0.752941 0.964706 0.678431 Green"),
            "green"
        );
        assert_eq!(
            appearance::highlight_label("0.2039 0.3294 0.5411 1.00"),
            "blue"
        );
        assert!(wallpaper::apply_field("desktop", "/tmp/ss2-missing-wallpaper.png").is_err());
        assert!(profiles::apply_field("install", "/tmp/ss2-missing.mobileconfig").is_err());
    }

    #[test]
    fn sip_readable() {
        let s = sip_status();
        assert!(s.config != 0 || !s.disabled);
    }

    #[test]
    fn skylight_matches_prefs_theme() {
        let _g = APPEARANCE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let a = appearance::get().expect("appearance get");
        match a.theme {
            Theme::Dark => assert_eq!(crate::skylight::appearance_is_dark(), Some(true)),
            Theme::Light => assert_eq!(crate::skylight::appearance_is_dark(), Some(false)),
            Theme::Auto => {}
        }
    }

    #[test]
    fn appearance_matches_trapped_defaults() {
        let _g = APPEARANCE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let a = appearance::get().expect("appearance get");
        // Restored after Purple probe: Blue + Light + Clear glass.
        assert_eq!(a.accent, AccentColor::Blue);
        assert_eq!(a.theme, Theme::Light);
        assert_eq!(a.glass, GlassStyle::Clear);
        assert_eq!(a.icon_style, IconStyle::Tinted);
        assert_eq!(a.icon_theme, IconTheme::Auto);
        assert_eq!(a.icon_tint, "Other");
        assert_eq!(a.sidebar, SidebarIconSize::Medium);
        assert!(a.wallpaper_tint);
        assert_eq!(a.scroll_bars, ScrollBars::Automatic);
        assert_eq!(a.scroll_click, ScrollBarClick::NextPage);
    }

    #[test]
    fn appearance_roundtrip_restores_home() {
        let _g = APPEARANCE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use appearance::*;
        set_accent(AccentColor::Orange).expect("orange");
        assert_eq!(get().unwrap().accent, AccentColor::Orange);
        set_accent(AccentColor::Yellow).expect("yellow");
        assert_eq!(get().unwrap().accent, AccentColor::Yellow);
        set_accent(AccentColor::Green).expect("green");
        assert_eq!(get().unwrap().accent, AccentColor::Green);
        set_accent(AccentColor::Blue).expect("blue");
        assert_eq!(get().unwrap().accent, AccentColor::Blue);

        set_sidebar(SidebarIconSize::Small).expect("small");
        assert_eq!(get().unwrap().sidebar, SidebarIconSize::Small);
        set_sidebar(SidebarIconSize::Large).expect("large");
        assert_eq!(get().unwrap().sidebar, SidebarIconSize::Large);
        set_sidebar(SidebarIconSize::Medium).expect("medium");
        assert_eq!(get().unwrap().sidebar, SidebarIconSize::Medium);

        set_wallpaper_tint(false).expect("tint off");
        assert!(!get().unwrap().wallpaper_tint);
        set_wallpaper_tint(true).expect("tint on");
        assert!(get().unwrap().wallpaper_tint);

        set_scroll_bars(ScrollBars::WhenScrolling).expect("when");
        assert_eq!(get().unwrap().scroll_bars, ScrollBars::WhenScrolling);
        set_scroll_bars(ScrollBars::Always).expect("always");
        assert_eq!(get().unwrap().scroll_bars, ScrollBars::Always);
        set_scroll_bars(ScrollBars::Automatic).expect("auto");
        assert_eq!(get().unwrap().scroll_bars, ScrollBars::Automatic);

        set_scroll_click(ScrollBarClick::JumpToSpot).expect("jump");
        assert_eq!(get().unwrap().scroll_click, ScrollBarClick::JumpToSpot);
        set_scroll_click(ScrollBarClick::NextPage).expect("page");
        assert_eq!(get().unwrap().scroll_click, ScrollBarClick::NextPage);

        set_icon_tint("Red").expect("tint red");
        assert_eq!(get().unwrap().icon_tint, "Red");
        set_icon_tint("Other").expect("tint other");
        assert_eq!(get().unwrap().icon_tint, "Other");

        let green = "0.752941 0.964706 0.678431 Green";
        set_highlight(green).expect("hl");
        assert!(
            get().unwrap().highlight.contains("Green")
                || get().unwrap().highlight.contains("0.752")
        );
        set_highlight("0.2039 0.3294 0.5411 1.00").expect("hl home");

        set_theme(Theme::Dark).expect("dark");
        assert_eq!(get().unwrap().theme, Theme::Dark);
        if let Some(dark) = crate::skylight::appearance_is_dark() {
            assert!(dark, "SkyLight still light after set_theme Dark");
        }
        set_theme(Theme::Light).expect("light");
        assert_eq!(get().unwrap().theme, Theme::Light);
        if let Some(dark) = crate::skylight::appearance_is_dark() {
            assert!(!dark, "SkyLight still dark after set_theme Light");
        }
    }

    #[test]
    fn wallpaper_all_spaces_on_this_host() {
        let _g = WALLPAPER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let w = wallpaper::status().expect("wallpaper index");
        assert!(w.show_on_all_spaces, "host Index.plist is allDisplays");
        assert!(w.desktop.is_some());
        assert_eq!(w.placement, Placement::Crop);
        assert_eq!(w.screen_saver_idle_seconds, 1200, "After 20 minutes");
        assert_eq!(w.screen_saver_mode, wallpaper::ScreenSaverMode::Custom);
        assert!(w.idle.is_some(), "custom saver must have an idle choice");
        assert_eq!(w.clock.font, "soft");
        assert_eq!(w.clock.weight, 361);
    }

    #[test]
    fn wallpaper_roundtrip_restores_home() {
        let _g = WALLPAPER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use std::path::Path;
        use wallpaper::*;
        let home = status().expect("home");
        let desktop = home
            .desktop
            .as_deref()
            .and_then(|u| u.strip_prefix("file://"))
            .map(Path::new)
            .expect("desktop path");
        let idle = home
            .idle
            .as_deref()
            .and_then(|u| u.strip_prefix("file://"))
            .map(Path::new)
            .expect("idle path");
        if !desktop.is_file() || !idle.is_file() {
            eprintln!(
                "skipping destructive wallpaper roundtrip: home image missing (desktop={}, idle={})",
                desktop.display(),
                idle.display()
            );
            return;
        }

        set_screen_saver_idle_seconds(0).expect("never");
        assert_eq!(screen_saver_idle_seconds().unwrap(), 0);
        set_screen_saver_idle_seconds(1200).expect("20m");
        assert_eq!(screen_saver_idle_seconds().unwrap(), 1200);

        set_screen_saver_mode(ScreenSaverMode::Automatic).expect("auto");
        let auto = status().unwrap();
        assert_eq!(auto.screen_saver_mode, ScreenSaverMode::Automatic);
        assert!(auto.idle.is_none());
        set_screen_saver_mode(ScreenSaverMode::Custom).expect("custom");
        apply_desktop_and_idle(desktop, idle, "crop").expect("restore images");
        let back = status().unwrap();
        assert_eq!(back.screen_saver_mode, ScreenSaverMode::Custom);
        let idle_name = idle
            .file_name()
            .and_then(|n| n.to_str())
            .expect("idle file name");
        assert!(
            back.idle.as_deref().is_some_and(|u| u.contains(idle_name)),
            "idle should restore to {}",
            idle.display()
        );

        set_placement(Placement::Fit).expect("fit");
        assert_eq!(status().unwrap().placement, Placement::Fit);
        set_placement(Placement::Crop).expect("crop");
        assert_eq!(status().unwrap().placement, Placement::Crop);

        let imported = import_photo(desktop).expect("import");
        assert!(imported.is_file());

        assert!(matches!(
            set_show_on_all_spaces(false),
            Err(Error::Unsupported(_))
        ));
        assert!(matches!(
            set_large_clock("never"),
            Err(Error::Unsupported(_))
        ));
        assert!(matches!(
            set_clock_appearance("soft", 361),
            Err(Error::Unsupported(_))
        ));

        apply_desktop_and_idle(desktop, idle, "crop").expect("home images");
        set_screen_saver_idle_seconds(1200).expect("home delay");
        let done = status().unwrap();
        assert_eq!(done.screen_saver_idle_seconds, 1200);
        assert_eq!(done.placement, Placement::Crop);
        assert_eq!(done.screen_saver_mode, ScreenSaverMode::Custom);
    }

    #[test]
    fn general_hub_lists_live_ax_children() {
        let titles: Vec<&str> = general::hosted_panes().iter().map(|p| p.title).collect();
        assert_eq!(
            titles,
            [
                "About",
                "Software Update",
                "Storage",
                "AppleCare & Warranty",
                "AirDrop & Continuity",
                "AutoFill & Passwords",
                "Date & Time",
                "Language & Region",
                "Login Items & Extensions",
                "Sharing",
                "Startup Disk",
                "Time Machine",
                "Device Management",
                "Transfer or Reset",
            ]
        );
        let g = general::get();
        assert!(!g.about.model_id.is_empty());
        assert!(!g.about.model_name.is_empty());
        assert_eq!(g.sip, "off");
        assert!(g.about.os_version.starts_with("26."));
        assert_eq!(g.about.os_name, "macOS Tahoe");
        assert_eq!(g.about.model_name, "MacBook Air");
        assert_eq!(g.about.model_year, "M1, 2020");
        assert_eq!(g.about.chip, "Apple M1");
        assert_eq!(g.about.memory, "16 GB");
        assert!(!g.about.name.is_empty());
        assert!(!g.about.serial.is_empty() && g.about.serial != "?");
    }

    #[test]
    fn wifi_power_roundtrip_restores_home() {
        let _g = WIFI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::wifi;
        let home = wifi::power_get().expect("home power");
        assert!(home, "host home state is Wi-Fi on");
        wifi::power_set(false).expect("off");
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!wifi::power_get().expect("power off"));
        wifi::power_set(true).expect("on");
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(wifi::power_get().expect("power restored"));
    }

    #[test]
    fn bluetooth_inventory_matches_host() {
        let status = bluetooth::get().expect("bluetooth status");
        assert!(status.power);
        assert_eq!(status.chipset.as_deref(), Some("BCM_4378"));
        assert!(status
            .devices
            .iter()
            .any(|device| device.name.contains("OpenRun")));
        assert!(status
            .serial_ports
            .iter()
            .any(|port| port.contains("OpenRun")));
        assert!(!status.discoverable);
        assert!(status.auto_seek_keyboard);
        assert!(status.auto_seek_pointing);
    }

    #[test]
    fn network_live_status_matches_host() {
        let n = network::get().expect("network status");
        assert!(!n.services.is_empty());
        assert_eq!(n.active_interface.as_deref(), Some("en0"));
        assert!(n.ipv4_address.is_some());
        assert!(n.default_gateway.is_some());
        assert!(!n.firewall_enabled);
        assert!(!n.firewall_stealth);
        assert!(!n.firewall_block_all);
        assert!(n.firewall_allow_signed);
        assert!(n
            .firewall_apps
            .iter()
            .any(|app| app.path.contains("sharingd")));
        assert!(n.services.iter().any(|service| service.name == "Wi-Fi"));
    }

    #[test]
    fn battery_live_status_matches_host() {
        let battery = battery::get().expect("battery status");
        assert!(!battery.low_power_mode);
        assert!(battery.on_ac_power);
        assert_eq!(battery.percent, Some(100));
        assert_eq!(battery.health.as_deref(), Some("Good"));
        assert_eq!(battery.maximum_capacity_percent, Some(84));
        assert_eq!(battery.cycle_count, Some(506));
        assert!(battery.power_nap);
        assert!(battery.wake_for_network);
        assert!(battery.reduce_brightness);
        assert_eq!(battery.display_sleep_minutes, Some(60));
    }

    #[test]
    fn vpn_inventory_matches_host() {
        let vpn = vpn::get().expect("vpn status");
        assert!(vpn.configurations.is_empty());
        assert!(vpn
            .providers
            .iter()
            .any(|provider| provider.contains("GlobalProtect")));
    }

    #[test]
    fn focus_modes_match_live_store() {
        let focus = focus::get().expect("focus status");
        assert_eq!(focus.modes.len(), 8);
        assert!(focus.modes.iter().any(|mode| mode.name == "Do Not Disturb"));
        assert!(focus.modes.iter().any(|mode| mode.name == "School"));
        assert_eq!(
            focus.active_mode.as_deref(),
            focus
                .modes
                .iter()
                .find(|mode| mode.active)
                .map(|mode| mode.identifier.as_str())
        );
    }

    #[test]
    fn notifications_inventory_matches_live_store() {
        let notifications = notifications::get().expect("notifications status");
        assert!(notifications.app_bundle_ids.len() > 20);
        assert!(notifications
            .app_bundle_ids
            .iter()
            .any(|bundle| bundle == "com.apple.mail"));
    }

    #[test]
    fn sound_state_matches_live_pane() {
        let sound = sound::get().expect("sound status");
        assert!(!sound.alert_sound.is_empty());
        assert!(sound.alert_volume <= 100);
        assert!(sound.output_volume <= 100);
        assert!(sound.input_volume <= 100);
        assert!(!sound.input_devices.is_empty());
        assert!(!sound.output_devices.is_empty());
        assert!(sound.default_input.as_ref().is_some_and(|name| {
            sound
                .input_devices
                .iter()
                .any(|device| &device.name == name)
        }));
        assert!(sound.default_output.as_ref().is_some_and(|name| {
            sound
                .output_devices
                .iter()
                .any(|device| &device.name == name)
        }));
    }

    #[test]
    fn screen_time_matches_host() {
        let status = screen_time::get().expect("screen time");
        assert!(!status.screen_time_enabled);
        assert!(!status.share_across_devices);
        assert!(!status.settings_locked);
        assert!(!status.management_enabled);
        assert_eq!(status.app_limit_count, 0);
        assert_eq!(status.downtime_count, 0);
        assert_eq!(status.always_allowed_count, 0);
        assert_eq!(status.restriction_count, 0);
    }

    #[test]
    fn later_wave_reads_match_host() {
        let dock = desktop_dock::get().expect("dock");
        assert!(!dock.autohide);
        assert_eq!(dock.tile_size, 40);
        assert_eq!(dock.orientation, "bottom");
        let display = displays::get().expect("displays");
        assert!(display.main);
        assert!(display.automatically_adjust_brightness);
        let menu = menu_bar::get().expect("menu bar");
        assert!(menu.wifi_visible);
        assert!(menu.battery_visible);
        let siri = siri::get().expect("siri");
        assert!(!siri.assistant_enabled);
        assert!(siri.dictation_enabled);
        let pad = trackpad::get().expect("trackpad");
        assert!(!pad.tap_to_click);
        assert!(pad.pinch);
        let privacy = privacy::get().expect("privacy");
        assert!(privacy
            .user_grants
            .iter()
            .any(|grant| grant.client.contains("imagent")));
        let users = users_groups::get().expect("users");
        assert!(users.users.iter().any(|user| user.name == "8amps"));
        let locale = language_region::get().expect("locale");
        assert!(locale.locale.contains("en"));
        let tz = date_time::get().expect("date");
        assert!(tz.timezone.contains("Los_Angeles"));
        let printers = printers::get().expect("printers");
        assert!(printers.destinations.is_empty());
        let tm = time_machine::get().expect("time machine");
        assert_eq!(tm.destinations, 0);
        let storage = storage::get().expect("storage");
        assert!(!storage.boot_used.is_empty());
        let profiles = profiles::get().expect("profiles");
        assert!(!profiles.installed);
        let updates = software_update::get().expect("software update");
        let _ = updates.recommended;
    }
}
