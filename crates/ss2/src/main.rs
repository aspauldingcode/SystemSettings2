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
use system_settings_core::catalog;
use system_settings_core::date_time;
use system_settings_core::desktop_dock;
use system_settings_core::displays;
use system_settings_core::focus;
use system_settings_core::general;
use system_settings_core::keyboard;
use system_settings_core::language_region;
use system_settings_core::lock_screen;
use system_settings_core::location;
use system_settings_core::login_items;
use system_settings_core::menu_bar;
use system_settings_core::mouse;
use system_settings_core::network;
use system_settings_core::notifications;
use system_settings_core::passwords;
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
  ss2 catalog [section]
  ss2 route <x-apple.systempreferences:…|ss2://privacy?…>
  ss2 get appearance [key]
  ss2 get general [--reveal]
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
  ss2 get lock-screen [key]
  ss2 get displays [key]
  ss2 get menu-bar [key]
  ss2 get airdrop-handoff [key]
  ss2 get login-items [key]
  ss2 get date-time [key]
  ss2 get language-region [key]
  ss2 set appearance <key> <value>
  ss2 set wallpaper <key> <value>
  ss2 set wallpaper desktop|idle|import-photo <image-path>
  ss2 set wallpaper images <desktop> <idle> [placement]
  ss2 set wallpaper selection <gallery-id>
  ss2 set wallpaper color <preset|shuffle|random|#rrggbb>
  ss2 set wallpaper shuffle-interval <every-30-minutes|on-login|…>
  ss2 set wallpaper shuffle-randomly on|off
  ss2 set wallpaper gradient on|off
  ss2 set wallpaper all-spaces on|off
  ss2 get wallpaper gallery
  ss2 set wifi <key> <value>
  ss2 set bluetooth power|discoverable|device:<address> on|off
  ss2 set battery <key> <value>
  ss2 set network <key> <value>
  ss2 set vpn connect|disconnect|remove <configuration-name>
  ss2 set vpn session:<name> on|off
  ss2 set vpn add-pppoe:<device>:<name> <account>,<password>
  ss2 set privacy <key> <value>
  ss2 set privacy analytics-share-siri|analytics-assistive-voice|analytics-share-icloud on|off
  ss2 set privacy advertising-personalized on|off
  ss2 set privacy advertising-acknowledge-consent run
  ss2 set privacy apple-intelligence-report off|15-minutes|7-days
  ss2 set privacy location-access-report off|7-days
  ss2 set profiles install <mobileconfig-path>
  ss2 set <section> <key> <value>   (see ss2 catalog; SET rows only)
  ss2 set desktop-dock|keyboard|mouse|trackpad|accessibility|spotlight|sound|siri|menu-bar|general|screen-time|touch-id|users-groups|printers|apple-account|icloud|lock-screen|displays|airdrop-handoff|passwords|date-time|language-region <key> <value>

Desktop & Dock: size small|medium|large
                 magnification off|small|large
                 orientation left|bottom|right
                 minimize-effect genie|scale
                 title-bar-double-click minimize|zoom|fill
                 minimize-to-application|autohide|animate-opening
                 show-process-indicators|show-recents on|off
                 tile-margins|tile-option-accelerator|ask-to-keep-changes
                 close-windows-when-quitting|rearrange-spaces on|off
                 show-desktop-items|show-stage-manager-items|show-recent-apps
                 show-desktop-widgets|show-stage-manager-widgets
                 tile-on-edge-drag|tile-on-menu-bar|switch-space-on-activate
                 group-windows-by-application|separate-spaces
                 mission-control-top-drag on|off
                 click-wallpaper always|stage-manager
                 stage-manager-windows all-at-once|one-at-a-time
                 dim-widgets automatic|always|never
                 prefer-tabs never|always|in-full-screen
                 hot-corner-top-left|top-right|bottom-left|bottom-right
                 off|mission-control|application-windows|desktop|apps|…
                 stage-manager on|off
                 default-browser safari|chrome|firefox|…
                 shortcuts run

Menu Bar keys:   hide-menu-bar never|desktop-only|fullscreen-only|always
                 clock-show-am-pm|clock-show-date|clock-show-day on|off
                 wifi-visible|bluetooth-visible|… never|when-active|always
AirDrop keys:    discoverable GET; handoff on|off; iphone-widgets / airplay-receiver GET
Login Items:     open-at-login / background / items GET (BTM inventory)
Keyboard keys:   key-repeat-rate|delay-until-repeat|press-globe-key-to|…
                 keyboard-brightness dim|low|medium|high|bright
                 shortcut:<id> on|off (AppleSymbolicHotKeys enable)
                 combo:<id> option-command-d (remap)
                 restore-defaults run
                 modifier-caps-lock|control|option|command|globe GET
Displays keys:   resolution 1680x1050|…; brightness 0-100 (dim|medium|bright)
Appearance keys: theme liquid-glass liquid-glass-tint-amount accent highlight
                 icon-tint icon-style icon-theme sidebar wallpaper-tint
                 scroll-bars scroll-click
Wallpaper keys:  all-spaces on|off; placement saver-delay saver-mode
                 lock-screen-settings run
                 desktop idle import-photo (native file path / PNG)
                 selection color custom-color dynamic-style
                 shuffle-interval shuffle-randomly gradient
                 clock-font clock-weight clock-large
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
Network keys:    firewall firewall-stealth firewall-block-all firewall-allow-signed
                 firewall-allow-signed-app firewall-app-incoming:<path> on|off
                 firewall-app-add:<path> / firewall-app-remove:<path> run
                 (firewall writes use passwordless sudo; each needs administrator authorization)
VPN keys:        configurations providers on-demand;
                 connect/disconnect/remove <name>;
                 add-pppoe:<device>:<name> account,password
Focus:           mode inventory and active assertion are read-only
AirDrop:         discoverable GET (off|contacts-only|everyone)
                 handoff on|off
                 iphone-widgets / airplay-receiver are GET
Passwords:       autofill-passwords-passkeys / autofill-from-passwords /
                 delete-after-use on|off; set-up-codes-in passwords (otpauth LS)
Login Items:     open-at-login / background / items / background:<id> are GET
Sound:           alert-sound (14 Settings names; previews on set), play-alert;
                 ui-effects|volume-feedback on|off; alert-volume 0-100;
                 default-output default-input (CoreAudio default device);
                 output-volume 0-100; output-muted on|off
Siri:            assistant-enabled dictation-enabled apple-intelligence
                 listen-for language voice siri-responses;
                 learn-from:<bundle> show-suggestions:<bundle>
                 keyboard-shortcut / delete-history are GET
Displays:        brightness 0-100; night-shift; true-tone;
                 auto-brightness; resolution 1680x1050|1440x900|…
Date & Time:     24-hour-time on|off; timezone / clock / automatic GET
Language:        temperature celsius|fahrenheit; measurement metric|us|uk
                 first-day-of-week sunday|…; date-format m-d-yy|d-m-yy|…
                 number-format comma-dot|dot-comma|space-dot|space-comma
                 live-text on|off; locale / languages / calendar GET
Bluetooth:       power discoverable on|off; connect disconnect forget <address>
Screen Time:     app-website-activity / enabled, share-across-devices,
                 lock-passcode, lock-settings off
Touch ID:        password old,new | password run (after auth + new-password + verify)
                 unlock|applepay|stores|autofill|fast-user-switching on|off
                 apple-watch:<id> on|off
                 enroll <password> | enroll done | enroll-name <name>
                 delete-fingerprint <name>,<password>
                 rename-fingerprint:<name-or-uuid> <new>
