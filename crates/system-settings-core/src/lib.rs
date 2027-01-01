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
pub mod catalog;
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
pub mod location;
pub mod lock_screen;
pub mod login_items;
pub mod menu_bar;
pub mod mouse;
pub mod network;
pub mod notifications;
mod appkit_color;
mod notify;
pub mod passwords;
mod prefs;
mod privileged;
pub mod printers;
pub mod privacy;
pub mod privacy_indicator;
pub mod profiles;
pub mod screen_time;
pub mod security_improvements;
mod sharing;
pub mod sharing_pane;
pub mod sidebar;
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
pub use catalog::{Access, CatalogItem};
pub use sidebar::{SidebarPane, SIDEBAR};
pub use error::{Error, Result};
pub use general::{About, General, HostedPane};
pub use inject::{can_inject, launch_settings_with_hook};
pub use sip::{sip_status, SipStatus};
pub use battery::{LOW_POWER_MODES, POWER_SOURCE_MODES, USAGE_PERIODS};
pub use wallpaper::{
    ClockAppearance, GalleryItem, GalleryKind, GallerySection, LargeClock, Placement,
    ScreenSaverMode, WallpaperStatus, COLOR_PRESETS, DYNAMIC_STYLES, SHUFFLE_INTERVAL_TOKENS,
};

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
            appearance::highlight_label("0.968627 0.831373 1.000000 Purple"),
            "purple"
        );
        assert_eq!(
            appearance::highlight_label("1.000000 0.749020 0.823529 Pink"),
            "pink"
        );
        assert_eq!(
            appearance::highlight_label("0.2039 0.3294 0.5411 1.00"),
            "blue"
        );
        assert_eq!(appearance::HIGHLIGHT_NAMES.len(), 8);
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
        assert!(w.show_on_all_spaces || w.selection.starts_with("color:random") || !w.selection.is_empty());
        assert!(w.desktop.is_some() || w.selection.starts_with("color:"));
        assert_eq!(w.placement, Placement::Crop);
        assert!(
            w.screen_saver_idle_seconds >= 0,
            "screensaver delay is a non-negative second count"
        );
        assert_eq!(w.screen_saver_mode, wallpaper::ScreenSaverMode::Custom);
        assert!(w.idle.is_some(), "custom saver must have an idle choice");
        assert!(
            wallpaper::CLOCK_FONTS.contains(&w.clock.font.as_str()),
            "clock font is a Settings tile"
        );
        assert!((0..=1000).contains(&w.clock.weight));
    }

    #[test]
    fn clock_appearance_roundtrip_on_this_host() {
        let _g = WALLPAPER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let home = wallpaper::clock_appearance();
        assert_eq!(home.font, "soft");
        assert_eq!(home.weight, 361);
        assert_eq!(home.large, LargeClock::LockScreen);

        wallpaper::set_large_clock("on-saver-and-lock").expect("showClock");
        assert_eq!(
            wallpaper::clock_appearance().large,
            LargeClock::ScreenSaverAndLock
        );
        wallpaper::set_large_clock("never").expect("ShowsBigClock false");
        assert_eq!(wallpaper::clock_appearance().large, LargeClock::Never);
        wallpaper::set_large_clock("on-lock-screen").expect("restore large");

        wallpaper::set_clock_appearance("rounded", 400).expect("font/weight");
        let flipped = wallpaper::clock_appearance();
        assert_eq!(flipped.font, "rounded");
        assert_eq!(flipped.weight, 400);
        wallpaper::set_clock_appearance("soft", 361).expect("restore font");

        let done = wallpaper::clock_appearance();
        assert_eq!(done.font, "soft");
        assert_eq!(done.weight, 361);
        assert_eq!(done.large, LargeClock::LockScreen);
    }

    #[test]
    fn wallpaper_gallery_lists_settings_sections() {
        let sections = wallpaper::gallery().expect("gallery");
        let ids: Vec<_> = sections.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"dynamic-wallpapers"));
        assert!(ids.contains(&"landscape"));
        assert!(ids.contains(&"colors"));
        let colors = sections
            .iter()
            .find(|s| s.id == "colors")
            .expect("colors");
        assert!(
            colors.items.len() >= 21,
            "19 presets + shuffle + custom + random"
        );
        let dyn_ids: Vec<_> = sections
            .iter()
            .find(|s| s.id == "dynamic-wallpapers")
            .map(|s| s.items.iter().map(|i| i.id.as_str()).collect())
            .unwrap_or_default();
        for id in [
            "dynamic:tahoe",
            "dynamic:sequoia",
            "dynamic:macintosh",
            "dynamic:sonoma",
            "dynamic:ventura",
            "dynamic:monterey",
            "dynamic:catalina",
            "dynamic:big-sur",
            "dynamic:the-lake",
            "dynamic:solar-gradients",
        ] {
            assert!(dyn_ids.contains(&id), "missing {id} in {dyn_ids:?}");
        }
        assert!(sections
            .iter()
            .flat_map(|s| &s.items)
            .any(|i| !i.preview_path.is_empty()));
    }

    #[test]
    fn wallpaper_roundtrip_restores_home() {
        let _g = WALLPAPER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use std::path::Path;
        use wallpaper::*;
        let home = status().expect("home");
        let Some(desktop) = home
            .desktop
            .as_deref()
            .and_then(|u| u.strip_prefix("file://"))
            .map(Path::new)
        else {
            eprintln!(
                "skipping destructive wallpaper roundtrip: desktop is {}",
                home.selection
            );
            return;
        };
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

        set_show_on_all_spaces(false).expect("all-spaces off");
        assert!(!status().unwrap().show_on_all_spaces);
        set_show_on_all_spaces(true).expect("all-spaces on restore");
        assert!(status().unwrap().show_on_all_spaces);
        let clock = wallpaper::clock_appearance();
        assert_eq!(clock.font, "soft");
        assert_eq!(clock.weight, 361);
        assert_eq!(clock.large, LargeClock::LockScreen);
        set_large_clock("on-saver-and-lock").expect("saver+lock via showClock");
        assert_eq!(
            wallpaper::clock_appearance().large,
            LargeClock::ScreenSaverAndLock
        );
        set_large_clock("on-lock-screen").expect("restore lock-only");
        assert_eq!(wallpaper::clock_appearance().large, LargeClock::LockScreen);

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
        assert!(g.about.os_version.starts_with("27."));
        assert_eq!(g.about.os_name, "macOS Golden Gate");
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
        assert_eq!(battery.low_power_mode_setting, "never");
        assert!(!battery.low_power_mode);
        assert!(battery.on_ac_power);
        assert_eq!(battery.percent, Some(100));
        assert_eq!(battery.health.as_deref(), Some("normal"));
        assert_eq!(battery.maximum_capacity_percent, Some(84));
        assert!(battery.cycle_count.unwrap_or(0) >= 506);
        assert!(battery.power_nap);
        assert_eq!(
            battery.wake_for_network_access.as_str(),
            "only-on-power-adapter"
        );
        assert!(battery.slightly_dim_display_on_battery);
        assert!(!battery.prevent_sleep_on_power_adapter);
        assert_eq!(battery.put_hard_disks_to_sleep.as_str(), "always");
        assert!(!battery.optimize_video_streaming_on_battery);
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
        assert!(sound::ALERT_SOUNDS.contains(&sound.alert_sound.as_str()));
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
        assert!(!status.screen_distance);
        assert_eq!(status.communication_policy, 0);
        assert_eq!(status.app_limit_count, 0);
        assert_eq!(status.downtime_count, 0);
        assert_eq!(status.always_allowed_count, 0);
        assert_eq!(status.restriction_count, 0);
    }

    #[test]
    fn screen_time_activity_roundtrip_on_this_host() {
        let prior = screen_time::get().expect("screen time");
        let restore = || {
            let _ = screen_time::set_app_website_activity(prior.screen_time_enabled);
            let _ = screen_time::set_share_across_devices(prior.share_across_devices);
        };
        if let Err(error) = screen_time::set_app_website_activity(true) {
            restore();
            panic!("enable App & Website Activity: {error}");
        }
        let enabled = screen_time::get().expect("enabled");
        if !enabled.screen_time_enabled {
            restore();
            panic!("sqlite did not show App & Website Activity on");
        }
        if let Err(error) = screen_time::set_app_website_activity(false) {
            restore();
            panic!("disable App & Website Activity: {error}");
        }
        restore();
        let restored = screen_time::get().expect("restored");
        assert!(!restored.screen_time_enabled);
        assert!(!restored.share_across_devices);
    }

    #[test]
    fn later_wave_reads_match_host() {
        let dock = desktop_dock::get().expect("dock");
        assert!(!dock.autohide);
        assert_eq!(dock.tile_size, 40);
        assert_eq!(dock.size, "small");
        assert_eq!(dock.orientation, "bottom");
        assert_eq!(dock.magnification, "off");
        assert_eq!(dock.minimize_effect, "genie");
        assert_eq!(dock.title_bar_double_click, "zoom");
        assert!(dock.minimize_to_application);
        assert!(dock.animate_opening);
        assert!(dock.show_process_indicators);
        assert!(!dock.show_recents);
        assert!(!dock.tile_margins);
        assert!(!dock.tile_option_accelerator);
        assert!(!dock.ask_to_keep_changes);
        assert!(dock.close_windows_when_quitting);
        assert!(dock.rearrange_spaces);
        assert!(dock.show_desktop_items);
        assert!(!dock.show_stage_manager_items);
        assert_eq!(dock.click_wallpaper, "always");
        assert!(dock.show_recent_apps);
        assert_eq!(dock.stage_manager_windows, "all-at-once");
        assert!(dock.show_desktop_widgets);
        assert!(dock.show_stage_manager_widgets);
        assert_eq!(dock.dim_widgets, "automatic");
        assert_eq!(dock.prefer_tabs, "in-full-screen");
        assert!(dock.tile_on_edge_drag);
        assert!(dock.tile_on_menu_bar);
        assert!(dock.switch_space_on_activate);
        assert!(!dock.group_windows_by_application);
        assert!(dock.separate_spaces);
        assert!(dock.mission_control_top_drag);
        assert_eq!(dock.hot_corner_top_left, "off");
        assert_eq!(dock.hot_corner_top_right, "off");
        assert_eq!(dock.hot_corner_bottom_left, "off");
        assert_eq!(dock.hot_corner_bottom_right, "off");
        let display = displays::get().expect("displays");
        assert!(display.main);
        assert!(display.automatically_adjust_brightness);
        let menu = menu_bar::get().expect("menu bar");
        assert_ne!(menu.wifi_visible, "never");
        assert_ne!(menu.battery_visible, "never");
        let siri = siri::get().expect("siri");
        assert!(!siri.assistant_enabled);
        assert!(siri.dictation_enabled);
        let pad = trackpad::get().expect("trackpad");
        assert!(!pad.tap_to_click);
        assert!(pad.zoom_in_or_out);
        assert!(pad.force_click);
        assert_eq!(pad.click, "medium");
        let privacy = privacy::get().expect("privacy");
        assert!(privacy
            .user_grants
            .iter()
            .any(|grant| grant.client.contains("imagent")));
        let users = users_groups::get().expect("users");
        assert!(users.users.iter().any(|user| user.name == "8amps"));
        let touch = touch_id::get().expect("touch id");
        assert!(touch.password_set);
        assert!(touch.unlock);
        assert_eq!(touch.fingerprints.len(), 1);
        assert_eq!(touch.fingerprints[0].name, "Finger 1");
        let locale = language_region::get().expect("locale");
        assert!(locale.locale.contains("en"));
        let tz = date_time::get().expect("date");
        assert!(tz.timezone.contains("Los_Angeles"));
        let printers = printers::get().expect("printers");
        assert!(printers.destinations.is_empty());
        let tm = time_machine::get().expect("time machine");
        assert_eq!(tm.destinations, 0);
        let storage = storage::get().expect("storage");
        assert!(!storage.usage_line.is_empty());
        assert!(!storage.volume_name.is_empty());
        let profiles = profiles::get().expect("profiles");
        assert!(!profiles.installed);
        let updates = software_update::get().expect("software update");
        let _ = updates.recommended;
    }

    #[test]
    fn token_tables_are_named() {
        assert!(displays::RESOLUTIONS.contains(&"1680x1050"));
        assert!(displays::RESOLUTIONS.iter().all(|token| token.contains('x')));
        assert_eq!(siri::LISTEN_FOR, &[("off", 0), ("hey-siri", 1), ("siri", 2)]);
        assert_eq!(
            airdrop::DISCOVERABLE_MODE,
            &[("off", 0), ("contacts-only", 1), ("everyone", 2)]
        );
        assert_eq!(
            language_region::FIRST_WEEKDAY_TOKENS,
            &[
                "sunday",
                "monday",
                "tuesday",
                "wednesday",
                "thursday",
                "friday",
                "saturday"
            ]
        );
        assert_eq!(
            keyboard::KEYBOARD_BRIGHTNESS_TOKENS,
            &["dim", "low", "medium", "high", "bright"]
        );
    }

    #[test]
    fn host_airdrop_and_login_get_baselines() {
        let air = airdrop::get().expect("airdrop");
        assert_eq!(air.discoverable_mode, "off");
        assert!(air.handoff);
        assert!(air.iphone_widgets);
        assert!(air.airplay_receiver);
        let login = login_items::get().expect("login items");
        assert!(
            login.open_at_login.contains("Beeper"),
            "open-at-login={}",
            login.open_at_login
        );
        assert!(login.background > 0);
        assert!(login.item_lines > 0);
    }
}
