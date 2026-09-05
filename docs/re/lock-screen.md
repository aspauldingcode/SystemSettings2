# Lock Screen — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/LockScreen.appex`  
(`com.apple.Lock-Screen-Settings.extension`).

Ghidra analysis HTTP was down; inject host dump + AX + `pmset` / ByHost traps.

## Live home pane (inject 2026-09-04)

Host AX (`artifacts/view-dumps/lock-screen-1788572547-swiftui.txt`) is an
`NSRemoteView`. Visible body (scrolled to display-off):

| Settings English | Public key | Live AX | Store |
| --- | --- | --- | --- |
| Start Screen Saver when inactive | `start-screen-saver` | (above fold) | ByHost `com.apple.screensaver` `idleTime` seconds |
| Turn display off on battery when inactive | `display-off-on-battery` | **For 1 hour** | `pmset -b displaysleep` / PowerManagement `Battery Power.Display Sleep Timer` minutes |
| Turn display off on power adapter when inactive | `display-off-on-power-adapter` | **For 1 hour** | `pmset -c displaysleep` |
| Require password after screen saver begins or display is turned off | `require-password` | **Immediately** | `sysadminctl -screenLock status` → `immediate` |
| Show password hints | `password-hint` | switch 0 | `dscl . -read /Users/$USER hint` (GET; write needs login password) |
| Show message when locked | `lock-message` | toggle 0 + Set… | `/Library/Preferences/com.apple.loginwindow` `LoginwindowText` (sudo) |
| Login window shows | `login-window` `list-of-users` / `name-and-password` | **List of users** | `SHOWFULLNAME` 0/1 (sudo) |
| Show the Sleep, Restart, and Shut Down buttons | `show-sleep` / `show-restart` / `show-shut-down` | switch 1 | `SleepDisabled` / `RestartDisabledWhileLoggedIn` / `PowerOffDisabledWhileLoggedIn` (sudo) |
| Show large clock / font / weight | `clock-*` | wallpaper / loginwindow | already written |

Display-off menu (`popup-For_1_hour-1788572600-swiftui.txt`):
For 1 / 2 / 3 / 5 / 10 / 20 / 30 minutes, 1 hour, 1 hour 30 minutes,
2 hours, 2 hours 30 minutes, 3 hours, Never.

## Proven writes (restored)

- `idleTime` 1200 ↔ 300 ↔ 1200 (`defaults -currentHost`, same
  `wallpaper::set_screen_saver_idle_seconds` / CFPreferences current-host).
  Host home token `20-minutes`.
- `pmset -b displaysleep` 60 → 10 → 60. `pmset -g custom` Battery
  `displaysleep` follows. Settings `setMinutesUntilDisplaySleeps:for:`
  is the same IOPM front door. `sudo -n` required.

## Gated

`sysadminctl -screenLock <immediate\|off\|seconds> -password` — “Password
is required!” without `-password`. Crate **reads** status; apply returns
Unsupported. Do not store the login password.

Guest enable is `/Library/Preferences/com.apple.loginwindow.plist`
`GuestEnabled` (read). Writes stay Users & Groups / admin.

## Crate / clients

`start-screen-saver`, `display-off-on-battery`,
`display-off-on-power-adapter` — kebab durations + `never`.
`require-password` — `immediate` / `off` / delay tokens, GET.
`guest-enabled` — `on` / `off`, GET. Clock keys unchanged.
`password-hint` GET. `lock-message`, `login-window`, `show-sleep` /
`show-restart` / `show-shut-down` SET via `sudo -n defaults write`
`/Library/Preferences/com.apple.loginwindow`.
