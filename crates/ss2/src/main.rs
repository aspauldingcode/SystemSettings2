//! `ss2` — terminal client for system-settings-core.
//!
//! ```text
//! ss2 sip
//! ss2 get appearance [key]
//! ss2 get wallpaper [key]
//! ss2 get general
//! ss2 set appearance <key> <value>
//! ss2 set wallpaper <key> <value>
//! ss2 doctor
//! ```

use std::env;
use std::process::ExitCode;

use system_settings_core::appearance::{self, Appearance};
use system_settings_core::battery;
use system_settings_core::focus;
use system_settings_core::general;
use system_settings_core::network;
use system_settings_core::notifications;
use system_settings_core::screen_time;
use system_settings_core::sip;
use system_settings_core::sound;
use system_settings_core::vpn;
use system_settings_core::wallpaper::{self, WallpaperStatus};
use system_settings_core::wifi::{self, WifiStatus};

fn usage() -> ! {
    eprintln!(
        "\
ss2 — System Settings 2 CLI (crate stores, not a chrome clone)

Usage:
  ss2 sip
  ss2 doctor
  ss2 get appearance [key]
  ss2 get wallpaper [key]
  ss2 get general
  ss2 get wifi [key]
  ss2 get battery [key]
  ss2 get network [key]
  ss2 get vpn [key]
  ss2 get focus
  ss2 get notifications
  ss2 get sound [key]
  ss2 get screen-time [key]
  ss2 set appearance <key> <value>
  ss2 set wallpaper <key> <value>
  ss2 set wallpaper images <desktop> <idle> [placement]
  ss2 set wifi <key> <value>
  ss2 set battery <key> <value>
  ss2 set network <key> <value>
  ss2 set vpn connect|disconnect <configuration-name>

Appearance keys: theme liquid-glass accent highlight icon-tint icon-style
                 icon-theme sidebar wallpaper-tint scroll-bars scroll-click
Wallpaper keys:  placement saver-delay saver-mode
                 (all-spaces / clock-* are read-only here)
Wifi keys:       power, low-data-mode:<SSID>, auto-join:<SSID>,
                 limit-ip-tracking:<SSID>, private-address:<SSID>,
                 ask-to-join-networks, auto-hotspot, require-admin-*,
                 show-legacy-networks, proxy-auto-discovery,
                 proxy-auto-config, proxy-auto-config-url,
                 proxy-http/https/socks and matching -server/-port,
                 dns-servers, search-domains, proxy-bypass,
                 hardware-config, hardware-mtu, hardware-mtu-custom,
                 ipv4-config, dhcp-client-id, renew-dhcp-lease,
                 ipv6-config, ipv6-manual=address,prefix,router,
                 netbios-name, workgroup, wins-servers (root);
                 network/interface/IP/router/MAC
                 /known-networks/auto-hotspot are read-only
Battery keys:    low-power-mode (asks for administrator authorization once)
Network keys:    firewall firewall-stealth (writes ask for administrator authorization)
VPN keys:        configurations providers; connect/disconnect accepts a configuration name
Focus:           mode inventory and active assertion are read-only
Sound:           alert/input/output state and device inventory are read-only
Screen Time:     enabled, sharing, lock and management state are read-only"
    );
    std::process::exit(2);
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(cmd) = args.next() else {
        usage();
    };
    let result = match cmd.as_str() {
        "sip" => cmd_sip(),
        "doctor" => cmd_doctor(),
        "get" => {
            let Some(page) = args.next() else {
                usage();
            };
            cmd_get(&page, args.next().as_deref())
        }
        "set" => {
            let Some(page) = args.next() else {
                usage();
            };
            let Some(key) = args.next() else {
                usage();
            };
            // `ss2 set wallpaper images <desktop> <idle> [placement]`
            if page == "wallpaper" && key == "images" {
                let Some(desktop) = args.next() else {
                    usage();
                };
                let Some(idle) = args.next() else {
                    usage();
                };
                let scale = args.next().unwrap_or_else(|| "crop".into());
                match wallpaper::apply_images(&desktop, &idle, &scale) {
                    Ok(()) => {
                        let _ = cmd_get("wallpaper", None);
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                }
            } else {
                let Some(value) = args.next() else {
                    usage();
                };
                cmd_set(&page, &key, &value)
            }
        }
        "-h" | "--help" | "help" => usage(),
        other => {
            eprintln!("unknown command: {other}");
            usage();
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_sip() -> Result<(), String> {
    let s = sip::sip_status();
    println!(
        "sip={} config=0x{:x} disabled={}",
        if s.disabled { "off" } else { "on" },
        s.config,
        s.disabled
    );
    Ok(())
}

fn cmd_doctor() -> Result<(), String> {
    cmd_sip()?;
    let a = appearance::get().map_err(|e| e.to_string())?;
    print_appearance(&a, None);
    let w = wallpaper::status().map_err(|e| e.to_string())?;
    print_wallpaper(&w, None);
    let wf = wifi::get().map_err(|e| e.to_string())?;
    print_wifi(&wf, None);
    let g = general::get();
    println!(
        "general.name={} model={} ({}) {} {} hosted={}",
        g.about.name,
        g.about.model_name,
        g.about.model_year,
        g.about.os_name,
        g.about.os_version,
        general::hosted_panes().len()
    );
    Ok(())
}

fn cmd_get(page: &str, key: Option<&str>) -> Result<(), String> {
    match page {
        "appearance" => {
            let a = appearance::get().map_err(|e| e.to_string())?;
            print_appearance(&a, key);
        }
        "wallpaper" => {
            let w = wallpaper::status().map_err(|e| e.to_string())?;
            print_wallpaper(&w, key);
        }
        "wifi" => {
            if let Some(ssid) = key.and_then(|value| value.strip_prefix("low-data-mode:")) {
                let enabled = wifi::low_data_mode_get(ssid).map_err(|e| e.to_string())?;
                print_one(
                    &format!("low-data-mode:{ssid}"),
                    key,
                    if enabled { "on" } else { "off" },
                );
            } else if let Some(ssid) = key.and_then(|value| value.strip_prefix("auto-join:")) {
                let enabled = wifi::auto_join_get(ssid).map_err(|e| e.to_string())?;
                print_one(
                    &format!("auto-join:{ssid}"),
                    key,
                    if enabled { "on" } else { "off" },
                );
            } else if let Some(ssid) =
                key.and_then(|value| value.strip_prefix("limit-ip-tracking:"))
            {
                let enabled = wifi::limit_ip_tracking_get(ssid).map_err(|e| e.to_string())?;
                print_one(
                    &format!("limit-ip-tracking:{ssid}"),
                    key,
                    if enabled { "on" } else { "off" },
                );
            } else if let Some(ssid) =
                key.and_then(|value| value.strip_prefix("private-address:"))
            {
                let mode = wifi::private_address_mode_get(ssid)
                    .map_err(|e| e.to_string())?
                    .unwrap_or_else(|| "default".into());
                print_one(&format!("private-address:{ssid}"), key, mode);
            } else {
                let wf = wifi::get().map_err(|e| e.to_string())?;
                print_wifi(&wf, key);
            }
        }
        "battery" => {
            let lpm = battery::low_power_mode_get().map_err(|e| e.to_string())?;
            print_one("low-power-mode", key, if lpm { "on" } else { "off" });
        }
        "network" => {
            let n = network::get().map_err(|e| e.to_string())?;
            print_one(
                "active-interface",
                key,
                n.active_interface.as_deref().unwrap_or("—"),
            );
            print_one("ipv4-address", key, n.ipv4_address.as_deref().unwrap_or("—"));
            print_one(
                "default-gateway",
                key,
                n.default_gateway.as_deref().unwrap_or("—"),
            );
            print_one("firewall", key, if n.firewall_enabled { "on" } else { "off" });
            print_one(
                "firewall-stealth",
                key,
                if n.firewall_stealth { "on" } else { "off" },
            );
            if key.is_none() || key == Some("services") {
                for service in n.services {
                    println!(
                        "service.{}={}",
                        service.name,
                        if service.enabled { "on" } else { "off" }
                    );
                }
            }
        }
        "vpn" => {
            let vpn = vpn::get().map_err(|e| e.to_string())?;
            print_one("configurations", key, vpn.configurations.len());
            print_one("providers", key, vpn.providers.len());
            if key.is_none() {
                for configuration in vpn.configurations {
                    println!(
                        "configuration.{}={}",
                        configuration.name,
                        if configuration.connected {
                            "connected"
                        } else if configuration.enabled {
                            "enabled"
                        } else {
                            "disabled"
                        }
                    );
                }
                for provider in vpn.providers {
                    println!("provider={provider}");
                }
            }
        }
        "focus" => {
            let focus = focus::get().map_err(|e| e.to_string())?;
            println!(
                "active={}",
                focus.active_mode.as_deref().unwrap_or("none")
            );
            for mode in focus.modes {
                println!(
                    "mode.{}=active:{} visible:{} triggers:{} dim-lock:{} hide-badges:{} symbol:{}",
                    mode.name,
                    mode.active,
                    mode.visible,
                    mode.trigger_count,
                    mode.dims_lock_screen,
                    mode.hides_application_badges,
                    mode.symbol
                );
            }
        }
        "notifications" => {
            let status = notifications::get().map_err(|e| e.to_string())?;
            println!("apps={}", status.app_bundle_ids.len());
            println!("content-visibility={}", status.content_visibility);
            println!("sort-order={}", status.sort_order);
            println!("summarize-previews={}", status.summarize_previews);
            println!(
                "forwarded-sounds={}",
                status.play_forwarded_notification_sounds
            );
            println!("allow-when-sleeping={}", status.allow_when_display_sleeping);
            println!("allow-when-locked={}", status.allow_when_locked);
            println!("allow-when-mirroring={}", status.allow_when_mirroring);
        }
        "sound" => {
            let status = sound::get().map_err(|e| e.to_string())?;
            print_one("alert-sound", key, &status.alert_sound);
            print_one("alert-volume", key, status.alert_volume);
            print_one(
                "boot-chime",
                key,
                if status.play_boot_chime { "on" } else { "off" },
            );
            print_one(
                "ui-effects",
                key,
                if status.play_ui_sound_effects { "on" } else { "off" },
            );
            print_one(
                "volume-feedback",
                key,
                if status.play_volume_feedback { "on" } else { "off" },
            );
            print_one("output-volume", key, status.output_volume);
            print_one(
                "output-mute",
                key,
                if status.output_muted { "on" } else { "off" },
            );
            print_one("input-volume", key, status.input_volume);
            print_one(
                "default-output",
                key,
                status.default_output.as_deref().unwrap_or("—"),
            );
            print_one(
                "default-input",
                key,
                status.default_input.as_deref().unwrap_or("—"),
            );
            if key.is_none() || key == Some("devices") {
                for device in status.output_devices {
                    println!("output-device={}", device.name);
                }
                for device in status.input_devices {
                    println!("input-device={}", device.name);
                }
            }
        }
        "screen-time" => {
            let status = screen_time::get().map_err(|e| e.to_string())?;
            print_one("enabled", key, if status.screen_time_enabled { "on" } else { "off" });
            print_one(
                "share-across-devices",
                key,
                if status.share_across_devices { "on" } else { "off" },
            );
            print_one(
                "lock-settings",
                key,
                if status.settings_locked { "on" } else { "off" },
            );
            print_one(
                "management",
                key,
                if status.management_enabled { "on" } else { "off" },
            );
        }
        "general" => {
            let g = general::get();
            let a = &g.about;
            println!("name={}", a.name);
            println!("model={}", a.model_name);
            if !a.model_year.is_empty() {
                println!("config={}", a.model_year);
            }
            println!("model-id={}", a.model_id);
            println!("chip={}", a.chip);
            println!("memory={}", a.memory);
            println!("serial={}", a.serial);
            println!("macos={}", a.os_name);
            println!("version={}", a.os_version);
            println!("build={}", a.build);
            println!("sip={}", g.sip);
            for p in general::hosted_panes() {
                println!("hosted.{}={}", p.id, p.title);
            }
        }
        _ => return Err(format!(
            "unknown page '{page}' (appearance|wallpaper|general|wifi|battery|network|vpn|focus|notifications|sound|screen-time)"
        )),
    }
    Ok(())
}

fn cmd_set(page: &str, key: &str, value: &str) -> Result<(), String> {
    match page {
        "appearance" => appearance::apply_field(key, value).map_err(|e| e.to_string())?,
        "wallpaper" => wallpaper::apply_field(key, value).map_err(|e| e.to_string())?,
        "wifi" => wifi::apply_field(key, value).map_err(|e| e.to_string())?,
        "battery" => battery::apply_field(key, value).map_err(|e| e.to_string())?,
        "network" => network::apply_field(key, value).map_err(|e| e.to_string())?,
        "vpn" => vpn::apply_field(key, value).map_err(|e| e.to_string())?,
        _ => return Err(format!("cannot set page '{page}'")),
    }
    // Echo committed store.
    cmd_get(page, Some(key))?;
    Ok(())
}

fn print_one(key: &str, want: Option<&str>, value: impl std::fmt::Display) {
    if want.is_none() || want == Some(key) {
        println!("{key}={value}");
    }
}

fn print_appearance(a: &Appearance, key: Option<&str>) {
    print_one("theme", key, a.theme.as_str());
    print_one("liquid-glass", key, a.glass.as_str());
    print_one("accent", key, a.accent.as_str());
    print_one("highlight", key, appearance::highlight_label(&a.highlight));
    print_one("icon-tint", key, &a.icon_tint);
    print_one("icon-style", key, a.icon_style.as_str());
    print_one("icon-theme", key, a.icon_theme.as_str());
    print_one("sidebar", key, a.sidebar.as_str());
    print_one(
        "wallpaper-tint",
        key,
        if a.wallpaper_tint { "on" } else { "off" },
    );
    print_one("scroll-bars", key, a.scroll_bars.as_str());
    print_one("scroll-click", key, a.scroll_click.as_str());
    if key.is_some()
        && ![
            "theme",
            "liquid-glass",
            "accent",
            "highlight",
            "icon-tint",
            "icon-style",
            "icon-theme",
            "sidebar",
            "wallpaper-tint",
            "scroll-bars",
            "scroll-click",
        ]
        .contains(&key.unwrap())
    {
        eprintln!("unknown appearance key '{}'", key.unwrap());
        std::process::exit(2);
    }
}

fn print_wallpaper(w: &WallpaperStatus, key: Option<&str>) {
    print_one(
        "all-spaces",
        key,
        if w.show_on_all_spaces { "on" } else { "off" },
    );
    print_one("placement", key, w.placement.as_str());
    print_one("desktop", key, w.desktop.as_deref().unwrap_or("—"));
    print_one("idle", key, w.idle.as_deref().unwrap_or("—"));
    print_one(
        "saver-delay",
        key,
        format_delay(w.screen_saver_idle_seconds),
    );
    print_one("saver-mode", key, w.screen_saver_mode.as_str());
    print_one(
        "clock-font",
        key,
        format!("{}/{}", w.clock.font, w.clock.weight),
    );
    if key.is_some()
        && ![
            "all-spaces",
            "placement",
            "desktop",
            "idle",
            "saver-delay",
            "saver-mode",
            "clock-font",
        ]
        .contains(&key.unwrap())
    {
        eprintln!("unknown wallpaper key '{}'", key.unwrap());
        std::process::exit(2);
    }
}

fn print_wifi(w: &WifiStatus, key: Option<&str>) {
    print_one("power", key, if w.power { "on" } else { "off" });
    print_one(
        "current-network",
        key,
        w.current_network.as_deref().unwrap_or("—"),
    );
    print_one(
        "current-security",
        key,
        w.current_security.as_deref().unwrap_or("—"),
    );
    print_one(
        "signal-strength",
        key,
        w.signal_strength_dbm
            .map(|value| format!("{value} dBm"))
            .unwrap_or_else(|| "—".into()),
    );
    print_one("interface", key, &w.interface);
    print_one(
        "ipv4-address",
        key,
        w.ipv4_address.as_deref().unwrap_or("—"),
    );
    print_one("router", key, w.router.as_deref().unwrap_or("—"));
    print_one(
        "wifi-address",
        key,
        w.wifi_address.as_deref().unwrap_or("—"),
    );
    print_one(
        "hardware-address",
        key,
        w.hardware_address.as_deref().unwrap_or("—"),
    );
    print_one("known-networks", key, w.known_network_count);
    if key == Some("known-networks") {
        if let Ok(networks) = wifi::known_networks() {
            for network in networks {
                println!(
                    "network.{}.auto-join={}",
                    network.ssid,
                    if network.auto_join { "on" } else { "off" }
                );
                println!(
                    "network.{}.low-data-mode={}",
                    network.ssid,
                    if network.low_data_mode { "on" } else { "off" }
                );
                println!(
                    "network.{}.limit-ip-tracking={}",
                    network.ssid,
                    if network.limit_ip_tracking {
                        "on"
                    } else {
                        "off"
                    }
                );
                println!(
                    "network.{}.private-address={}",
                    network.ssid,
                    network.private_address_mode.as_deref().unwrap_or("default")
                );
                println!(
                    "network.{}.security-types={:?}",
                    network.ssid, network.security_types
                );
            }
        }
    }
    print_one(
        "ask-to-join-networks",
        key,
        wifi::ask_join_networks_mode().unwrap_or_else(|_| "notify".into()),
    );
    print_one(
        "require-admin-network-change",
        key,
        if wifi::require_admin_network_change_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "require-admin-power-toggle",
        key,
        if wifi::require_admin_power_toggle_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "show-legacy-networks",
        key,
        if wifi::legacy_networks_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "auto-hotspot",
        key,
        wifi::auto_hotspot_mode().unwrap_or_else(|_| "Automatic".into()),
    );
    print_one(
        "proxy-auto-discovery",
        key,
        if wifi::proxy_auto_discovery_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "proxy-auto-config",
        key,
        if wifi::proxy_auto_config_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "proxy-auto-config-url",
        key,
        wifi::proxy_auto_config_url_get()
            .ok()
            .flatten()
            .unwrap_or_else(|| "—".into()),
    );
    print_one(
        "proxy-http",
        key,
        if wifi::web_proxy_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    let http = wifi::web_proxy_endpoint_get().ok();
    print_one(
        "proxy-http-server",
        key,
        http.as_ref()
            .map(|value| value.server.as_str())
            .unwrap_or(""),
    );
    print_one(
        "proxy-http-port",
        key,
        http.as_ref()
            .map(|value| value.port.to_string())
            .unwrap_or_else(|| "0".into()),
    );
    print_one(
        "proxy-https",
        key,
        if wifi::secure_web_proxy_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    let https = wifi::secure_web_proxy_endpoint_get().ok();
    print_one(
        "proxy-https-server",
        key,
        https
            .as_ref()
            .map(|value| value.server.as_str())
            .unwrap_or(""),
    );
    print_one(
        "proxy-https-port",
        key,
        https
            .as_ref()
            .map(|value| value.port.to_string())
            .unwrap_or_else(|| "0".into()),
    );
    print_one(
        "proxy-socks",
        key,
        if wifi::socks_proxy_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
    );
    let socks = wifi::socks_proxy_endpoint_get().ok();
    print_one(
        "proxy-socks-server",
        key,
        socks
            .as_ref()
            .map(|value| value.server.as_str())
            .unwrap_or(""),
    );
    print_one(
        "proxy-socks-port",
        key,
        socks
            .as_ref()
            .map(|value| value.port.to_string())
            .unwrap_or_else(|| "0".into()),
    );
    print_one(
        "dns-servers",
        key,
        wifi::dns_servers_get().unwrap_or_default().join(","),
    );
    print_one(
        "search-domains",
        key,
        wifi::search_domains_get().unwrap_or_default().join(","),
    );
    print_one(
        "proxy-bypass",
        key,
        wifi::proxy_bypass_domains_get()
            .unwrap_or_default()
            .join(","),
    );
    print_one(
        "hardware-config",
        key,
        if wifi::hardware_manual_get().unwrap_or(false) {
            "manual"
        } else {
            "automatic"
        },
    );
    let mtu = wifi::hardware_mtu_get().unwrap_or(1500);
    print_one(
        "hardware-mtu",
        key,
        if mtu == 1500 { "standard" } else { "custom" },
    );
    print_one("hardware-mtu-custom", key, mtu.to_string());
    print_one(
        "ipv4-config",
        key,
        wifi::ipv4_config_get().unwrap_or_else(|_| "unknown".into()),
    );
    print_one(
        "dhcp-client-id",
        key,
        wifi::dhcp_client_id_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
    );
    print_one("renew-dhcp-lease", key, "action");
    print_one(
        "ipv6-config",
        key,
        wifi::ipv6_config_get().unwrap_or_else(|_| "unknown".into()),
    );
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
    print_one("ipv6-manual", key, ipv6_manual);
    print_one("netbios-name", key, wifi::netbios_name_get());
    print_one("workgroup", key, wifi::workgroup_get());
    print_one("wins-servers", key, wifi::wins_servers_get().join(","));
    print_one("wins-reset", key, "action");
    if key.is_some()
        && ![
            "power",
            "current-network",
            "current-security",
            "signal-strength",
            "interface",
            "ipv4-address",
            "router",
            "wifi-address",
            "hardware-address",
            "known-networks",
            "ask-to-join-networks",
            "auto-hotspot",
            "require-admin-network-change",
            "require-admin-power-toggle",
            "show-legacy-networks",
            "proxy-auto-discovery",
            "proxy-auto-config",
            "proxy-auto-config-url",
            "proxy-http",
            "proxy-http-server",
            "proxy-http-port",
            "proxy-https",
            "proxy-https-server",
            "proxy-https-port",
            "proxy-socks",
            "proxy-socks-server",
            "proxy-socks-port",
            "dns-servers",
            "search-domains",
            "proxy-bypass",
            "hardware-config",
            "hardware-mtu",
            "hardware-mtu-custom",
            "ipv4-config",
            "dhcp-client-id",
            "renew-dhcp-lease",
            "ipv6-config",
            "ipv6-manual",
            "netbios-name",
            "workgroup",
            "wins-servers",
            "wins-reset",
        ]
        .contains(&key.unwrap())
    {
        eprintln!("unknown wifi key '{}'", key.unwrap());
        std::process::exit(2);
    }
}

fn format_delay(seconds: i32) -> String {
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
