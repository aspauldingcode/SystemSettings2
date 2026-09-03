# System Settings section map

Cataloged from `/System/Applications/System Settings.app/Contents/Resources/Sidebar.plist` on macOS 26.5.1 (25F80), plus General `hosted_bundles` and catch-all panes present on this host.

Machine-readable copy: [`sections.json`](./sections.json).

Open a pane: `open 'x-apple.systempreferences:<bundle>'`.

## Sidebar (Apple groups)

### Identity

| Section | Bundle |
| --- | --- |
| Apple Account | `com.apple.systempreferences.AppleIDSettings` |
| Family | `com.apple.Family-Settings.extension` |

### Follow-up (dynamic)

| Section | Bundle |
| --- | --- |
| Follow-up | `com.apple.FollowUpSettings.FollowUpSettingsExtension` |

### Network

| Section | Bundle |
| --- | --- |
| Wi-Fi | `com.apple.wifi-settings-extension` |
| Bluetooth | `com.apple.BluetoothSettings` |
| Network | `com.apple.Network-Settings.extension` |
| VPN | `com.apple.NetworkExtensionSettingsUI.NESettingsUIExtension` |
| Battery | `com.apple.Battery-Settings.extension` |
| Classroom | `com.apple.Classroom-Settings.extension` |

### Attention

| Section | Bundle |
| --- | --- |
| Notifications | `com.apple.Notifications-Settings.extension` |
| Sound | `com.apple.Sound-Settings.extension` |
| Focus | `com.apple.Focus-Settings.extension` |
| Screen Time | `com.apple.Screen-Time-Settings.extension` |

### Look / system

| Section | Bundle |
| --- | --- |
| **General** | `com.apple.systempreferences.GeneralSettings` |
| **Appearance** | `com.apple.Appearance-Settings.extension` |
| Accessibility | `com.apple.Accessibility-Settings.extension` |
| Menu Bar | `com.apple.ControlCenter-Settings.extension` |
| Apple Intelligence & Siri | `com.apple.Siri-Settings.extension` |
| Spotlight | `com.apple.Spotlight-Settings.extension` |
| Privacy & Security | `com.apple.settings.PrivacySecurity.extension` |

### Desktop

| Section | Bundle |
| --- | --- |
| Desktop & Dock | `com.apple.Desktop-Settings.extension` |
| Displays | `com.apple.Displays-Settings.extension` |
| **Wallpaper** | `com.apple.Wallpaper-Settings.extension` |

### Lock

| Section | Bundle |
| --- | --- |
| Lock Screen | `com.apple.Lock-Screen-Settings.extension` |
| Touch ID & Password | `com.apple.Touch-ID-Settings.extension` |
| Users & Groups | `com.apple.Users-Groups-Settings.extension` |

### Accounts

| Section | Bundle |
| --- | --- |
| Passwords | `com.apple.Passwords-Settings.extension` |
| Internet Accounts | `com.apple.Internet-Accounts-Settings.extension` |
| Game Center | `com.apple.Game-Center-Settings.extension` |
| Wallet & Apple Pay | `com.apple.WalletSettingsExtension` |

### Input & output

| Section | Bundle |
| --- | --- |
| Headphones | `com.apple.HeadphoneSettings` |
| Keyboard | `com.apple.Keyboard-Settings.extension` |
| Mouse | `com.apple.Mouse-Settings.extension` |
| Trackpad | `com.apple.Trackpad-Settings.extension` |
| Game Controllers | `com.apple.Game-Controller-Settings.extension` |
| CDs & DVDs | `com.apple.CD-DVD-Settings.extension` |
| Printers & Scanners | `com.apple.Print-Scan-Settings.extension` |

### Others / catch-all

| Section | Bundle |
| --- | --- |
| Class Progress | `com.apple.ClassKit-Settings.extension` |
| Home | `com.apple.Home.PrivacySettingsExtension` |

Bold = wave 1.

## General hosted children

`GeneralSettings.appex` `hosted_bundles` (not top-level sidebar rows):

| Section | Bundle |
| --- | --- |
| About | `com.apple.SystemProfiler.AboutExtension` |
| Software Update | `com.apple.Software-Update-Settings.extension` |
| Storage | `com.apple.settings.Storage` |
| AirDrop & Handoff | `com.apple.AirDrop-Handoff-Settings.extension` |
| Login Items & Extensions | `com.apple.LoginItems-Settings.extension` |
| AppleCare & Warranty | `com.apple.Coverage-Settings.extension` |
| Language & Region | `com.apple.Localization-Settings.extension` |
| Date & Time | `com.apple.Date-Time-Settings.extension` |
| Sharing | `com.apple.Sharing-Settings.extension` |
| Time Machine | `com.apple.Time-Machine-Settings.extension` |
| Transfer or Reset | `com.apple.Transfer-Reset-Settings.extension` |
| Startup Disk | `com.apple.Startup-Disk-Settings.extension` |
| Device Management | `com.apple.Profiles-Settings.extension` |

Wave 1 implements the hub list only. Each child is wave 8 at 100%.
