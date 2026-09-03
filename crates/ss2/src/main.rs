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
use system_settings_core::sip;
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
  ss2 get bluetooth [key]
  ss2 get battery [key]
  ss2 get network [key]
  ss2 get vpn [key]
  ss2 get focus
  ss2 get notifications
  ss2 get sound [key]
  ss2 get screen-time [key]
  ss2 get privacy [key]
  ss2 set appearance <key> <value>
  ss2 set wallpaper <key> <value>
  ss2 set wallpaper desktop|idle|import-photo <image-path>
  ss2 set wallpaper images <desktop> <idle> [placement]
  ss2 set wifi <key> <value>
  ss2 set bluetooth <key> <value>
  ss2 set battery <key> <value>
  ss2 set network <key> <value>
  ss2 set vpn connect|disconnect|remove <configuration-name>
  ss2 set vpn add-pppoe:<device>:<name> <account>,<password>
  ss2 set privacy <key> <value>
  ss2 set profiles install <mobileconfig-path>
  ss2 set desktop-dock|keyboard|mouse|trackpad|accessibility|spotlight <key> <value>

Appearance keys: theme liquid-glass accent highlight icon-tint icon-style
                 icon-theme sidebar wallpaper-tint scroll-bars scroll-click
Wallpaper keys:  placement saver-delay saver-mode
                 desktop idle import-photo (native file path / PNG)
                 (all-spaces / clock-* are read-only here)
Wifi keys:       power, low-data-mode:<SSID>, auto-join:<SSID>,
                 limit-ip-tracking:<SSID>, private-address:<SSID>,
                 join-network:<SSID>, join-enterprise:<SSID>=user,password,
                 network-password-access:<SSID>,
                 copy-network-password:<SSID>,
                 ask-to-join-networks, auto-hotspot, require-admin-*,
                 show-legacy-networks, proxy-auto-discovery,
                 proxy-auto-config, proxy-auto-config-url,
                 proxy-http/https/socks and matching -server/-port,
                 proxy-http/https/socks-credentials=server,port,user,password,
                 dns-servers, search-domains, proxy-bypass,
                 proxy-exclude-simple,
                 hardware-config, hardware-mtu, hardware-mtu-custom,
                 ipv4-config, ipv4-manual=address,subnet,router,
                 dhcp-client-id, renew-dhcp-lease,
                 ipv6-config, ipv6-manual=address,prefix,router,
                 netbios-name, workgroup, wins-servers, 8021x-profiles,
                 managed-wifi-profiles, run-diagnostics (root);
                 network/interface/IP/router/MAC
                 /known-networks/available-networks/personal-hotspots/auto-hotspot are read-only
Battery keys:    low-power-mode (asks for administrator authorization once)
                 optimized-charging (PowerUI SmartCharge, no admin prompt)
Network keys:    firewall firewall-stealth (writes ask for administrator authorization)
VPN keys:        configurations providers on-demand;
                 connect/disconnect/remove <name>;
                 add-pppoe:<device>:<name> account,password
