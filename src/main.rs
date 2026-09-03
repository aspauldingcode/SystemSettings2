use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use slint::{ModelRc, SharedString, VecModel};
use system_settings_core::accessibility;
use system_settings_core::account_panes;
use system_settings_core::airdrop;
use system_settings_core::appearance::{self, Appearance};
use system_settings_core::apple_account;
use system_settings_core::battery;
use system_settings_core::bluetooth;
use system_settings_core::date_time;
use system_settings_core::desktop_dock;
use system_settings_core::displays;
use system_settings_core::focus;
use system_settings_core::general;
use system_settings_core::keyboard;
use system_settings_core::language_region;
use system_settings_core::lock_screen;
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
use system_settings_core::siri;
use system_settings_core::software_update;
use system_settings_core::sound;
use system_settings_core::spotlight;
use system_settings_core::startup_disk;
use system_settings_core::storage;
use system_settings_core::time_machine;
use system_settings_core::touch_id;
use system_settings_core::trackpad;
use system_settings_core::users_groups;
use system_settings_core::vpn;
use system_settings_core::wallpaper;
use system_settings_core::wifi;

slint::include_modules!();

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
    Text,
    Action,
    File(FileFilter),
    Fixed,
}

#[derive(Clone)]
struct LiveField {
    key: String,
    value: String,
    kind: Kind,
}

#[derive(Clone)]
struct Page {
    id: &'static str,
    label: &'static str,
    fields: Vec<LiveField>,
}

struct State {
    pages: Vec<Page>,
    nav: usize,
    field: usize,
}

fn s(text: &str) -> SharedString {
    SharedString::from(text)
}