Users & Groups:  guest, guest-shared-folders on|off
                 automatic-login off|<user>[,password]
                 allow-admin:<user> on|off
                 full-name:<user> <name>
                 add name,full-name,password[,admin|standard]
                 remove:<user> run
                 picture / picture-photos / picture-camera <path>
                 picture-suggestion animals-owl
                 picture-emoji 😀,blue
                 picture-monogram 8A,purple
                 picture-memoji cat
                 picture-source memoji|emoji|monogram|camera|photos|suggestions
Lock Screen:     start-screen-saver|display-off-on-battery|display-off-on-power-adapter
                 1-minute|2-minutes|3-minutes|5-minutes|10-minutes|20-minutes
                 30-minutes|1-hour|1-hour-30-minutes|2-hours|2-hours-30-minutes
                 3-hours|never
                 require-password is GET (sysadminctl -password)
                 clock-font|clock-weight|clock-large
Printers:        default <name>, sharing on|off
                 add name[,uri][,ppd]
                 remove:<name> run
                 share:<name> on|off
Sharing:         remote-login|screen-sharing|file-sharing|content-caching|media-sharing
                 |media-sharing-home|media-sharing-guests
                 |remote-application-scripting|bluetooth-sharing|printer-sharing
                 |remote-management|internet-sharing (GET on|off)
                 internet-sharing-from|internet-sharing-to|computer-name|local-hostname (GET)
                 library-name (GET); media-sharing-photos on|off
Apple Account:   optimize-storage, icloud-drive, photos, mail, …
                 private-relay / hide-my-email / custom-email (GET —)
                 family on|off, member:<id>, member-picture:<id>, device:<id>, picture
                 add-member, recommended, purchase-sharing, location-sharing (GET)