Focus:           mode inventory and active assertion are read-only
Sound:           alert/input/output state and device inventory are read-only
Screen Time:     enabled, sharing, lock and management state are read-only
Privacy keys:    add:<service> <bundle-or-path>
                 grant:kTCCService*:client on|off
                 add-client service,path-or-bundle
                 revoke service,path-or-bundle
                 unblock <quarantined-app-or-binary>
                 handle-url <ss2://privacy?...|x-apple.systempreferences:?Privacy_*>
                 services: camera microphone photos full-disk screen-recording
                           accessibility documents downloads bluetooth contacts"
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
            } else if let Some(ssid) = key.and_then(|value| value.strip_prefix("private-address:"))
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
        "bluetooth" => {
            let status = bluetooth::get().map_err(|e| e.to_string())?;
            print_one("power", key, if status.power { "on" } else { "off" });
            print_one(
                "discoverable",
                key,
                if status.discoverable { "on" } else { "off" },
            );
            print_one("address", key, status.address.as_deref().unwrap_or("—"));
            print_one("chipset", key, status.chipset.as_deref().unwrap_or("—"));
            print_one("devices", key, status.devices.len());
            if key.is_none() || key == Some("devices") {
                for device in status.devices {
                    println!(
                        "device.{}={}|{}|{}",
                        device.address,
                        device.name,
                        if device.connected {
                            "connected"
                        } else {
                            "not-connected"
                        },
                        device.kind
                    );
                }
            }
            print_one("serial-ports", key, status.serial_ports.join(","));
            print_one(
                "auto-seek-keyboard",
                key,
                if status.auto_seek_keyboard {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "auto-seek-pointing",
                key,
                if status.auto_seek_pointing {
                    "on"
                } else {
                    "off"
                },
            );
            if key == Some("nearby") {
                match bluetooth::nearby_devices() {
                    Ok(devices) => {
                        print_one("nearby", key, devices.len());
                        for device in devices {
                            println!("nearby.{}={}|{}", device.address, device.name, device.kind);
                        }
                    }
                    Err(error) => return Err(error.to_string()),
                }
            }
        }
        "battery" => {
            let status = battery::get().map_err(|e| e.to_string())?;
            print_one(
                "low-power-mode",
                key,
                if status.low_power_mode { "on" } else { "off" },
            );
            print_one(
                "on-ac-power",
                key,
                if status.on_ac_power { "on" } else { "off" },
            );
            print_one("charging", key, if status.charging { "on" } else { "off" });
            print_one("charged", key, if status.charged { "on" } else { "off" });
            print_one(
                "percent",
                key,
                status
                    .percent
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one(
                "cycle-count",
                key,
                status
                    .cycle_count
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one("health", key, status.health.as_deref().unwrap_or("—"));
            print_one(
                "maximum-capacity",
                key,
                status
                    .maximum_capacity_percent
                    .map(|value| format!("{value}%"))
                    .unwrap_or_else(|| "—".into()),
            );
            print_one(
                "power-nap",
                key,
                if status.power_nap { "on" } else { "off" },
            );
            print_one(
                "wake-for-network",
                key,
                if status.wake_for_network { "on" } else { "off" },
            );
            print_one(
                "reduce-brightness",
                key,
                if status.reduce_brightness {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "display-sleep",
                key,
                status
                    .display_sleep_minutes
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one(
                "system-sleep",
                key,
                status
                    .system_sleep_minutes
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one("ups", key, if status.ups_present { "on" } else { "off" });
            print_one(
                "battery-usage",
                key,
                if status.battery_usage_available {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "optimized-charging",
                key,
                if status.optimized_charging {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "network" => {
            if let Some(name) = key.and_then(|k| k.strip_prefix("service-details:")) {
                let details = network::service_details(name).map_err(|e| e.to_string())?;
                print!("{details}");
                return Ok(());
            }
            let n = network::get().map_err(|e| e.to_string())?;
            print_one(
                "active-interface",
                key,
                n.active_interface.as_deref().unwrap_or("—"),
            );
            print_one(
                "ipv4-address",
                key,
                n.ipv4_address.as_deref().unwrap_or("—"),
            );
            print_one(
                "default-gateway",
                key,
                n.default_gateway.as_deref().unwrap_or("—"),
            );
            print_one(
                "firewall",
                key,
                if n.firewall_enabled { "on" } else { "off" },
            );
            print_one(
                "firewall-stealth",
                key,
                if n.firewall_stealth { "on" } else { "off" },
            );
            print_one(
                "firewall-block-all",
                key,
                if n.firewall_block_all { "on" } else { "off" },
            );
            print_one(
                "firewall-allow-signed",
                key,
                if n.firewall_allow_signed { "on" } else { "off" },
            );
            print_one(
                "firewall-allow-signed-app",
                key,
                if n.firewall_allow_signed_app {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("firewall-apps", key, n.firewall_apps.len());
            if key.is_none() || key == Some("firewall-apps") {
                for app in &n.firewall_apps {
                    println!(
                        "firewall-app.{}={}",
                        app.path,
                        if app.incoming_allowed {
                            "allow"
                        } else {
                            "block"
                        }
                    );
                }
            }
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
            print_one(
                "on-demand",
                key,
                if vpn.configurations.iter().any(|c| c.on_demand) {
                    "on"
                } else {
                    "off"
                },
            );
            if key.is_none() || key == Some("configurations") || key == Some("on-demand") {
                for configuration in &vpn.configurations {
                    println!(
                        "configuration.{}={}|on-demand:{}",
                        configuration.name,
                        if configuration.connected {
                            "connected"
                        } else if configuration.enabled {
                            "enabled"
                        } else {
                            "disabled"
                        },
                        if configuration.on_demand { "on" } else { "off" }
                    );
                }
            }
            if key.is_none() || key == Some("providers") {
                for provider in vpn.providers {
                    println!("provider={provider}");
                }
            }
        }
        "focus" => {
            let focus = focus::get().map_err(|e| e.to_string())?;
            println!("active={}", focus.active_mode.as_deref().unwrap_or("none"));
            println!(
                "share-across-devices={}",
                if focus.share_across_devices {
                    "on"
                } else {
                    "off"
                }
            );
            println!("allowed-apps={}", focus.allowed_app_count);
            println!(
                "add-focus={}",
                if focus.add_focus_available {
                    "available"
                } else {
                    "absent"
                }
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
            println!("per-app-alerts={}", status.per_app_alert_styles.len());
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
                if status.play_ui_sound_effects {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "volume-feedback",
                key,
                if status.play_volume_feedback {
                    "on"
                } else {
                    "off"
                },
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
            print_one(
                "alert-device",
                key,
                status.alert_device.as_deref().unwrap_or("—"),
            );
            print_one("output-balance", key, status.output_balance);
            print_one(
                "ambient-noise-reduction",
                key,
                match status.ambient_noise_reduction {
                    Some(true) => "on",
                    Some(false) => "off",
                    None => "absent",
                },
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
            print_one(
                "enabled",
                key,
                if status.screen_time_enabled {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "share-across-devices",
                key,
                if status.share_across_devices {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "lock-settings",
                key,
                if status.settings_locked { "on" } else { "off" },
            );
            print_one(
                "management",
                key,
                if status.management_enabled {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("app-limits", key, status.app_limit_count);
            print_one("downtime", key, status.downtime_count);
            print_one("always-allowed", key, status.always_allowed_count);
            print_one("content-privacy", key, status.restriction_count);
        }
        "desktop-dock" => {
            let status = desktop_dock::get().map_err(|e| e.to_string())?;
            print_one("autohide", key, if status.autohide { "on" } else { "off" });
            print_one("tile-size", key, status.tile_size);
            print_one("orientation", key, status.orientation);
            print_one(
                "show-recents",
                key,
                if status.show_recents { "on" } else { "off" },
            );
        }
        "displays" => {
            let status = displays::get().map_err(|e| e.to_string())?;
            print_one("name", key, status.name);
            print_one("resolution", key, status.resolution);
            print_one(
                "auto-brightness",
                key,
                if status.automatically_adjust_brightness {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "menu-bar" => {
            let status = menu_bar::get().map_err(|e| e.to_string())?;
            print_one("wifi", key, if status.wifi_visible { "on" } else { "off" });
            print_one(
                "battery",
                key,
                if status.battery_visible { "on" } else { "off" },
            );
            print_one(
                "clock",
                key,
                if status.clock_visible { "on" } else { "off" },
            );
        }
        "spotlight" => {
            let status = spotlight::get().map_err(|e| e.to_string())?;
            print_one(
                "indexing",
                key,
                if status.boot_volume_indexing {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "accessibility" => {
            let status = accessibility::get().map_err(|e| e.to_string())?;
            print_one(
                "voiceover",
                key,
                if status.voiceover { "on" } else { "off" },
            );
            print_one(
                "reduce-transparency",
                key,
                if status.reduce_transparency {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "siri" => {
            let status = siri::get().map_err(|e| e.to_string())?;
            print_one(
                "assistant",
                key,
                if status.assistant_enabled {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "dictation",
                key,
                if status.dictation_enabled {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "privacy" => {
            let status = privacy::get().map_err(|e| e.to_string())?;
            let pending = privacy::pending(&status);
            print_one("tcc-grants", key, status.user_grants.len());
            print_one("system-grants", key, status.system_grants.len());
            print_one("pending", key, pending.len());
            print_one(
                "gatekeeper",
                key,
                if status.gatekeeper_assessments {
                    "assessments-on"
                } else {
                    "assessments-off"
                },
            );
            if key.is_none() || key == Some("pending") {
                for grant in &pending {
                    println!(
                        "pending.{}={} scope={}",
                        grant.key(),
                        if grant.allowed() { "on" } else { "off" },
                        grant.scope
                    );
                }
            }
            if key.is_none() || key.is_some_and(|value| value.starts_with("grant:")) {
                for grant in status.user_grants.iter().chain(status.system_grants.iter()) {
                    let row = grant.key();
                    if key.is_none() || key == Some(row.as_str()) {
                        println!(
                            "{row}={} type={} scope={}",
                            if grant.allowed() { "on" } else { "off" },
                            grant.client_type,
                            grant.scope
                        );
                    }
                }
            }
        }
        "lock-screen" => {
            let status = lock_screen::get().map_err(|e| e.to_string())?;
            print_one(
                "guest",
                key,
                if status.guest_enabled { "on" } else { "off" },
            );
        }
        "touch-id" => {
            let status = touch_id::get().map_err(|e| e.to_string())?;
            print_one(
                "available",
                key,
                if status.biometrics_available {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "users-groups" => {
            let status = users_groups::get().map_err(|e| e.to_string())?;
            print_one("users", key, status.users.len());
            if key.is_none() {
                for user in status.users {
                    println!("user.{}={}", user.name, user.unique_id);
                }
            }
        }
        "keyboard" => {
            let status = keyboard::get().map_err(|e| e.to_string())?;
            print_one(
                "key-repeat",
                key,
                status
                    .key_repeat
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
        }
        "mouse" => {
            let status = mouse::get().map_err(|e| e.to_string())?;
            print_one(
                "natural-scroll",
                key,
                match status.natural_scroll {
                    Some(true) => "on",
                    Some(false) => "off",
                    None => "—",
                },
            );
        }
        "trackpad" => {
            let status = trackpad::get().map_err(|e| e.to_string())?;
            print_one(
                "tap-to-click",
                key,
                if status.tap_to_click { "on" } else { "off" },
            );
            print_one("pinch", key, if status.pinch { "on" } else { "off" });
        }
        "printers" => {
            let status = printers::get().map_err(|e| e.to_string())?;
            print_one("destinations", key, status.destinations.len());
        }
        "date-time" => {
            let status = date_time::get().map_err(|e| e.to_string())?;
            print_one("timezone", key, status.timezone);
        }
        "language-region" => {
            let status = language_region::get().map_err(|e| e.to_string())?;
            print_one("locale", key, status.locale);
        }
        "software-update" => {
            let status = software_update::get().map_err(|e| e.to_string())?;
            print_one("recommended", key, status.recommended.len());
        }
        "time-machine" => {
            let status = time_machine::get().map_err(|e| e.to_string())?;
            print_one("destinations", key, status.destinations);
        }
        "storage" => {
            let status = storage::get().map_err(|e| e.to_string())?;
            print_one("used", key, status.boot_used);
            print_one("avail", key, status.boot_avail);
        }
        "airdrop-handoff" => {
            let status = airdrop::get().map_err(|e| e.to_string())?;
            print_one("discoverable", key, status.discoverable_mode);
        }
        "login-items" => {
            let status = login_items::get().map_err(|e| e.to_string())?;
            print_one("items", key, status.item_lines);
        }
        "apple-account" => {
            let status = apple_account::get().map_err(|e| e.to_string())?;
            print_one(
                "configured",
                key,
                if status.configured { "on" } else { "off" },
            );
        }
        "profiles" => {
            let status = profiles::get().map_err(|e| e.to_string())?;
            print_one(
                "installed",
                key,
                if status.installed { "on" } else { "off" },
            );
        }
        "startup-disk" => {
            let status = startup_disk::get().map_err(|e| e.to_string())?;
            print_one("current", key, status.current);
        }
        "sharing" => {
            let status = sharing_pane::get().map_err(|e| e.to_string())?;
            print_one("ssh", key, if status.ssh_loaded { "on" } else { "off" });
        }
        "family" => print_presence(account_panes::family().map_err(|e| e.to_string())?, key),
        "passwords" => print_presence(account_panes::passwords().map_err(|e| e.to_string())?, key),
        "internet-accounts" => print_presence(
            account_panes::internet_accounts().map_err(|e| e.to_string())?,
            key,
        ),
        "game-center" => print_presence(
            account_panes::game_center().map_err(|e| e.to_string())?,
            key,
        ),
        "wallet" => print_presence(account_panes::wallet().map_err(|e| e.to_string())?, key),
        "headphones" => {
            print_presence(account_panes::headphones().map_err(|e| e.to_string())?, key)
        }
        "game-controllers" => print_presence(
            account_panes::game_controllers().map_err(|e| e.to_string())?,
            key,
        ),
        "cds-dvds" => print_presence(account_panes::cds_dvds().map_err(|e| e.to_string())?, key),
        "coverage" => print_presence(account_panes::coverage().map_err(|e| e.to_string())?, key),
        "transfer-reset" => print_presence(
            account_panes::transfer_reset().map_err(|e| e.to_string())?,
            key,
        ),
        "follow-up" => print_presence(account_panes::follow_up().map_err(|e| e.to_string())?, key),
        "classroom" => print_presence(account_panes::classroom().map_err(|e| e.to_string())?, key),
        "class-progress" => print_presence(
            account_panes::class_progress().map_err(|e| e.to_string())?,
            key,
        ),
        "home" => print_presence(account_panes::home().map_err(|e| e.to_string())?, key),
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
        _ => return Err(format!("unknown page '{page}'")),
    }
    Ok(())
}

fn cmd_set(page: &str, key: &str, value: &str) -> Result<(), String> {
    match page {
        "appearance" => appearance::apply_field(key, value).map_err(|e| e.to_string())?,
        "wallpaper" => wallpaper::apply_field(key, value).map_err(|e| e.to_string())?,
        "wifi" => wifi::apply_field(key, value).map_err(|e| e.to_string())?,
        "bluetooth" => bluetooth::apply_field(key, value).map_err(|e| e.to_string())?,
        "battery" => battery::apply_field(key, value).map_err(|e| e.to_string())?,
        "network" => network::apply_field(key, value).map_err(|e| e.to_string())?,
        "vpn" => vpn::apply_field(key, value).map_err(|e| e.to_string())?,
        "desktop-dock" => desktop_dock::apply_field(key, value).map_err(|e| e.to_string())?,
        "keyboard" => keyboard::apply_field(key, value).map_err(|e| e.to_string())?,
        "mouse" => mouse::apply_field(key, value).map_err(|e| e.to_string())?,
        "trackpad" => trackpad::apply_field(key, value).map_err(|e| e.to_string())?,
        "accessibility" => accessibility::apply_field(key, value).map_err(|e| e.to_string())?,
        "spotlight" => spotlight::apply_field(key, value).map_err(|e| e.to_string())?,
        "privacy" => privacy::apply_field(key, value).map_err(|e| e.to_string())?,
        "profiles" => profiles::apply_field(key, value).map_err(|e| e.to_string())?,
        "notifications" => notifications::apply_field(key, value).map_err(|e| e.to_string())?,
        "sound" => sound::apply_field(key, value).map_err(|e| e.to_string())?,
        "focus" => focus::apply_field(key, value).map_err(|e| e.to_string())?,
        "screen-time" => {
            return Err("Screen Time writes are mediated by ScreenTimeAgent".into());
        }
        _ => return Err(format!("cannot set page '{page}'")),
    }
    // Echo committed store.
    cmd_get(page, Some(key))?;
    Ok(())
}

fn print_presence(status: account_panes::Presence, want: Option<&str>) {
    print_one("present", want, if status.present { "on" } else { "off" });
    print_one("detail", want, status.detail);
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
    if let Some(ssid) = key.and_then(|value| value.strip_prefix("network-password-access:")) {
        match wifi::network_password(ssid) {
            Ok(password) => println!("network-password-access=available:{}-bytes", password.len()),
            Err(error) => println!("network-password-access=unavailable:{error}"),
        }
    }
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
    if key.is_none() || key == Some("available-networks") {
        match wifi::available_networks() {
            Ok(networks) => {
                print_one("available-networks", key, networks.len());
                if key == Some("available-networks") {
                    for (index, network) in networks.into_iter().enumerate() {
                        println!(
                            "available.{index}={}|{}|{}|{}|{}|{}",
                            network.ssid,
                            network.security,
                            network.channel,
                            network.phy_mode,
                            network
                                .signal_strength_dbm
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "—".into()),
                            network
                                .noise_dbm
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "—".into()),
                        );
                    }
                }
            }
            Err(error) if key == Some("available-networks") => {
                eprintln!("available-networks: {error}");
            }
            Err(_) => {}
        }
    }
    if key.is_none() || key == Some("personal-hotspots") {
        match wifi::personal_hotspots() {
            Ok(networks) => {
                print_one("personal-hotspots", key, networks.len());
                if key == Some("personal-hotspots") {
                    for (index, network) in networks.into_iter().enumerate() {
                        println!(
                            "hotspot.{index}={}|{}|{}|{}",
                            network.ssid,
                            network.security,
                            network.channel,
                            network
                                .signal_strength_dbm
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "—".into()),
                        );
                    }
                }
            }
            Err(error) if key == Some("personal-hotspots") => {
                eprintln!("personal-hotspots: {error}");
            }
            Err(_) => {}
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
        "proxy-http-auth",
        key,
        if http
            .as_ref()
            .map(|value| value.authenticated)
            .unwrap_or(false)
        {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "proxy-http-username",
        key,
        wifi::web_proxy_username_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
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
        "proxy-https-auth",
        key,
        if https
            .as_ref()
            .map(|value| value.authenticated)
            .unwrap_or(false)
        {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "proxy-https-username",
        key,
        wifi::secure_web_proxy_username_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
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
        "proxy-socks-auth",
        key,
        if socks
            .as_ref()
            .map(|value| value.authenticated)
            .unwrap_or(false)
        {
            "on"
        } else {
            "off"
        },
    );
    print_one(
        "proxy-socks-username",
        key,
        wifi::socks_proxy_username_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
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
        "proxy-exclude-simple",
        key,
        if wifi::proxy_exclude_simple_get().unwrap_or(false) {
            "on"
        } else {
            "off"
        },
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
    let ipv4_manual = format!(
        "{},{},{}",
        wifi::ipv4_address_get().ok().flatten().unwrap_or_default(),
        wifi::ipv4_subnet_mask_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
        wifi::ipv4_router_get().ok().flatten().unwrap_or_default()
    );
    print_one("ipv4-manual", key, ipv4_manual);
    print_one(
        "dhcp-client-id",
        key,
        wifi::dhcp_client_id_get()
            .ok()
            .flatten()
            .unwrap_or_default(),
    );
    print_one("renew-dhcp-lease", key, "action");
    print_one("run-diagnostics", key, "action");
    print_one(
        "8021x-profiles",
        key,
        wifi::profiles_8021x_get().unwrap_or_default().join(","),
    );
    print_one(
        "managed-wifi-profiles",
        key,
        wifi::managed_wifi_profiles_get()
            .unwrap_or_default()
            .join(","),
    );
    print_one("wifi-6e-mode", key, wifi::wifi_6e_mode_get());
    print_one("lockdown-join-confirmation", key, wifi::lockdown_join_get());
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
        && !key.unwrap().starts_with("join-network:")
        && !key.unwrap().starts_with("forget-network:")
        && !key.unwrap().starts_with("copy-network-password:")
        && !key.unwrap().starts_with("network-password-access:")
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
            "available-networks",
            "personal-hotspots",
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
            "proxy-http-auth",
            "proxy-http-username",
            "proxy-http-credentials",
            "proxy-https",
            "proxy-https-server",
            "proxy-https-port",
            "proxy-https-auth",
            "proxy-https-username",
            "proxy-https-credentials",
            "proxy-socks",
            "proxy-socks-server",
            "proxy-socks-port",
            "proxy-socks-auth",
            "proxy-socks-username",
            "proxy-socks-credentials",
            "dns-servers",
            "search-domains",
            "proxy-bypass",
            "proxy-exclude-simple",
            "hardware-config",
            "hardware-mtu",
            "hardware-mtu-custom",
            "ipv4-config",
            "ipv4-manual",
            "dhcp-client-id",
            "renew-dhcp-lease",
            "run-diagnostics",
            "8021x-profiles",
            "managed-wifi-profiles",
            "wifi-6e-mode",
            "lockdown-join-confirmation",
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
