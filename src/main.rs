use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ModelRc, SharedString, VecModel};
use system_settings_core::appearance::{self, Appearance};
use system_settings_core::battery;
use system_settings_core::focus;
use system_settings_core::general;
use system_settings_core::network;
use system_settings_core::notifications;
use system_settings_core::screen_time;
use system_settings_core::sound;
use system_settings_core::vpn;
use system_settings_core::wallpaper;
use system_settings_core::wifi;

slint::include_modules!();

#[derive(Clone)]
enum Kind {
    Toggle,
    Cycle(&'static [&'static str]),
    Text,
    Action,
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
            Kind::Fixed,
        ),
        live(
            "idle",
            &short_url(w.as_ref().and_then(|s| s.idle.as_deref())),
            Kind::Fixed,
        ),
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
        page("battery", "05  battery", battery_fields()),
        page("network", "06  network", network_fields()),
        page("vpn", "07  vpn", vpn_fields()),
        page("focus", "08  focus", focus_fields()),
        page("notifications", "09  notifications", notification_fields()),
        page("sound", "10  sound", sound_fields()),
        page("screen-time", "11  screen time", screen_time_fields()),
    ]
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
    let mut fields = vec![live("active", active_name, Kind::Fixed)];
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
    let mut fields = vec![
        live(
            "configurations",
            &configuration_count.to_string(),
            Kind::Fixed,
        ),
        live("providers", &provider_count.to_string(), Kind::Fixed),
    ];
    if let Some(provider) = vpn.and_then(|status| status.providers.into_iter().next()) {
        fields.push(live("provider", &provider, Kind::Fixed));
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
    fields
}

fn battery_fields() -> Vec<LiveField> {
    let lpm = battery::low_power_mode_get().unwrap_or(false);
    vec![live(
        "low-power-mode",
        if lpm { "on" } else { "off" },
        Kind::Toggle,
    )]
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
        live("renew-dhcp-lease", "run", Kind::Action),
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
    ];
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
        Kind::Fixed | Kind::Text | Kind::Action => {}
        Kind::Toggle => {
            field.value = if field.value == "on" { "off" } else { "on" }.into();
        }
        Kind::Cycle(opts) => {
            let i = opts.iter().position(|o| *o == field.value).unwrap_or(0);
            field.value = opts[wrap(i, opts.len(), delta)].into();
        }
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
    } else if page_id == "battery" {
        battery::apply_field(&field.key, &field.value)
    } else if page_id == "network" {
        network::apply_field(&field.key, &field.value)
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

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State {
        pages: seed(),
        nav: 0,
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
                let mut st = s.borrow_mut();
                let n = st.pages[st.nav].fields.len();
                let idx = ui.get_field_index().max(0) as usize;
                if idx < n {
                    st.field = idx;
                }
                let nav = st.nav;
                let i = st.field;
                let page_id = st.pages[nav].id.to_string();
                if let Some(f) = st.pages[nav].fields.get_mut(i) {
                    if matches!(f.kind, Kind::Toggle | Kind::Cycle(_) | Kind::Action) {
                        nudge(f, delta);
                        let snapshot = f.clone();
                        apply(&page_id, &snapshot);
                    }
                }
                refresh(&mut st);
                paint(&ui, &st);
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