fn seed() -> Vec<Page> {
    let g = general::get();
    let a_info = &g.about;
    let mut general_fields = vec![
        live("name", &a_info.name, Kind::Fixed),
        live("model", &a_info.model_name, Kind::Fixed),
    ];
    if !a_info.model_year.is_empty() {
        general_fields.push(live("config", &a_info.model_year, Kind::Fixed));
    }
    general_fields.extend([
        live("chip", &a_info.chip, Kind::Fixed),
        live("memory", &a_info.memory, Kind::Fixed),
        live("serial", &a_info.serial, Kind::Fixed),
        live("macos", &a_info.os_name, Kind::Fixed),
        live(
            "version",
            &format!("Version {}", a_info.os_version),
            Kind::Fixed,
        ),
    ]);
    for pane in general::hosted_panes() {
        // Hub rows: Apple title as key (matches Settings buttons).
        general_fields.push(LiveField {
            key: pane.title.into(),
            value: "›".into(),
            kind: Kind::Fixed,
        });
    }
    // Inject gate — not an Apple General row.
    general_fields.push(live("sip", &g.sip, Kind::Fixed));

    let a = appearance::get().unwrap_or(Appearance {
        theme: appearance::Theme::Light,
        glass: appearance::GlassStyle::Clear,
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

    let w = wallpaper::status().ok();
    let wall_fields = vec![
        live(
            "all-spaces",
            if w.as_ref().map(|s| s.show_on_all_spaces).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "placement",
            w.as_ref().map(|s| s.placement.as_str()).unwrap_or("?"),
            Kind::Cycle(&["crop", "fit", "stretch", "center"]),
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
        live(
            "saver-mode",
            w.as_ref()
                .map(|s| s.screen_saver_mode.as_str())
                .unwrap_or("custom"),
            Kind::Cycle(&["custom", "automatic"]),
        ),
        live(
            "clock-font",
            &w.as_ref()
                .map(|s| format!("{}/{}", s.clock.font, s.clock.weight))
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live("clock-large", "on-lock-screen", Kind::Fixed),
    ];

    vec![
        page("general", "01  general", general_fields),
        page(
            "appearance",
            "02  appearance",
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
                    Kind::Cycle(&["blue", "green"]),
                ),
                live(
                    "icon-tint",
                    &a.icon_tint,
                    Kind::Cycle(&[
                        "Other", "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink",
                        "Graphite",
                    ]),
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
            ],
        ),
        page("wallpaper", "03  wallpaper", wall_fields),
        page("wifi", "04  wi-fi", wifi_fields()),
        page("bluetooth", "04b bluetooth", bluetooth_fields()),
        page("battery", "05  battery", battery_fields()),
        page("network", "06  network", network_fields()),
        page("vpn", "07  vpn", vpn_fields()),
        page("focus", "08  focus", focus_fields()),
        page("notifications", "09  notifications", notification_fields()),
        page("sound", "10  sound", sound_fields()),
        page("screen-time", "11  screen time", screen_time_fields()),
        page("desktop-dock", "12  dock", dock_fields()),
        page("displays", "13  displays", display_fields()),
        page("siri", "14  siri", siri_fields()),
        page("trackpad", "15  trackpad", trackpad_fields()),
        page("privacy", "16  privacy", privacy_fields()),
        page("accessibility", "17  access", accessibility_fields()),
        page("menu-bar", "18  menu bar", menu_bar_fields()),
        page("spotlight", "19  spotlight", spotlight_fields()),
        page("lock-screen", "20  lock", lock_screen_fields()),
        page("touch-id", "21  touch id", touch_id_fields()),
        page("users-groups", "22  users", users_fields()),
        page("keyboard", "23  keyboard", keyboard_fields()),
        page("mouse", "24  mouse", mouse_fields()),
        page("printers", "25  printers", printer_fields()),
        page("date-time", "26  date", date_time_fields()),
        page("language-region", "27  language", language_fields()),
        page("software-update", "28  updates", software_update_fields()),
        page("time-machine", "29  time machine", time_machine_fields()),
        page("storage", "30  storage", storage_fields()),
        page("airdrop-handoff", "31  airdrop", airdrop_fields()),
        page("login-items", "32  login items", login_item_fields()),
        page("apple-account", "33  apple account", apple_account_fields()),
        page("profiles", "34  profiles", profiles_fields()),
        page("startup-disk", "35  startup disk", startup_disk_fields()),
        page("sharing", "36  sharing", sharing_fields()),
        presence_page("family", "37  family", account_panes::family()),
        presence_page("passwords", "38  passwords", account_panes::passwords()),
        presence_page(
            "internet-accounts",
            "39  accounts",
            account_panes::internet_accounts(),
        ),
        presence_page(
            "game-center",
            "40  game center",
            account_panes::game_center(),
        ),
        presence_page("wallet", "41  wallet", account_panes::wallet()),
        presence_page("headphones", "42  headphones", account_panes::headphones()),
        presence_page(
            "game-controllers",
            "43  controllers",
            account_panes::game_controllers(),
        ),
        presence_page("cds-dvds", "44  optical", account_panes::cds_dvds()),
        presence_page("coverage", "45  coverage", account_panes::coverage()),
        presence_page(
            "transfer-reset",
            "46  transfer",
            account_panes::transfer_reset(),
        ),
        presence_page("follow-up", "47  follow-up", account_panes::follow_up()),
        presence_page("classroom", "48  classroom", account_panes::classroom()),
        presence_page(
            "class-progress",
            "49  class progress",
            account_panes::class_progress(),
        ),
        presence_page("home", "50  home", account_panes::home()),
    ]
}

fn dock_fields() -> Vec<LiveField> {
    let status = desktop_dock::get().ok();
    vec![
        live(
            "autohide",
            if status.as_ref().is_some_and(|dock| dock.autohide) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "orientation",
            status
                .as_ref()
                .map(|dock| dock.orientation.as_str())
                .unwrap_or("bottom"),
            Kind::Fixed,
        ),
        live(
            "tile-size",
            &status
                .as_ref()
                .map(|dock| dock.tile_size.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
    ]
}

fn display_fields() -> Vec<LiveField> {
    let status = displays::get().ok();
    vec![
        live(
            "name",
            status
                .as_ref()
                .map(|display| display.name.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "resolution",
            status
                .as_ref()
                .map(|display| display.resolution.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "auto-brightness",
            if status
                .as_ref()
                .is_some_and(|display| display.automatically_adjust_brightness)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
    ]
}

fn siri_fields() -> Vec<LiveField> {
    let status = siri::get().ok();
    vec![
        live(
            "assistant",
            on_off(status.as_ref().map(|value| value.assistant_enabled)),
            Kind::Fixed,
        ),
        live(
            "dictation",
            on_off(status.as_ref().map(|value| value.dictation_enabled)),
            Kind::Fixed,
        ),
    ]
}

fn trackpad_fields() -> Vec<LiveField> {
    let status = trackpad::get().ok();
    vec![
        live(
            "tap-to-click",
            if status.as_ref().is_some_and(|pad| pad.tap_to_click) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "pinch",
            if status.as_ref().is_some_and(|pad| pad.pinch) {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
    ]
}

fn privacy_fields() -> Vec<LiveField> {
    let status = privacy::get().ok();
    let pending = status.as_ref().map(privacy::pending).unwrap_or_default();
    let mut fields = vec![
        live(
            "gatekeeper",
            if status
                .as_ref()
                .is_some_and(|value| value.gatekeeper_assessments)
            {
                "assessments-on"
            } else {
                "assessments-off"
            },
            Kind::Fixed,
        ),
        live("add:camera", "choose…", Kind::File(FileFilter::App)),
        live("add:microphone", "choose…", Kind::File(FileFilter::App)),
        live("add:photos", "choose…", Kind::File(FileFilter::App)),
        live("add:full-disk", "choose…", Kind::File(FileFilter::App)),
        live(
            "add:screen-recording",
            "choose…",
            Kind::File(FileFilter::App),
        ),
        live("add:accessibility", "choose…", Kind::File(FileFilter::App)),
        live("add:documents", "choose…", Kind::File(FileFilter::App)),
        live("add:downloads", "choose…", Kind::File(FileFilter::App)),
        live("add:bluetooth", "choose…", Kind::File(FileFilter::App)),
        live("unblock", "choose…", Kind::File(FileFilter::Any)),
        live("handle-url", "", Kind::Text),
        live("pending", &pending.len().to_string(), Kind::Fixed),
    ];
    for grant in pending {
        fields.push(live(
            grant.key(),
            if grant.allowed() { "on" } else { "off" },
            Kind::Toggle,
        ));
    }
    if let Some(status) = status {
        let mut shown = 0;
        for grant in status
            .user_grants
            .iter()
            .chain(status.system_grants.iter())
            .filter(|grant| grant.allowed() && !grant.client.starts_with("com.apple."))
        {
            fields.push(live(grant.key(), "on", Kind::Toggle));
            shown += 1;
            if shown >= 40 {
                break;
            }
        }
        fields.push(live(
            "apple-grants",
            &status
                .user_grants
                .iter()
                .chain(status.system_grants.iter())
                .filter(|grant| grant.client.starts_with("com.apple."))
                .count()
                .to_string(),
            Kind::Fixed,
        ));
    }
    fields
}

fn accessibility_fields() -> Vec<LiveField> {
    let status = accessibility::get().ok();
    vec![
        live(
            "voiceover",
            on_off(status.as_ref().map(|s| s.voiceover)),
            Kind::Toggle,
        ),
        live(
            "grayscale",
            on_off(status.as_ref().map(|s| s.grayscale)),
            Kind::Toggle,
        ),
        live(
            "reduce-transparency",
            on_off(status.as_ref().map(|s| s.reduce_transparency)),
            Kind::Toggle,
        ),
        live(
            "reduce-motion",
            on_off(status.as_ref().map(|s| s.reduce_motion)),
            Kind::Toggle,
        ),
        live(
            "increase-contrast",
            on_off(status.as_ref().map(|s| s.increase_contrast)),
            Kind::Toggle,
        ),
    ]
}

fn menu_bar_fields() -> Vec<LiveField> {
    let status = menu_bar::get().ok();
    vec![
        live(
            "wifi",
            on_off(status.as_ref().map(|s| s.wifi_visible)),
            Kind::Fixed,
        ),
        live(
            "battery",
            on_off(status.as_ref().map(|s| s.battery_visible)),
            Kind::Fixed,
        ),
        live(
            "clock",
            on_off(status.as_ref().map(|s| s.clock_visible)),
            Kind::Fixed,
        ),
        live(
            "focus",
            on_off(status.as_ref().map(|s| s.focus_visible)),
            Kind::Fixed,
        ),
    ]
}

fn spotlight_fields() -> Vec<LiveField> {
    let status = spotlight::get().ok();
    vec![live(
        "boot-volume-indexing",
        on_off(status.as_ref().map(|s| s.boot_volume_indexing)),
        Kind::Toggle,
    )]
}

fn lock_screen_fields() -> Vec<LiveField> {
    let status = lock_screen::get().ok();
    vec![
        live(
            "guest",
            on_off(status.as_ref().map(|s| s.guest_enabled)),
            Kind::Fixed,
        ),
        live(
            "require-password",
            on_off(status.as_ref().map(|s| s.require_password)),
            Kind::Fixed,
        ),
    ]
}

fn touch_id_fields() -> Vec<LiveField> {
    let status = touch_id::get().ok();
    vec![live(
        "available",
        on_off(status.as_ref().map(|s| s.biometrics_available)),
        Kind::Fixed,
    )]
}

fn users_fields() -> Vec<LiveField> {
    let status = users_groups::get().ok();
    let mut fields = vec![live(
        "users",
        &status
            .as_ref()
            .map(|s| s.users.len().to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    )];
    if let Some(status) = status {
        for user in status.users {
            fields.push(live(
                format!("user:{}", user.name),
                &user.unique_id.to_string(),
                Kind::Fixed,
            ));
        }
    }
    fields
}

fn keyboard_fields() -> Vec<LiveField> {
    let status = keyboard::get().ok();
    vec![
        live(
            "key-repeat",
            &status
                .as_ref()
                .and_then(|s| s.key_repeat)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Text,
        ),
        live(
            "initial-key-repeat",
            &status
                .as_ref()
                .and_then(|s| s.initial_key_repeat)
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Text,
        ),
        live(
            "fn-state",
            on_off(status.as_ref().and_then(|s| s.fn_state)),
            Kind::Toggle,
        ),
    ]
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
    let mut fields = vec![live(
        "destinations",
        &status
            .as_ref()
            .map(|s| s.destinations.len().to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    )];
    if let Some(status) = status {
        if let Some(default) = status.default_destination {
            fields.push(live("default", &default, Kind::Fixed));
        }
        for dest in status.destinations {
            fields.push(live(format!("printer:{dest}"), "ready", Kind::Fixed));
        }
    }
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
    let status = storage::get().ok();
    vec![
        live(
            "used",
            status.as_ref().map(|s| s.boot_used.as_str()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "avail",
            status
                .as_ref()
                .map(|s| s.boot_avail.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "capacity",
            status
                .as_ref()
                .map(|s| s.boot_capacity.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
    ]
}

fn airdrop_fields() -> Vec<LiveField> {
    let status = airdrop::get().ok();
    vec![live(
        "discoverable",
        status
            .as_ref()
            .map(|s| s.discoverable_mode.as_str())
            .unwrap_or("Off"),
        Kind::Fixed,
    )]
}

fn login_item_fields() -> Vec<LiveField> {
    let status = login_items::get().ok();
    vec![live(
        "items",
        &status
            .as_ref()
            .map(|s| s.item_lines.to_string())
            .unwrap_or_else(|| "0".into()),
        Kind::Fixed,
    )]
}

fn apple_account_fields() -> Vec<LiveField> {
    let status = apple_account::get().ok();
    vec![live(
        "configured",
        on_off(status.as_ref().map(|s| s.configured)),
        Kind::Fixed,
    )]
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
    vec![live(
        "ssh",
        on_off(status.as_ref().map(|s| s.ssh_loaded)),
        Kind::Fixed,
    )]
}

fn presence_page(
    id: &'static str,
    label: &'static str,
    status: system_settings_core::Result<account_panes::Presence>,
) -> Page {
    let status = status.ok();
    page(
        id,
        label,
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
        ],
    )
}

fn screen_time_fields() -> Vec<LiveField> {
    let status = screen_time::get().ok();
    vec![
        live(
            "enabled",
            on_off(status.as_ref().map(|value| value.screen_time_enabled)),
            Kind::Fixed,
        ),
        live(
            "share-across-devices",
            on_off(status.as_ref().map(|value| value.share_across_devices)),
            Kind::Fixed,
        ),
        live(
            "lock-settings",
            on_off(status.as_ref().map(|value| value.settings_locked)),
            Kind::Fixed,
        ),
        live(
            "management",
            on_off(status.as_ref().map(|value| value.management_enabled)),
            Kind::Fixed,
        ),
        live(
            "app-limits",
            &status
                .as_ref()
                .map(|value| value.app_limit_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "downtime",
            &status
                .as_ref()
                .map(|value| value.downtime_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "always-allowed",
            &status
                .as_ref()
                .map(|value| value.always_allowed_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "content-privacy",
            &status
                .as_ref()
                .map(|value| value.restriction_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
    ]
}

fn sound_fields() -> Vec<LiveField> {
    let status = sound::get().ok();
    let mut fields = vec![
        live(
            "alert-sound",
            status
                .as_ref()
                .map(|value| value.alert_sound.as_str())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "alert-volume",
            &status
                .as_ref()
                .map(|value| value.alert_volume.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "boot-chime",
            on_off(status.as_ref().map(|value| value.play_boot_chime)),
            Kind::Fixed,
        ),
        live(
            "ui-effects",
            on_off(status.as_ref().map(|value| value.play_ui_sound_effects)),
            Kind::Fixed,
        ),
        live(
            "volume-feedback",
            on_off(status.as_ref().map(|value| value.play_volume_feedback)),
            Kind::Fixed,
        ),
        live(
            "output",
            status
                .as_ref()
                .and_then(|value| value.default_output.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "output-volume",
            &status
                .as_ref()
                .map(|value| value.output_volume.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "output-mute",
            on_off(status.as_ref().map(|value| value.output_muted)),
            Kind::Fixed,
        ),
        live(
            "input",
            status
                .as_ref()
                .and_then(|value| value.default_input.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "input-volume",
            &status
                .as_ref()
                .map(|value| value.input_volume.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "alert-device",
            status
                .as_ref()
                .and_then(|value| value.alert_device.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "output-balance",
            &status
                .as_ref()
                .map(|value| value.output_balance.to_string())
                .unwrap_or_else(|| "50".into()),
            Kind::Fixed,
        ),
        live(
            "ambient-noise-reduction",
            match status.as_ref().and_then(|value| value.ambient_noise_reduction) {
                Some(true) => "on",
                Some(false) => "off",
                None => "absent",
            },
            Kind::Fixed,
        ),
    ];
    if let Some(status) = status {
        fields.extend(status.output_devices.into_iter().map(|device| LiveField {
            key: "output-device".into(),
            value: device.name,
            kind: Kind::Fixed,
        }));
        fields.extend(status.input_devices.into_iter().map(|device| LiveField {
            key: "input-device".into(),
            value: device.name,
            kind: Kind::Fixed,
        }));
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

fn notification_fields() -> Vec<LiveField> {
    let status = notifications::get().ok();
    vec![
        live(
            "apps",
            &status
                .as_ref()
                .map(|value| value.app_bundle_ids.len().to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "show-previews",
            &status
                .as_ref()
                .map(|value| value.content_visibility.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "sort-order",
            &status
                .as_ref()
                .map(|value| value.sort_order.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "summarize-previews",
            if status
                .as_ref()
                .map(|value| value.summarize_previews)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "forwarded-sounds",
            if status
                .as_ref()
                .map(|value| value.play_forwarded_notification_sounds)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "allow-when-sleeping",
            if status
                .as_ref()
                .map(|value| value.allow_when_display_sleeping)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "allow-when-locked",
            if status
                .as_ref()
                .map(|value| value.allow_when_locked)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "allow-when-mirroring",
            if status
                .as_ref()
                .map(|value| value.allow_when_mirroring)
                .unwrap_or(false)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
    ]
}

fn focus_fields() -> Vec<LiveField> {
    let focus = focus::get().ok();
    let active_name = focus
        .as_ref()
        .and_then(|status| status.modes.iter().find(|mode| mode.active))
        .map(|mode| mode.name.as_str())
        .unwrap_or("none");
    let mut fields = vec![
        live("active", active_name, Kind::Fixed),
        live(
            "share-across-devices",
            on_off(focus.as_ref().map(|status| status.share_across_devices)),
            Kind::Fixed,
        ),
        live(
            "allowed-apps",
            &focus
                .as_ref()
                .map(|status| status.allowed_app_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "add-focus",
            if focus
                .as_ref()
                .is_some_and(|status| status.add_focus_available)
            {
                "available"
            } else {
                "absent"
            },
            Kind::Fixed,
        ),
    ];
    if let Some(status) = focus {
        fields.extend(status.modes.into_iter().map(|mode| LiveField {
            key: "mode".into(),
            value: format!(
                "{}{} · {} triggers",
                if mode.active { "● " } else { "" },
                mode.name,
                mode.trigger_count
            ),
            kind: Kind::Fixed,
        }));
    }
    fields
}

fn vpn_fields() -> Vec<LiveField> {
    let vpn = vpn::get().ok();
    let configuration_count = vpn
        .as_ref()
        .map(|status| status.configurations.len())
        .unwrap_or(0);
    let provider_count = vpn
        .as_ref()
        .map(|status| status.providers.len())
        .unwrap_or(0);
    let on_demand = vpn
        .as_ref()
        .is_some_and(|status| status.configurations.iter().any(|c| c.on_demand));
    let mut fields = vec![
        live(
            "configurations",
            &configuration_count.to_string(),
            Kind::Fixed,
        ),
        live("providers", &provider_count.to_string(), Kind::Fixed),
        live(
            "on-demand",
            if on_demand { "on" } else { "off" },
            Kind::Fixed,
        ),
    ];
    if let Some(status) = vpn {
        if let Some(provider) = status.providers.into_iter().next() {
            fields.push(live("provider", &provider, Kind::Fixed));
        }
        for configuration in status.configurations {
            let summary = format!(
                "{} | on-demand:{}",
                if configuration.connected {
                    "connected"
                } else if configuration.enabled {
                    "enabled"
                } else {
                    "disabled"
                },
                if configuration.on_demand { "on" } else { "off" }
            );
            fields.push(live(
                format!("configuration:{}", configuration.name),
                &summary,
                Kind::Fixed,
            ));
        }
    }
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
            Kind::Fixed,
        ),
        live(
            "firewall-allow-signed",
            if n.as_ref().map(|s| s.firewall_allow_signed).unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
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
        live(
            "power",
            if status.as_ref().is_some_and(|value| value.power) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "discoverable",
            if status.as_ref().is_some_and(|value| value.discoverable) {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "address",
            status
                .as_ref()
                .and_then(|value| value.address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "devices",
            &status
                .as_ref()
                .map(|value| value.devices.len().to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
    ];
    if let Some(status) = status {
        for device in status.devices {
            fields.push(live(
                format!("device:{}", device.address),
                &format!(
                    "{} | {} | {}",
                    device.name,
                    if device.connected {
                        "connected"
                    } else {
                        "not-connected"
                    },
                    device.kind
                ),
                Kind::Fixed,
            ));
        }
    }
    fields
}

fn battery_fields() -> Vec<LiveField> {
    let status = battery::get().ok();
    let charge = status
        .as_ref()
        .and_then(|battery| {
            battery.percent.map(|percent| {
                format!(
                    "{percent}% {}",
                    if battery.on_ac_power { "AC" } else { "battery" }
                )
            })
        })
        .unwrap_or_else(|| "—".into());
    let health = status
        .as_ref()
        .map(|battery| {
            format!(
                "{} / {} cycles / {}%",
                battery.health.as_deref().unwrap_or("—"),
                battery
                    .cycle_count
                    .map(|count| count.to_string())
                    .unwrap_or_else(|| "—".into()),
                battery
                    .maximum_capacity_percent
                    .map(|capacity| capacity.to_string())
                    .unwrap_or_else(|| "—".into())
            )
        })
        .unwrap_or_else(|| "—".into());
    vec![
        live(
            "low-power-mode",
            if status
                .as_ref()
                .is_some_and(|battery| battery.low_power_mode)
            {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live("charge", &charge, Kind::Fixed),
        live("health", &health, Kind::Fixed),
        live(
            "power-nap",
            if status.as_ref().is_some_and(|battery| battery.power_nap) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "wake-for-network",
            if status
                .as_ref()
                .is_some_and(|battery| battery.wake_for_network)
            {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "reduce-brightness",
            if status
                .as_ref()
                .is_some_and(|battery| battery.reduce_brightness)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "display-sleep",
            &status
                .as_ref()
                .and_then(|battery| battery.display_sleep_minutes)
                .map(|minutes| minutes.to_string())
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "ups",
            if status.as_ref().is_some_and(|battery| battery.ups_present) {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "battery-usage",
            if status
                .as_ref()
                .is_some_and(|battery| battery.battery_usage_available)
            {
                "on"
            } else {
                "off"
            },
            Kind::Fixed,
        ),
        live(
            "optimized-charging",
            if status
                .as_ref()
                .is_some_and(|battery| battery.optimized_charging)
            {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
    ]
}

fn wifi_fields() -> Vec<LiveField> {
    let w = wifi::get().ok();
    let http = wifi::web_proxy_endpoint_get().ok();
    let https = wifi::secure_web_proxy_endpoint_get().ok();
    let socks = wifi::socks_proxy_endpoint_get().ok();
    let dns_servers = wifi::dns_servers_get().unwrap_or_default().join(",");
    let search_domains = wifi::search_domains_get().unwrap_or_default().join(",");
    let proxy_bypass = wifi::proxy_bypass_domains_get()
        .unwrap_or_default()
        .join(",");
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
    let wins_servers = wifi::wins_servers_get().join(",");
    let profiles_8021x = wifi::profiles_8021x_get().unwrap_or_default().join(",");
    let managed_wifi_profiles = wifi::managed_wifi_profiles_get()
        .unwrap_or_default()
        .join(",");
    let available_networks = wifi::available_networks().unwrap_or_default();
    let personal_hotspots = wifi::personal_hotspots().unwrap_or_default();
    let mut fields = vec![
        live(
            "power",
            if w.as_ref().map(|s| s.power).unwrap_or(true) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "interface",
            &w.as_ref().map(|s| s.interface.clone()).unwrap_or_default(),
            Kind::Fixed,
        ),
        live(
            "current-network",
            w.as_ref()
                .and_then(|s| s.current_network.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "current-security",
            w.as_ref()
                .and_then(|status| status.current_security.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "signal-strength",
            &w.as_ref()
                .and_then(|status| status.signal_strength_dbm)
                .map(|value| format!("{value} dBm"))
                .unwrap_or_else(|| "—".into()),
            Kind::Fixed,
        ),
        live(
            "ipv4-address",
            w.as_ref()
                .and_then(|s| s.ipv4_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "router",
            w.as_ref().and_then(|s| s.router.as_deref()).unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "wifi-address",
            w.as_ref()
                .and_then(|s| s.wifi_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "hardware-address",
            w.as_ref()
                .and_then(|s| s.hardware_address.as_deref())
                .unwrap_or("—"),
            Kind::Fixed,
        ),
        live(
            "known-networks",
            &w.as_ref()
                .map(|s| s.known_network_count.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Fixed,
        ),
        live(
            "available-networks",
            &available_networks.len().to_string(),
            Kind::Fixed,
        ),
        live(
            "personal-hotspots",
            &personal_hotspots.len().to_string(),
            Kind::Fixed,
        ),
        live(
            "ask-to-join-networks",
            &wifi::ask_join_networks_mode().unwrap_or_else(|_| "notify".into()),
            Kind::Cycle(&["notify", "ask", "off"]),
        ),
        live(
            "auto-hotspot",
            &wifi::auto_hotspot_mode().unwrap_or_else(|_| "Automatic".into()),
            Kind::Cycle(&["Automatic", "AskToJoin", "Never"]),
        ),
        live(
            "require-admin-network-change",
            if wifi::require_admin_network_change_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "require-admin-power-toggle",
            if wifi::require_admin_power_toggle_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "show-legacy-networks",
            if wifi::legacy_networks_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-auto-discovery",
            if wifi::proxy_auto_discovery_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-auto-config",
            if wifi::proxy_auto_config_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-auto-config-url",
            wifi::proxy_auto_config_url_get()
                .ok()
                .flatten()
                .as_deref()
                .unwrap_or("—"),
            Kind::Text,
        ),
        live(
            "proxy-http",
            if wifi::web_proxy_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-http-server",
            http.as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
        ),
        live(
            "proxy-http-port",
            &http
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
        ),
        live(
            "proxy-https",
            if wifi::secure_web_proxy_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-https-server",
            https
                .as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
        ),
        live(
            "proxy-https-port",
            &https
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
        ),
        live(
            "proxy-socks",
            if wifi::socks_proxy_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "proxy-socks-server",
            socks
                .as_ref()
                .map(|value| value.server.as_str())
                .unwrap_or(""),
            Kind::Text,
        ),
        live(
            "proxy-socks-port",
            &socks
                .as_ref()
                .map(|value| value.port.to_string())
                .unwrap_or_else(|| "0".into()),
            Kind::Text,
        ),
        live("dns-servers", &dns_servers, Kind::Text),
        live("search-domains", &search_domains, Kind::Text),
        live("proxy-bypass", &proxy_bypass, Kind::Text),
        live(
            "proxy-exclude-simple",
            if wifi::proxy_exclude_simple_get().unwrap_or(false) {
                "on"
            } else {
                "off"
            },
            Kind::Toggle,
        ),
        live(
            "hardware-config",
            if hardware_manual {
                "manual"
            } else {
                "automatic"
            },
            Kind::Cycle(&["automatic", "manual"]),
        ),
        live(
            "hardware-mtu",
            if hardware_mtu == 1500 {
                "standard"
            } else {
                "custom"
            },
            Kind::Cycle(&["standard", "custom"]),
        ),
        live("hardware-mtu-custom", &hardware_mtu.to_string(), Kind::Text),
        live(
            "ipv4-config",
            &ipv4_config,
            Kind::Cycle(&["dhcp", "dhcp-manual", "manual", "off"]),
        ),
        live("ipv4-manual", &ipv4_manual, Kind::Text),
        live("renew-dhcp-lease", "run", Kind::Action),
        live("run-diagnostics", "open", Kind::Action),
        live("dhcp-client-id", &dhcp_client_id, Kind::Text),
        live(
            "ipv6-config",
            &ipv6_config,
            Kind::Cycle(&["automatic", "manual", "link-local"]),
        ),
        live("ipv6-manual", &ipv6_manual, Kind::Text),
        live("netbios-name", &netbios_name, Kind::Text),
        live("workgroup", &workgroup, Kind::Text),
        live("wins-servers", &wins_servers, Kind::Text),
        live(
            "8021x-profiles",
            if profiles_8021x.is_empty() {
                "none"
            } else {
                &profiles_8021x
            },
            Kind::Fixed,
        ),
        live(
            "managed-wifi-profiles",
            if managed_wifi_profiles.is_empty() {
                "none"
            } else {
                &managed_wifi_profiles
            },
            Kind::Fixed,
        ),
    ];
    for (index, network) in available_networks.into_iter().enumerate() {
        fields.push(live(
            format!("available-network:{index}"),
            &format!(
                "{} | {} | {} | {} dBm",
                network.ssid,
                network.security,
                network.channel,
                network.signal_strength_dbm.unwrap_or_default()
            ),
            Kind::Fixed,
        ));
    }
    for (index, network) in personal_hotspots.into_iter().enumerate() {
        fields.push(live(
            format!("personal-hotspot:{index}"),
            &format!(
                "{} | {} | {} | {} dBm",
                network.ssid,
                network.security,
                network.channel,
                network.signal_strength_dbm.unwrap_or_default()
            ),
            Kind::Fixed,
        ));
    }
    if let Ok(networks) = wifi::known_networks() {
        for network in networks {
            fields.push(live(
                format!("auto-join:{}", network.ssid),
                on_off(Some(network.auto_join)),
                Kind::Toggle,
            ));
            fields.push(live(
                format!("low-data-mode:{}", network.ssid),
                on_off(Some(network.low_data_mode)),
                Kind::Toggle,
            ));
            fields.push(live(
                format!("limit-ip-tracking:{}", network.ssid),
                on_off(Some(network.limit_ip_tracking)),
                Kind::Toggle,
            ));
            fields.push(live(
                format!("private-address:{}", network.ssid),
                network.private_address_mode.as_deref().unwrap_or("default"),
                Kind::Cycle(&["default", "fixed", "rotating", "off"]),
            ));
            fields.push(live(
                format!("copy-network-password:{}", network.ssid),
                "confirm",
                Kind::Action,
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
    Page { id, label, fields }
}

fn live(key: impl Into<String>, value: &str, kind: Kind) -> LiveField {
    LiveField {
        key: key.into(),
        value: value.into(),
        kind,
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
        Kind::Fixed | Kind::Text | Kind::Action | Kind::File(_) => {}
        Kind::Toggle => {
            field.value = if field.value == "on" { "off" } else { "on" }.into();
        }
        Kind::Cycle(opts) => {
            let i = opts.iter().position(|o| *o == field.value).unwrap_or(0);
            field.value = opts[wrap(i, opts.len(), delta)].into();
        }
    }
}

fn file_prompt(key: &str) -> &'static str {
    match key {
        "desktop" => "Choose desktop wallpaper",
        "idle" => "Choose lock / idle image",
        "import-photo" => "Add photo to Wallpaper",
        "unblock" => "Choose a quarantined file to Open Anyway",
        "install" => "Choose a configuration profile",
        key if key.starts_with("add:") => "Choose an app or executable",
        _ => "Choose a file",
    }
}

fn choose_file(prompt: &str, filter: FileFilter) -> Option<String> {
    let prompt = prompt.replace('\\', "\\\\").replace('"', "\\\"");
    let types = match filter {
        FileFilter::Image => {
            r#"{"public.png","public.jpeg","public.heic","public.tiff","public.image","png","jpg","jpeg","heic","tif","tiff"}"#
        }
        FileFilter::App => {
            r#"{"com.apple.application-bundle","com.apple.application","public.unix-executable","app"}"#
        }
        FileFilter::Profile => r#"{"com.apple.mobileconfig","public.xml","mobileconfig"}"#,
        FileFilter::Any => "",
    };
    let script = if types.is_empty() {
        format!("POSIX path of (choose file with prompt \"{prompt}\")")
    } else {
        format!("POSIX path of (choose file of type {types} with prompt \"{prompt}\")")
    };
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(path)
    }
}

fn apply(page_id: &str, field: &LiveField) {
    if matches!(field.kind, Kind::Fixed) {
        return;
    }
    let result = if page_id == "appearance" {
        appearance::apply_field(&field.key, &field.value)
    } else if page_id == "wallpaper" {
        wallpaper::apply_field(&field.key, &field.value)
    } else if page_id == "wifi" {
        wifi::apply_field(&field.key, &field.value)
    } else if page_id == "bluetooth" {
        bluetooth::apply_field(&field.key, &field.value)
    } else if page_id == "battery" {
        battery::apply_field(&field.key, &field.value)
    } else if page_id == "network" {
        network::apply_field(&field.key, &field.value)
    } else if page_id == "vpn" {
        vpn::apply_field(&field.key, &field.value)
    } else if page_id == "desktop-dock" {
        desktop_dock::apply_field(&field.key, &field.value)
    } else if page_id == "trackpad" {
        trackpad::apply_field(&field.key, &field.value)
    } else if page_id == "privacy" {
        privacy::apply_field(&field.key, &field.value)
    } else if page_id == "profiles" {
        profiles::apply_field(&field.key, &field.value)
    } else if page_id == "accessibility" {
        accessibility::apply_field(&field.key, &field.value)
    } else if page_id == "spotlight" {
        spotlight::apply_field(&field.key, &field.value)
    } else if page_id == "keyboard" {
        keyboard::apply_field(&field.key, &field.value)
    } else if page_id == "mouse" {
        mouse::apply_field(&field.key, &field.value)
    } else if page_id == "notifications" {
        notifications::apply_field(&field.key, &field.value)
    } else if page_id == "sound" {
        sound::apply_field(&field.key, &field.value)
    } else if page_id == "focus" {
        focus::apply_field(&field.key, &field.value)
    } else {
        Ok(())
    };
    if let Err(e) = result {
        eprintln!("{} {} -> {}: {e}", page_id, field.key, field.value);
    }
}

fn fingerprint(st: &State) -> String {
    st.pages
        .iter()
        .flat_map(|p| {
            p.fields
                .iter()
                .map(|f| format!("{}:{}={}", p.id, f.key, f.value))
        })
        .collect()
}

fn refresh(st: &mut State) {
    let nav = st.nav;
    let field = st.field;
    st.pages = seed();
    st.nav = nav.min(st.pages.len().saturating_sub(1));
    st.field = field.min(st.pages[st.nav].fields.len().saturating_sub(1));
}

fn paint(ui: &AppWindow, state: &State) {
    let nav = state
        .pages
        .iter()
        .map(|p| NavItem {
            id: s(p.id),
            label: s(p.label),
        })
        .collect::<Vec<_>>();
    let page = &state.pages[state.nav];
    let fields = page
        .fields
        .iter()
        .map(|f| Field {
            key: s(&f.key),
            value: s(&f.value),
            editable: matches!(f.kind, Kind::Text),
        })
        .collect::<Vec<_>>();

    ui.set_nav(ModelRc::new(VecModel::from(nav)));
    ui.set_fields(ModelRc::new(VecModel::from(fields)));
    ui.set_selected_id(s(page.id));
    ui.set_page_title(s(page.id));
    ui.set_nav_index(state.nav as i32);
    ui.set_field_index(state.field as i32);
}

fn open_page_from_args(pages: &[Page]) -> usize {
    let mut requested = None;
    for arg in std::env::args().skip(1) {
        if let Some((_, page)) = arg.split_once("--page=") {
            requested = Some(page.to_owned());
            continue;
        }
        if arg.contains("Privacy_")
            || arg.starts_with("ss2://")
            || arg.contains("systempreferences")
        {
            if let Ok((service, client)) = privacy::handle_url(&arg) {
                eprintln!("privacy request {service} {}", client.unwrap_or_default());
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
    requested
        .and_then(|id| pages.iter().position(|page| page.id == id))
        .unwrap_or(0)
}

fn main() -> Result<(), slint::PlatformError> {
    let pages = seed();
    let nav = open_page_from_args(&pages);
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State {
        pages,
        nav,
        field: 0,
    }));
    paint(&ui, &state.borrow());

    let bind = |ui: &AppWindow, state: &Rc<RefCell<State>>| {
        let s = state.clone();
        let w = ui.as_weak();
        ui.on_move_nav(move |delta| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                st.nav = wrap(st.nav, st.pages.len(), delta);
                st.field = 0;
                paint(&ui, &st);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_move_field(move |delta| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let n = st.pages[st.nav].fields.len();
                st.field = wrap(st.field, n, delta);
                ui.set_field_index(st.field as i32);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_nudge_value(move |delta| {
            if let Some(ui) = w.upgrade() {
                let (page_id, kind, key) = {
                    let mut st = s.borrow_mut();
                    let n = st.pages[st.nav].fields.len();
                    let idx = ui.get_field_index().max(0) as usize;
                    if idx < n {
                        st.field = idx;
                    }
                    let nav = st.nav;
                    let i = st.field;
                    let page_id = st.pages[nav].id.to_string();
                    let field = st.pages[nav].fields.get(i);
                    let kind = field.map(|f| f.kind);
                    let key = field.map(|f| f.key.clone()).unwrap_or_default();
                    (page_id, kind, key)
                };
                match kind {
                    Some(Kind::Toggle | Kind::Cycle(_) | Kind::Action) => {
                        let mut st = s.borrow_mut();
                        let nav = st.nav;
                        let i = st.field;
                        if let Some(f) = st.pages[nav].fields.get_mut(i) {
                            nudge(f, delta);
                            let snapshot = f.clone();
                            apply(&page_id, &snapshot);
                        }
                        refresh(&mut st);
                        paint(&ui, &st);
                    }
                    Some(Kind::File(filter)) => {
                        // Drop the State borrow before the modal picker so the
                        // 800ms refresh timer cannot panic on RefCell.
                        if let Some(path) = choose_file(file_prompt(&key), filter) {
                            let mut st = s.borrow_mut();
                            let nav = st.nav;
                            let i = st.field;
                            if let Some(f) = st.pages[nav].fields.get_mut(i) {
                                f.value = path;
                                let snapshot = f.clone();
                                apply(&page_id, &snapshot);
                            }
                            refresh(&mut st);
                            paint(&ui, &st);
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
                let n = st.pages[st.nav].fields.len();
                if (index as usize) < n {
                    st.field = index as usize;
                    ui.set_field_index(st.field as i32);
                }
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_commit_field(move |index, value| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                let nav = st.nav;
                let index = index.max(0) as usize;
                let page_id = st.pages[nav].id.to_string();
                if let Some(field) = st.pages[nav].fields.get_mut(index) {
                    if matches!(field.kind, Kind::Text) {
                        field.value = value.to_string();
                        let snapshot = field.clone();
                        apply(&page_id, &snapshot);
                    }
                }
                refresh(&mut st);
                paint(&ui, &st);
            }
        });

        let s = state.clone();
        let w = ui.as_weak();
        ui.on_pick_nav(move |index| {
            if let Some(ui) = w.upgrade() {
                let mut st = s.borrow_mut();
                if (index as usize) < st.pages.len() {
                    st.nav = index as usize;
                    st.field = 0;
                    paint(&ui, &st);
                }
            }
        });
    };

    bind(&ui, &state);

    let poll_ui = ui.as_weak();
    let poll_state = state.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(800),
        move || {
            let Some(ui) = poll_ui.upgrade() else {
                return;
            };
            let mut st = poll_state.borrow_mut();
            let before = fingerprint(&st);
            refresh(&mut st);
            if fingerprint(&st) != before {
                paint(&ui, &st);
            }
        },
    );
    std::mem::forget(timer);

    ui.run()
}