Privacy keys:    add:<service> <bundle-or-path>
                 grant:kTCCService*:client on|off
                 add-client service,path-or-bundle
                 revoke service,path-or-bundle
                 unblock <quarantined-app-or-binary>
                 tcc-restore <absolute snapshot path>  (re-snapshots first)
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
        "catalog" => cmd_catalog(args.next().as_deref()),
        "route" => cmd_route(args.next().as_deref()),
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
                let Some(first) = args.next() else {
                    usage();
                };
                let rest: Vec<String> = args.collect();
                let value = if rest.is_empty() {
                    first
                } else {
                    std::iter::once(first)
                        .chain(rest)
                        .collect::<Vec<_>>()
                        .join(" ")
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
            print_one("low-power-mode", key, &status.low_power_mode_setting);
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
                "slightly-dim-display-on-battery",
                key,
                if status.slightly_dim_display_on_battery {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "prevent-sleep-on-power-adapter",
                key,
                if status.prevent_sleep_on_power_adapter {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "put-hard-disks-to-sleep",
                key,
                &status.put_hard_disks_to_sleep,
            );
            print_one(
                "wake-for-network-access",
                key,
                &status.wake_for_network_access,
            );
            print_one(
                "optimize-video-streaming-on-battery",
                key,
                if status.optimize_video_streaming_on_battery {
                    "on"
                } else {
                    "off"
                },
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
            let want_history = key.is_none()
                || matches!(
                    key,
                    Some("usage-period")
                        | Some("last-charged-to")
                        | Some("last-charged-when")
                        | Some("battery-level")
                        | Some("screen-on")
                );
            let history = if want_history {
                battery::usage_history().map_err(|e| e.to_string())?
            } else {
                battery::UsageHistory {
                    period: battery::usage_period(),
                    last_charged_to: None,
                    last_charged_line: String::new(),
                    last_charged_when: String::new(),
                    battery_level: Vec::new(),
                    screen_on: Vec::new(),
                    screen_on_max: 60,
                    axis: String::new(),
                }
            };
            print_one("usage-period", key, &history.period);
            print_one(
                "last-charged-to",
                key,
                &history
                    .last_charged_to
                    .map(|level| level.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one("last-charged-when", key, &history.last_charged_when);
            print_one(
                "battery-level",
                key,
                &history
                    .battery_level
                    .iter()
                    .map(|bar| bar.value.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            );
            print_one(
                "screen-on",
                key,
                &history
                    .screen_on
                    .iter()
                    .map(|bar| bar.minutes.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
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
                        if app.incoming_allowed { "on" } else { "off" }
                    );
                }
            }
            if let Some(path) = key.and_then(|k| k.strip_prefix("firewall-app.")) {
                if let Some(app) = n.firewall_apps.iter().find(|app| app.path == path) {
                    print_one(
                        &format!("firewall-app.{path}"),
                        key,
                        if app.incoming_allowed { "on" } else { "off" },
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
            print_one("apps", key, status.app_bundle_ids.len());
            print_one("content-visibility", key, status.content_visibility);
            print_one("sort-order", key, status.sort_order);
            print_one(
                "summarize-previews",
                key,
                if status.summarize_previews { "on" } else { "off" },
            );
            print_one(
                "forwarded-sounds",
                key,
                if status.play_forwarded_notification_sounds {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "allow-when-sleeping",
                key,
                if status.allow_when_display_sleeping {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "allow-when-locked",
                key,
                if status.allow_when_locked { "on" } else { "off" },
            );
            print_one(
                "allow-when-mirroring",
                key,
                if status.allow_when_mirroring {
                    "on"
                } else {
                    "off"
                },
            );
            if key.is_none() || key.is_some_and(|value| value.starts_with("app:")) {
                for (bundle, style) in &status.per_app_alert_styles {
                    let row = format!("app:{bundle}");
                    if key.is_none() || key == Some(row.as_str()) {
                        println!("{row}={style}");
                    }
                }
            }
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
                "output-muted",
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
                "app-website-activity",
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
                "screen-distance",
                key,
                if status.screen_distance { "on" } else { "off" },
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
            print_one(
                "communication-limits",
                key,
                screen_time::communication_policy_label(status.communication_policy),
            );
            print_one(
                "communication-safety",
                key,
                if status.communication_safety_sending || status.communication_safety_receiving {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("app-limits", key, status.app_limit_count);
            print_one("downtime", key, status.downtime_count);
            print_one("always-allowed", key, status.always_allowed_count);
            print_one("content-privacy", key, status.restriction_count);
            if key.is_none() || key == Some("app-limits") {
                for limit in &status.app_limits {
                    println!("app-limit={limit}");
                }
            }
            if key.is_none() || key == Some("always-allowed") {
                for app in &status.always_allowed {
                    println!("always-allowed-app={app}");
                }
            }
        }
        "desktop-dock" => {
            let status = desktop_dock::get().map_err(|e| e.to_string())?;
            print_one("size", key, status.size);
            print_one("magnification", key, status.magnification);
            print_one("orientation", key, status.orientation);
            print_one("minimize-effect", key, status.minimize_effect);
            print_one(
                "title-bar-double-click",
                key,
                status.title_bar_double_click,
            );
            print_one(
                "minimize-to-application",
                key,
                if status.minimize_to_application {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("autohide", key, if status.autohide { "on" } else { "off" });
            print_one(
                "animate-opening",
                key,
                if status.animate_opening { "on" } else { "off" },
            );
            print_one(
                "show-process-indicators",
                key,
                if status.show_process_indicators {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "show-recents",
                key,
                if status.show_recents { "on" } else { "off" },
            );
            print_one(
                "tile-margins",
                key,
                if status.tile_margins { "on" } else { "off" },
            );
            print_one(
                "tile-option-accelerator",
                key,
                if status.tile_option_accelerator {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "ask-to-keep-changes",
                key,
                if status.ask_to_keep_changes {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "close-windows-when-quitting",
                key,
                if status.close_windows_when_quitting {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "rearrange-spaces",
                key,
                if status.rearrange_spaces { "on" } else { "off" },
            );
            print_one(
                "show-desktop-items",
                key,
                if status.show_desktop_items { "on" } else { "off" },
            );
            print_one(
                "show-stage-manager-items",
                key,
                if status.show_stage_manager_items {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("click-wallpaper", key, status.click_wallpaper);
            print_one(
                "show-recent-apps",
                key,
                if status.show_recent_apps { "on" } else { "off" },
            );
            print_one(
                "stage-manager-windows",
                key,
                status.stage_manager_windows,
            );
            print_one(
                "show-desktop-widgets",
                key,
                if status.show_desktop_widgets {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "show-stage-manager-widgets",
                key,
                if status.show_stage_manager_widgets {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("dim-widgets", key, status.dim_widgets);
            print_one("prefer-tabs", key, status.prefer_tabs);
            print_one(
                "tile-on-edge-drag",
                key,
                if status.tile_on_edge_drag { "on" } else { "off" },
            );
            print_one(
                "tile-on-menu-bar",
                key,
                if status.tile_on_menu_bar { "on" } else { "off" },
            );
            print_one(
                "switch-space-on-activate",
                key,
                if status.switch_space_on_activate {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "group-windows-by-application",
                key,
                if status.group_windows_by_application {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "separate-spaces",
                key,
                if status.separate_spaces { "on" } else { "off" },
            );
            print_one(
                "mission-control-top-drag",
                key,
                if status.mission_control_top_drag {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("hot-corner-top-left", key, status.hot_corner_top_left);
            print_one("hot-corner-top-right", key, status.hot_corner_top_right);
            print_one(
                "hot-corner-bottom-left",
                key,
                status.hot_corner_bottom_left,
            );
            print_one(
                "hot-corner-bottom-right",
                key,
                status.hot_corner_bottom_right,
            );
            print_one(
                "stage-manager",
                key,
                if status.stage_manager { "on" } else { "off" },
            );
            print_one("default-browser", key, status.default_browser);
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
            print_one("brightness", key, status.brightness);
            print_one("night-shift", key, status.night_shift);
            print_one(
                "true-tone",
                key,
                if status.true_tone { "on" } else { "off" },
            );
        }
        "menu-bar" => {
            let status = menu_bar::get().map_err(|e| e.to_string())?;
            print_one("hide-menu-bar", key, status.hide_menu_bar);
            print_one(
                "clock-show-am-pm",
                key,
                if status.clock_show_am_pm { "on" } else { "off" },
            );
            print_one(
                "clock-show-date",
                key,
                if status.clock_show_date { "on" } else { "off" },
            );
            print_one(
                "clock-show-day",
                key,
                if status.clock_show_day { "on" } else { "off" },
            );
            print_one("wifi-visible", key, status.wifi_visible);
            print_one("bluetooth-visible", key, status.bluetooth_visible);
            print_one("airdrop-visible", key, status.airdrop_visible);
            print_one("focus-visible", key, status.focus_visible);
            print_one("stage-manager-visible", key, status.stage_manager_visible);
            print_one(
                "screen-mirroring-visible",
                key,
                status.screen_mirroring_visible,
            );
            print_one("display-visible", key, status.display_visible);
            print_one("sound-visible", key, status.sound_visible);
            print_one("now-playing-visible", key, status.now_playing_visible);
            print_one("battery-visible", key, status.battery_visible);
            print_one("clock-visible", key, status.clock_visible);
        }
        "spotlight" => {
            let status = spotlight::get().map_err(|e| e.to_string())?;
            print_one(
                "boot-volume-indexing",
                key,
                if status.boot_volume_indexing {
                    "on"
                } else {
                    "off"
                },
            );
            for (token, enabled) in &status.categories {
                print_one(
                    &format!("category:{token}"),
                    key,
                    if *enabled { "on" } else { "off" },
                );
            }
            if key.is_none() || key == Some("exclude") {
                for path in &status.exclusions {
                    println!("exclude={path}");
                }
            }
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
            print_one(
                "reduce-motion",
                key,
                if status.reduce_motion { "on" } else { "off" },
            );
            print_one(
                "increase-contrast",
                key,
                if status.increase_contrast { "on" } else { "off" },
            );
            print_one(
                "grayscale",
                key,
                if status.grayscale { "on" } else { "off" },
            );
            print_one(
                "invert-colors",
                key,
                if status.invert_colors { "on" } else { "off" },
            );
            print_one(
                "differentiate-without-color",
                key,
                if status.differentiate_without_color {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "button-shapes",
                key,
                if status.button_shapes { "on" } else { "off" },
            );
            print_one(
                "darken-colors",
                key,
                if status.darken_colors { "on" } else { "off" },
            );
            print_one(
                "hover-text",
                key,
                if status.hover_text { "on" } else { "off" },
            );
            print_one("zoom", key, status.zoom);
            print_one(
                "zoom-hotkeys",
                key,
                if status.zoom_hotkeys { "on" } else { "off" },
            );
            print_one("cursor-size", key, status.cursor_size);
            print_one(
                "flash-screen",
                key,
                if status.flash_screen { "on" } else { "off" },
            );
        }
        "siri" => {
            let status = siri::get().map_err(|e| e.to_string())?;
            print_one(
                "assistant-enabled",
                key,
                if status.assistant_enabled {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "dictation-enabled",
                key,
                if status.dictation_enabled {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "apple-intelligence",
                key,
                if status.apple_intelligence {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("listen-for", key, status.listen_for);
            print_one("language", key, status.language);
            print_one("voice", key, status.voice);
            print_one("siri-responses", key, status.siri_responses);
            print_one("keyboard-shortcut", key, status.keyboard_shortcut);
            if key.is_none()
                || key.is_some_and(|value| {
                    value.starts_with("learn-from:") || value.starts_with("show-suggestions:")
                })
            {
                for app in &status.suggestion_apps {
                    let learn = format!("learn-from:{}", app.bundle_id);
                    let show = format!("show-suggestions:{}", app.bundle_id);
                    print_one(
                        &learn,
                        key,
                        if app.learn_from { "on" } else { "off" },
                    );
                    print_one(
                        &show,
                        key,
                        if app.show_suggestions { "on" } else { "off" },
                    );
                }
            }
        }
        "privacy" => {
            let status = privacy::get().map_err(|e| e.to_string())?;
            let pending = privacy::pending(&status);
            let denied = privacy::denied(&status);
            let limited = privacy::limited(&status);
            print_one("tcc-grants", key, status.user_grants.len());
            print_one("system-grants", key, status.system_grants.len());
            if let Ok(path) = privacy::user_tcc_db_path() {
                print_one("tcc-user-db", key, path.display());
            }
            if key.is_none() || key.is_some_and(|want| want.starts_with("automation")) {
                for grant in status
                    .user_grants
                    .iter()
                    .chain(status.system_grants.iter())
                    .filter(|grant| grant.service == "kTCCServiceAppleEvents")
                    .filter(|grant| grant.automation_visible())
                {
                    let target = grant.indirect_object.as_deref().unwrap_or_default();
                    print_one(
                        &privacy::automation_key(&grant.client, target),
                        key,
                        if grant.allowed() { "on" } else { "off" },
                    );
                }
            }
            print_one("pending", key, pending.len());
            print_one("denied", key, denied.len());
            print_one("limited", key, limited.len());
            let all_grants = status
                .user_grants
                .iter()
                .chain(status.system_grants.iter())
                .collect::<Vec<_>>();
            print_one(
                "tcc-csreq",
                key,
                all_grants.iter().filter(|grant| grant.pinned()).count(),
            );
            print_one(
                "tcc-csreq-missing",
                key,
                all_grants.iter().filter(|grant| !grant.pinned()).count(),
            );
            let wants_csreq_report = key.is_some_and(|want| {
                matches!(
                    want,
                    "tcc-csreq-report"
                        | "tcc-csreq-match"
                        | "tcc-csreq-stale"
                        | "tcc-csreq-unpinned"
                        | "tcc-csreq-unknown"
                )
            });
            if wants_csreq_report {
                let report = privacy::code_requirement_report();
                let detail = key == Some("tcc-csreq-report");
                if detail {
                    print_one("tcc-csreq-report", None, report.total());
                    print_one("tcc-csreq-match", None, report.matched);
                    print_one("tcc-csreq-stale", None, report.stale);
                    print_one("tcc-csreq-unpinned", None, report.unpinned);
                    print_one("tcc-csreq-unknown", None, report.unknown);
                } else {
                    print_one("tcc-csreq-report", key, report.total());
                    print_one("tcc-csreq-match", key, report.matched);
                    print_one("tcc-csreq-stale", key, report.stale);
                    print_one("tcc-csreq-unpinned", key, report.unpinned);
                    print_one("tcc-csreq-unknown", key, report.unknown);
                }
                if detail {
                    for row in report.rows.iter().filter(|row| {
                        matches!(
                            row.state,
                            privacy::CodeRequirementState::Stale
                                | privacy::CodeRequirementState::Unknown
                        )
                    }) {
                        println!(
                            "tcc-csreq-{}:{}:{}={}",
                            row.state.token(),
                            row.service,
                            row.client,
                            row.state.token()
                        );
                    }
                }
            }
            if let Some(rest) = key.and_then(|value| value.strip_prefix("tcc-csreq:")) {
                let (service, client) = rest.split_once(':').unwrap_or((rest, ""));
                print_one(
                    &format!("tcc-csreq:{rest}"),
                    key,
                    privacy::code_requirement_state(service, client).token(),
                );
            }
            let backup = privacy::TccBackupStatus::read();
            print_one(
                "tcc-backup",
                key,
                backup
                    .as_ref()
                    .map(|value| value.path.clone())
                    .unwrap_or_else(|| "none".into()),
            );
            print_one(
                "tcc-backup-integrity",
                key,
                backup
                    .as_ref()
                    .map(|value| value.integrity.clone())
                    .unwrap_or_else(|| "unknown".into()),
            );
            print_one(
                "tcc-backup-journal-mode",
                key,
                backup
                    .as_ref()
                    .map(|value| value.journal_mode.clone())
                    .unwrap_or_else(|| "unknown".into()),
            );
            print_one(
                "gatekeeper",
                key,
                status
                    .gatekeeper_detail
                    .as_ref()
                    .map(|value| value.label())
                    .unwrap_or(if status.gatekeeper_assessments {
                        "App Store & Known Developers"
                    } else {
                        "Anywhere"
                    }),
            );
            print_one("gatekeeper-source", key, &status.gatekeeper_source);
            print_one(
                "gatekeeper-assessments",
                key,
                if status.gatekeeper_assessments {
                    "on"
                } else {
                    "off"
                },
            );
            for (token, value) in [
                ("gatekeeper-developer-id", status.gatekeeper_detail.as_ref().map(|d| d.developer_id)),
                ("gatekeeper-notarized", status.gatekeeper_detail.as_ref().map(|d| d.notarized)),
            ] {
                print_one(
                    token,
                    key,
                    value
                        .map(|on| if on { "on" } else { "off" })
                        .unwrap_or("unknown"),
                );
            }
            print_one(
                "analytics-managed",
                key,
                status
                    .diagnostics
                    .as_ref()
                    .and_then(|value| value.locked)
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "analytics-share-mac",
                key,
                status
                    .share_mac_analytics
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "analytics-share-siri",
                key,
                status
                    .share_siri_analytics
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "analytics-assistive-voice",
                key,
                status
                    .improve_assistive_voice
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "analytics-share-developers",
                key,
                status
                    .share_with_app_developers
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "analytics-share-icloud",
                key,
                status
                    .share_icloud_analytics
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "advertising-personalized",
                key,
                status
                    .personalized_ads
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "advertising-toggle-visible",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| if ads.visible { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "advertising-available",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| if ads.available { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "advertising-switch-enabled",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| if ads.switch_enabled { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "advertising-disabled-reason",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| ads.disabled_reason.to_string())
                    .unwrap_or_else(|| "unknown".into()),
            );
            print_one(
                "advertising-consent-ack",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| ads.consent_ack.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one(
                "advertising-consent-latest",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| ads.consent_latest.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            print_one(
                "advertising-onboarding",
                key,
                status
                    .advertising
                    .as_ref()
                    .map(|ads| if ads.onboarding { "on" } else { "off" })
                    .unwrap_or("—"),
            );
            print_one(
                "location-access-report",
                key,
                match status.location_access_days {
                    Some(0) | None => "off",
                    Some(7) => "7-days",
                    Some(_) => "on",
                },
            );
            print_one(
                "location-enabled",
                key,
                status
                    .location_enabled
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "location-clients",
                key,
                status
                    .location_clients
                    .iter()
                    .filter(|client| !client.system && !client.hidden)
                    .count(),
            );
            for client in &status.location_clients {
                if client.system || client.hidden {
                    continue;
                }
                let location_key = client.public_key();
                if key.is_some_and(|want| want.starts_with("location:")) {
                    print_one(&location_key, key, client.access.token());
                }
            }
            if key.is_none() || key.is_some_and(|want| want.starts_with("location-system-service")) {
                let rows = location::system_service_rows();
                print_one("location-system-services", key, rows.len());
                for row in rows {
                    print_one(
                        &format!("location-system-service:{}", row.slug),
                        key,
                        "settings-only",
                    );
                }
            }
            if key.is_none() || key.is_some_and(|want| want.starts_with("location-system-client")) {
                let system_clients = location::system_clients();
                print_one("location-system-clients", key, system_clients.len());
                for client in system_clients {
                    print_one(&client.system_client_key(), key, client.access.token());
                }
            }
            print_one(
                "firewall",
                key,
                if status.firewall { "on" } else { "off" },
            );
            print_one(
                "security-improvements",
                key,
                if status.security_improvements {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "privacy-indicators",
                key,
                status
                    .privacy_indicators
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "apple-intelligence-report",
                key,
                status
                    .apple_intelligence_report
                    .map(|duration| duration.token())
                    .unwrap_or("unknown"),
            );
            print_one("auto-logout", key, if status.auto_logout { "on" } else { "off" });
            print_one(
                "auto-logout-seconds",
                key,
                privacy::auto_logout_seconds().unwrap_or(0),
            );
            print_one(
                "preferences-lock",
                key,
                status
                    .preferences_lock
                    .as_ref()
                    .map(|lock| if lock.requires_password() { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "preferences-lock-shared",
                key,
                status
                    .preferences_lock
                    .as_ref()
                    .map(|lock| if lock.all_shared() { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "preferences-lock-rights",
                key,
                status
                    .preferences_lock
                    .as_ref()
                    .map(|lock| lock.checked)
                    .unwrap_or(0),
            );
            print_one(
                "secure-token",
                key,
                match status.secure_token {
                    Some(true) => "on",
                    Some(false) => "off",
                    None => "unknown",
                },
            );
            print_one("secure-token-user", key, &status.managed.user);
            let managed = &status.managed;
            print_one(
                "managed-sip",
                key,
                if managed.sip_enabled { "on" } else { "off" },
            );
            print_one("managed-sip-config", key, managed.sip_config);
            print_one(
                "mdm-enrolled",
                key,
                if managed.mdm_enrolled { "on" } else { "off" },
            );
            print_one(
                "dep-enrolled",
                key,
                if managed.dep_enrolled { "on" } else { "off" },
            );
            print_one(
                "caspian-profiles",
                key,
                if managed.caspian_profiles { "on" } else { "off" },
            );
            print_one(
                "managed-accessibility",
                key,
                managed.managed_accessibility.len(),
            );
            if key.is_none_or(|want| want.starts_with("managed-accessibility:")) {
                for bundle in &managed.managed_accessibility {
                    print_one(
                        &format!("managed-accessibility:{bundle}"),
                        key,
                        "on",
                    );
                }
            }
            print_one("privacy-user", key, &managed.user);
            print_one(
                "user-admin",
                key,
                if managed.user_admin { "on" } else { "off" },
            );
            for (token, _) in privacy::MANAGED_RESTRICTIONS {
                print_one(
                    token,
                    key,
                    managed_restriction_token(privacy::managed_restriction(token)),
                );
            }
            print_one("accessories", key, status.accessories.len());
            if key.is_none_or(|want| want.starts_with("accessory:")) {
                for accessory in &status.accessories {
                    print_one(
                        &accessory.key(),
                        key,
                        if accessory.approved { "on" } else { "off" },
                    );
                }
            }
            let extensions = &status.system_extensions;
            print_one("system-extensions", key, extensions.extensions.len());
            print_one(
                "system-extensions-pending",
                key,
                extensions.pending(),
            );
            print_one(
                "system-extensions-developer-mode",
                key,
                if extensions.developer_mode { "on" } else { "off" },
            );
            print_one(
                "system-extensions-reboot-required",
                key,
                if extensions.restart_required() { "on" } else { "off" },
            );
            print_one("system-extensions-policies", key, extensions.policies.len());
            if key.is_none_or(|want| want.starts_with("system-extension:")) {
                for extension in &extensions.extensions {
                    let row = format!("system-extension:{}", extension.identifier);
                    if key.is_none_or(|want| want == row.as_str()) {
                        println!(
                            "{row}={} name={} state={} team={} pending={} restart={}",
                            if extension.enabled { "on" } else { "off" },
                            extension.name,
                            extension.state,
                            extension.team_id,
                            if extension.pending_approval() { "on" } else { "off" },
                            if extension.restart_required() { "on" } else { "off" }
                        );
                    }
                }
            }
            print_one(
                "filevault",
                key,
                if status.filevault { "on" } else { "off" },
            );
            if let Some(filevault) = &status.filevault_detail {
                print_one("filevault-state", key, &filevault.state);
                print_one(
                    "filevault-authenticated-restart",
                    key,
                    if filevault.authenticated_restart { "on" } else { "off" },
                );
                print_one(
                    "filevault-deferred",
                    key,
                    if filevault.deferred_user.is_some() { "on" } else { "off" },
                );
                print_one(
                    "filevault-deferred-user",
                    key,
                    match filevault.deferred_user.as_deref() {
                        Some("") => "unknown",
                        Some(user) => user,
                        None => "none",
                    },
                );
                print_one(
                    "filevault-encryption-progress",
                    key,
                    filevault.progress.as_deref().unwrap_or("none"),
                );
            }
            match &status.filevault_users {
                Some(users) => {
                    print_one("filevault-users", key, users.len());
                    for user in users {
                        print_one(&user.key(), key, &user.uuid);
                    }
                }
                None => print_one("filevault-users", key, "unknown"),
            }
            print_one(
                "lockdown-mode",
                key,
                if status.lockdown_mode { "on" } else { "off" },
            );
            if let Some(lockdown) = &status.lockdown_detail {
                print_one(
                    "lockdown-enabled-in-account",
                    key,
                    if lockdown.enabled_in_account { "on" } else { "off" },
                );
                print_one(
                    "lockdown-threat-notification-date",
                    key,
                    lockdown
                        .threat_notification_date
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "none".into()),
                );
                print_one(
                    "lockdown-exemptions",
                    key,
                    lockdown
                        .exemptions
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "unavailable".into()),
                );
                print_one(
                    "lockdown-exemptions-error",
                    key,
                    lockdown.exemptions_error.as_deref().unwrap_or("none"),
                );
            }
            print_one(
                "sensitive-content-visible",
                key,
                status
                    .sensitive_content
                    .as_ref()
                    .map(|value| if value.visible() { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "sensitive-content-state",
                key,
                status
                    .sensitive_content
                    .as_ref()
                    .and_then(|value| value.state)
                    .map(|on| if on { "on" } else { "off" })
                    .unwrap_or("unknown"),
            );
            print_one(
                "sensitive-content-label",
                key,
                status
                    .sensitive_content
                    .as_ref()
                    .map(|value| value.label.as_str())
                    .unwrap_or("unknown"),
            );
            print_one(
                "sensitive-content-available",
                key,
                status
                    .sensitive_content
                    .as_ref()
                    .map(|value| value.available_bundles.join(","))
                    .unwrap_or_default(),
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
                    // Automation rows are emitted by the dedicated block above,
                    // which also filters rows the pane cannot render.
                    if row.starts_with("automation:") {
                        continue;
                    }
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
            let clock = wallpaper::clock_appearance();
            print_one("start-screen-saver", key, &status.start_screen_saver);
            print_one(
                "display-off-on-battery",
                key,
                &status.display_off_on_battery,
            );
            print_one(
                "display-off-on-power-adapter",
                key,
                &status.display_off_on_power_adapter,
            );
            print_one("require-password", key, &status.require_password);
            print_one(
                "guest-enabled",
                key,
                if status.guest_enabled { "on" } else { "off" },
            );
            print_one("clock-font", key, &clock.font);
            print_one("clock-weight", key, clock.weight.to_string());
            print_one("clock-large", key, clock.large.as_str());
            print_one("password-hint", key, &status.password_hint);
            print_one("lock-message", key, &status.lock_message);
            print_one("login-window", key, &status.login_window);
            print_one(
                "show-sleep",
                key,
                if status.show_sleep { "on" } else { "off" },
            );
            print_one(
                "show-restart",
                key,
                if status.show_restart { "on" } else { "off" },
            );
            print_one(
                "show-shut-down",
                key,
                if status.show_shut_down { "on" } else { "off" },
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
            print_one(
                "password-set",
                key,
                if status.password_set { "on" } else { "off" },
            );
            print_one("unlock", key, if status.unlock { "on" } else { "off" });
            print_one(
                "applepay",
                key,
                if status.apple_pay { "on" } else { "off" },
            );
            print_one(
                "autofill",
                key,
                if status.autofill { "on" } else { "off" },
            );
            print_one(
                "fast-user-switching",
                key,
                if status.fast_user_switching {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("stores", key, if status.stores { "on" } else { "off" });
            print_one("remaining", key, status.remaining);
            let progress = touch_id::enroll_progress();
            if !progress.phase.is_empty() {
                print_one("enroll-phase", key, &progress.phase);
            }
            if !progress.name.is_empty() {
                print_one("enroll-name", key, &progress.name);
            }
            if key.is_none() || key == Some("enrolled") {
                for print in status.fingerprints {
                    println!("fingerprint.{}={}", print.name, print.uuid);
                }
            }
            if key.is_none() || key == Some("apple-watch") {
                for watch in status.watches {
                    println!(
                        "watch.{}={}",
                        watch.name,
                        if watch.enabled { "on" } else { "off" }
                    );
                }
            }
        }
        "users-groups" => {
            let status = users_groups::get().map_err(|e| e.to_string())?;
            let on = |flag: bool| if flag { "on" } else { "off" };
            print_one("guest", key, on(status.guest));
            print_one("guest-shared-folders", key, on(status.guest_shared_folders));
            print_one("automatic-login", key, &status.automatic_login);
            print_one("users", key, status.users.len());
            if key.is_none() || key == Some("picture") || key == Some("picture-source") {
                for user in &status.users {
                    let picture = if user.picture.is_empty() {
                        "—"
                    } else {
                        user.picture.as_str()
                    };
                    if key.is_none() {
                        println!(
                            "user.{}={} uid={} admin={} current={}",
                            user.name,
                            user.kind,
                            user.unique_id,
                            on(user.admin),
                            on(user.current)
                        );
                        println!("full-name.{}={}", user.name, user.full_name);
                    }
                    if key.is_none() || key == Some("picture") {
                        println!("picture.{}={}", user.name, picture);
                    }
                    if key.is_none() || key == Some("picture-source") {
                        println!(
                            "picture-source.{}={}",
                            user.name,
                            users_groups::picture_source(picture)
                        );
                    }
                }
            }
            if key.is_none() || key == Some("picture-gallery") {
                for tile in users_groups::picture_gallery() {
                    println!("suggestion.{}={}", tile.id, tile.path);
                }
            }
            if key.is_none() {
                for group in status.groups {
                    println!("group.{}={}", group.name, group.gid);
                }
            }
        }
        "keyboard" => {
            let status = keyboard::get().map_err(|e| e.to_string())?;
            let on = |flag: bool| if flag { "on" } else { "off" };
            print_one("key-repeat-rate", key, &status.key_repeat_rate);
            print_one("delay-until-repeat", key, &status.delay_until_repeat);
            print_one(
                "adjust-keyboard-brightness-in-low-light",
                key,
                on(status.adjust_keyboard_brightness_in_low_light),
            );
            print_one(
                "keyboard-brightness",
                key,
                &status.keyboard_brightness,
            );
            print_one(
                "backlight-off-after-inactivity",
                key,
                &status.backlight_off_after_inactivity,
            );
            print_one("press-globe-key-to", key, &status.press_globe_key_to);
            print_one("keyboard-navigation", key, on(status.keyboard_navigation));
            print_one("fn-state", key, on(status.fn_state));
            print_one(
                "correct-spelling-automatically",
                key,
                on(status.correct_spelling_automatically),
            );
            print_one(
                "capitalize-words-automatically",
                key,
                on(status.capitalize_words_automatically),
            );
            print_one(
                "add-period-with-double-space",
                key,
                on(status.add_period_with_double_space),
            );
            print_one(
                "use-smart-quotes-and-dashes",
                key,
                on(status.use_smart_quotes_and_dashes),
            );
            print_one(
                "show-inline-predictive-text",
                key,
                on(status.show_inline_predictive_text),
            );
            print_one(
                "show-input-menu-in-menu-bar",
                key,
                on(status.show_input_menu_in_menu_bar),
            );
            print_one(
                "automatically-switch-to-documents-input-source",
                key,
                on(status.automatically_switch_to_documents_input_source),
            );
            print_one("dictation", key, on(status.dictation));
            print_one("dictation-languages", key, &status.dictation_languages);
            print_one("dictation-shortcut", key, &status.dictation_shortcut);
            print_one("microphone-source", key, &status.microphone_source);
            print_one("modifier-caps-lock", key, &status.modifier_caps_lock);
            print_one("modifier-control", key, &status.modifier_control);
            print_one("modifier-option", key, &status.modifier_option);
            print_one("modifier-command", key, &status.modifier_command);
            print_one("modifier-globe", key, &status.modifier_globe);
            if key.is_none() {
                for source in &status.input_sources {
                    println!("input-source.{}={}", source.id, source.label);
                }
            }
            if key.is_none()
                || key.is_some_and(|k| k.starts_with("shortcut:") || k.starts_with("combo:"))
            {
                for shortcut in &status.shortcuts {
                    print_one(
                        &shortcut.id,
                        key,
                        if shortcut.enabled { "on" } else { "off" },
                    );
                    let combo_key = shortcut.id.replacen("shortcut:", "combo:", 1);
                    print_one(&combo_key, key, &shortcut.combo);
                }
            }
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
            let on = |flag: bool| if flag { "on" } else { "off" };
            print_one("tracking-speed", key, &status.tracking_speed);
            print_one("click", key, &status.click);
            print_one("quiet-click", key, on(status.quiet_click));
            print_one("force-click", key, on(status.force_click));
            print_one("look-up", key, &status.look_up);
            print_one("secondary-click", key, &status.secondary_click);
            print_one("tap-to-click", key, on(status.tap_to_click));
            print_one("natural-scrolling", key, on(status.natural_scrolling));
            print_one("zoom-in-or-out", key, on(status.zoom_in_or_out));
            print_one("smart-zoom", key, on(status.smart_zoom));
            print_one("rotate", key, on(status.rotate));
            print_one("swipe-between-pages", key, &status.swipe_between_pages);
            print_one(
                "swipe-between-full-screen-applications",
                key,
                &status.swipe_between_full_screen_applications,
            );
            print_one("notification-center", key, on(status.notification_center));
            print_one("mission-control", key, &status.mission_control);
            print_one("app-expose", key, &status.app_expose);
            print_one("launchpad", key, on(status.launchpad));
            print_one("show-desktop", key, on(status.show_desktop));
        }
        "printers" => {
            let status = printers::get().map_err(|e| e.to_string())?;
            print_one("default", key, &status.default_destination);
            print_one(
                "sharing",
                key,
                if status.sharing { "on" } else { "off" },
            );
            print_one("destinations", key, status.destinations.len());
            if key.is_none() {
                for dest in status.destinations {
                    println!("printer.{dest}=ready");
                }
            }
        }
        "date-time" => {
            let status = date_time::get().map_err(|e| e.to_string())?;
            print_one("timezone", key, status.timezone);
            print_one("clock", key, status.clock);
            print_one(
                "24-hour-time",
                key,
                if status.twenty_four_hour { "on" } else { "off" },
            );
            print_one(
                "set-time-automatically",
                key,
                if status.set_time_automatically {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "set-timezone-automatically",
                key,
                if status.set_timezone_automatically {
                    "on"
                } else {
                    "off"
                },
            );
        }
        "language-region" => {
            let status = language_region::get().map_err(|e| e.to_string())?;
            print_one("locale", key, status.locale);
            print_one("languages", key, status.languages);
            print_one("calendar", key, status.calendar);
            print_one("temperature", key, status.temperature);
            print_one("measurement", key, status.measurement);
            print_one("first-day-of-week", key, status.first_day_of_week);
            print_one("date-format", key, status.date_format);
            print_one("number-format", key, status.number_format);
            print_one(
                "live-text",
                key,
                if status.live_text { "on" } else { "off" },
            );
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
            print_one("volume-name", key, status.volume_name);
            print_one("usage-line", key, status.usage_line);
            print_one("used", key, status.boot_used);
            print_one("avail", key, status.boot_avail);
            print_one("capacity", key, status.boot_capacity);
            if key.is_none() {
                print_one("categories-source", key, &status.categories_source);
                for rec in &status.recommendations {
                    print_one(rec.id, key, &rec.state);
                }
                for cat in &status.categories {
                    print_one(&format!("category:{}", cat.id), key, &cat.size);
                }
            } else if key == Some("categories-source") {
                print_one("categories-source", None, &status.categories_source);
            }
        }
        "airdrop-handoff" => {
            let status = airdrop::get().map_err(|e| e.to_string())?;
            print_one("discoverable", key, status.discoverable_mode);
            print_one(
                "handoff",
                key,
                if status.handoff { "on" } else { "off" },
            );
            print_one(
                "iphone-widgets",
                key,
                if status.iphone_widgets { "on" } else { "off" },
            );
            print_one(
                "airplay-receiver",
                key,
                if status.airplay_receiver { "on" } else { "off" },
            );
        }
        "passwords" => {
            let status = passwords::get().map_err(|e| e.to_string())?;
            print_one(
                "autofill-passwords-passkeys",
                key,
                if status.autofill_passwords_passkeys {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "autofill-from-passwords",
                key,
                if status.autofill_from_passwords {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "delete-after-use",
                key,
                if status.delete_after_use { "on" } else { "off" },
            );
            print_one("set-up-codes-in", key, &status.set_up_codes_in);
        }
        "login-items" => {
            let status = login_items::get().map_err(|e| e.to_string())?;
            print_one("open-at-login", key, &status.open_at_login);
            print_one("background", key, status.background);
            print_one("items", key, status.item_lines);
            for item in &status.background_items {
                print_one(
                    &format!("background:{}", item.id),
                    key,
                    if item.enabled { "on" } else { "off" },
                );
            }
        }
        "apple-account" | "icloud" => {
            let status = apple_account::get().map_err(|e| e.to_string())?;
            print_one(
                "configured",
                key,
                if status.configured { "on" } else { "off" },
            );
            print_one("name", key, status.name.as_str());
            print_one("email", key, status.email.as_str());
            print_one(
                "picture",
                key,
                if status.picture.is_empty() {
                    "—"
                } else {
                    status.picture.as_str()
                },
            );
            print_one(
                "birthday",
                key,
                if status.birthday.is_empty() {
                    "—"
                } else {
                    status.birthday.as_str()
                },
            );
            print_one(
                "phone",
                key,
                if status.phone.is_empty() {
                    "—"
                } else {
                    status.phone.as_str()
                },
            );
            print_one("family", key, if status.family { "on" } else { "off" });
            print_one("add-member", key, if status.add_member { "on" } else { "off" });
            print_one("recommended", key, status.recommended.as_str());
            print_one(
                "subscriptions",
                key,
                if status.subscriptions.is_empty() {
                    "—"
                } else {
                    status.subscriptions.as_str()
                },
            );
            print_one("purchase-sharing", key, status.purchase_sharing.as_str());
            print_one("location-sharing", key, status.location_sharing.as_str());
            print_one(
                "optimize-storage",
                key,
                if status.optimize_storage { "on" } else { "off" },
            );
            for (token, _) in apple_account::ICLOUD_PLUS {
                print_one(token, key, "—");
            }
            for (token, _, _) in apple_account::SERVICES {
                print_one(
                    token,
                    key,
                    if apple_account::service_on(&status, token) {
                        "on"
                    } else {
                        "off"
                    },
                );
            }
            for member in &status.members {
                print_one(
                    &format!("member:{}", member.id),
                    key,
                    format!("{}|{}", member.display_name, member.role),
                );
                print_one(
                    &format!("member-picture:{}", member.id),
                    key,
                    if member.picture.is_empty() {
                        "—"
                    } else {
                        member.picture.as_str()
                    },
                );
            }
            for device in apple_account::devices() {
                print_one(
                    &format!("device:{}", device.id),
                    key,
                    format!("{}|{}", device.name, device.model),
                );
            }
        }
        "family" => {
            let status = apple_account::get().map_err(|e| e.to_string())?;
            print_one("family", key, if status.family { "on" } else { "off" });
            print_one("add-member", key, if status.add_member { "on" } else { "off" });
            print_one("recommended", key, status.recommended.as_str());
            print_one(
                "subscriptions",
                key,
                if status.subscriptions.is_empty() {
                    "—"
                } else {
                    status.subscriptions.as_str()
                },
            );
            print_one("purchase-sharing", key, status.purchase_sharing.as_str());
            print_one("location-sharing", key, status.location_sharing.as_str());
            for member in &status.members {
                print_one(
                    &format!("member:{}", member.id),
                    key,
                    format!("{}|{}", member.display_name, member.role),
                );
                print_one(
                    &format!("member-picture:{}", member.id),
                    key,
                    if member.picture.is_empty() {
                        "—"
                    } else {
                        member.picture.as_str()
                    },
                );
            }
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
            print_one(
                "remote-login",
                key,
                if status.remote_login { "on" } else { "off" },
            );
            print_one(
                "screen-sharing",
                key,
                if status.screen_sharing { "on" } else { "off" },
            );
            print_one(
                "file-sharing",
                key,
                if status.file_sharing { "on" } else { "off" },
            );
            print_one(
                "content-caching",
                key,
                if status.content_caching { "on" } else { "off" },
            );
            print_one(
                "media-sharing",
                key,
                if status.media_sharing { "on" } else { "off" },
            );
            print_one(
                "media-sharing-home",
                key,
                if status.media_sharing_home { "on" } else { "off" },
            );
            print_one(
                "media-sharing-guests",
                key,
                if status.media_sharing_guests {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "media-sharing-photos",
                key,
                if status.media_sharing_photos {
                    "on"
                } else {
                    "off"
                },
            );
            print_one("library-name", key, &status.library_name);
            print_one(
                "remote-application-scripting",
                key,
                if status.remote_application_scripting {
                    "on"
                } else {
                    "off"
                },
            );
            print_one(
                "bluetooth-sharing",
                key,
                if status.bluetooth_sharing { "on" } else { "off" },
            );
            print_one(
                "printer-sharing",
                key,
                if status.printer_sharing { "on" } else { "off" },
            );
            print_one(
                "remote-management",
                key,
                if status.remote_management { "on" } else { "off" },
            );
            print_one(
                "internet-sharing",
                key,
                if status.internet_sharing { "on" } else { "off" },
            );
            print_one(
                "internet-sharing-from",
                key,
                if status.internet_sharing_from.is_empty() {
                    "—"
                } else {
                    &status.internet_sharing_from
                },
            );
            print_one(
                "internet-sharing-to",
                key,
                if status.internet_sharing_to.is_empty() {
                    "—"
                } else {
                    &status.internet_sharing_to
                },
            );
            print_one("computer-name", key, &status.computer_name);
            print_one("local-hostname", key, &status.local_hostname);
        }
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
            print_one("name", key, &a.name);
            print_one("model", key, &a.model_name);
            if !a.model_year.is_empty() {
                print_one("config", key, &a.model_year);
            }
            print_one("model-id", key, &a.model_id);
            print_one("chip", key, &a.chip);
            print_one("memory", key, &a.memory);
            print_one(
                "serial",
                key,
                if reveal_secrets() {
                    a.serial.as_str()
                } else {
                    catalog::mask_secret(&a.serial)
                },
            );
            print_one("macos", key, &a.os_name);
            print_one("version", key, &a.os_version);
            print_one("build", key, &a.build);
            print_one("sip", key, &g.sip);
            for p in general::hosted_panes() {
                print_one(&format!("hosted.{}", p.id), key, p.title);
            }
        }
        _ => return Err(format!("unknown page '{page}'")),
    }
    Ok(())
}

fn reveal_secrets() -> bool {
    env::args().any(|arg| arg == "--reveal") || env::var_os("SS2_REVEAL").is_some()
}

fn cmd_catalog(section: Option<&str>) -> Result<(), String> {
    let mut n = 0;
    for item in catalog::all_in_sidebar_order() {
        if section.is_none_or(|want| want == item.section) {
            println!("{}", catalog::format_item(item));
            n += 1;
        }
    }
    if n == 0 {
        return Err(format!("unknown section '{}'", section.unwrap_or("")));
    }
    Ok(())
}

fn cmd_route(url: Option<&str>) -> Result<(), String> {
    let url = url.ok_or_else(|| "route expects a Settings or ss2:// URL".to_string())?;
    let route = privacy::route_url(url).map_err(|error| error.to_string())?;
    println!("{}", url);
    println!("page={}", route.page);
    println!("group={}", route.group);
    if let Some(service) = &route.service {
        println!("service={service}");
    }
    if let Some(client) = &route.client {
        println!("client={client}");
    }
    println!("anchor={}", route.anchor);
    Ok(())
}

fn cmd_set(page: &str, key: &str, value: &str) -> Result<(), String> {
    if let Some(item) = catalog::find(page, key) {
        if item.access == catalog::Access::Get {
            return Err(format!(
                "{page}/{key} is GET (report-only). See: ss2 catalog {page}"
            ));
        }
    } else if !catalog::known_section(page) {
        return Err(format!("unknown page '{page}'. See: ss2 catalog"));
    }
    catalog::apply(page, key, value).map_err(|e| e.to_string())?;
    cmd_get(page, Some(key))?;
    Ok(())
}

fn print_presence(status: account_panes::Presence, want: Option<&str>) {
    print_one("present", want, if status.present { "on" } else { "off" });
    print_one("detail", want, status.detail);
}

fn managed_restriction_token(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "on",
        Some(false) => "off",
        None => "none",
    }
}

fn print_one(key: &str, want: Option<&str>, value: impl std::fmt::Display) {
    if want.is_none() || want == Some(key) {
        println!("{key}={value}");
    }
}

fn print_appearance(a: &Appearance, key: Option<&str>) {
    print_one("theme", key, a.theme.as_str());
    print_one("liquid-glass", key, a.glass.as_str());
    print_one("liquid-glass-tint-amount", key, &a.glass_tint_amount);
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
            "liquid-glass-tint-amount",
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
    print_one("clock-font", key, &w.clock.font);
    print_one("clock-weight", key, w.clock.weight.to_string());
    print_one("clock-large", key, w.clock.large.as_str());
    print_one("selection", key, &w.selection);
    print_one("preview", key, w.preview.as_deref().unwrap_or("—"));
    print_one("dynamic-style", key, &w.dynamic_style);
    print_one(
        "color",
        key,
        w.selection.strip_prefix("color:").unwrap_or("—"),
    );
    print_one("shuffle-interval", key, &w.shuffle_interval);
    print_one("shuffle-randomly", key, &w.shuffle_randomly);
    print_one("gradient", key, &w.gradient);
    let progress = wallpaper::selection_progress();
    print_one(
        "download-id",
        key,
        if progress.id.is_empty() {
            "—".to_string()
        } else {
            progress.id.clone()
        },
    );
    print_one(
        "download-phase",
        key,
        if progress.active {
            progress.phase.clone()
        } else if progress.phase == "error" {
            "error".to_string()
        } else {
            "—".to_string()
        },
    );
    print_one(
        "download-percent",
        key,
        if progress.active {
            progress.percent.to_string()
        } else {
            "—".to_string()
        },
    );
    print_one(
        "download-detail",
        key,
        if progress.detail.is_empty() {
            "—".to_string()
        } else {
            progress.detail.clone()
        },
    );
    if key == Some("gallery") {
        match wallpaper::gallery() {
            Ok(sections) => {
                for section in sections {
                    println!(
                        "section={}\tlabel={}\tcount={}",
                        section.id,
                        section.label,
                        section.items.len()
                    );
                    for item in section.items {
                        println!(
                            "  {}\t{}\t{}\t{}",
                            item.id,
                            item.label,
                            if item.downloaded {
                                "downloaded"
                            } else {
                                "remote"
                            },
                            item.preview_path
                        );
                    }
                }
            }
            Err(error) => eprintln!("{error}"),
        }
        return;
    }
    if key.is_some()
        && ![
            "all-spaces",
            "placement",
            "desktop",
            "idle",
            "saver-delay",
            "saver-mode",
            "lock-screen-settings",
            "clock-font",
            "clock-weight",
            "clock-large",
            "selection",
            "preview",
            "dynamic-style",
            "color",
            "custom-color",
            "shuffle-interval",
            "shuffle-randomly",
            "gradient",
            "download-id",
            "download-phase",
            "download-percent",
            "download-detail",
            "gallery",
        ]
        .contains(&key.unwrap())
    {
        eprintln!("unknown wallpaper key '{}'", key.unwrap());
        std::process::exit(2);
    }
}

fn print_wifi(w: &WifiStatus, key: Option<&str>) {
    if key.is_none() {
        wifi::prefetch_details();
    }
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
    if matches!(
        key,
        Some(
            "power"
                | "current-network"
                | "current-security"
                | "signal-strength"
                | "interface"
                | "ipv4-address"
                | "router"
                | "wifi-address"
                | "hardware-address"
        )
    ) {
        return;
    }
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
        return;
    }
    if key == Some("available-networks") {
        match wifi::available_networks() {
            Ok(networks) => {
                print_one("available-networks", key, networks.len());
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
            Err(error) => eprintln!("available-networks: {error}"),
        }
        return;
    } else if let Some(networks) = wifi::cached_scan() {
        print_one(
            "available-networks",
            key,
            networks
                .iter()
                .filter(|network| !network.personal_hotspot)
                .count(),
        );
    }
    if key == Some("personal-hotspots") {
        match wifi::personal_hotspots() {
            Ok(networks) => {
                print_one("personal-hotspots", key, networks.len());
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
            Err(error) => eprintln!("personal-hotspots: {error}"),
        }
        return;
    } else if let Some(networks) = wifi::cached_scan() {
        print_one(
            "personal-hotspots",
            key,
            networks
                .iter()
                .filter(|network| network.personal_hotspot)
                .count(),
        );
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
