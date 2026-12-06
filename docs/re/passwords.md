# AutoFill & Passwords

Bundle: `com.apple.Passwords-Settings.extension`  
Appex: `/System/Cryptexes/App/System/Library/CoreServices/PasswordsSettingsExtension.appex`
(appexlist → cryptex; UI via `PasswordManagerUI.framework`)  
URL: `x-apple.systempreferences:com.apple.Passwords-Settings.extension`  
Also General hub hosted row **AutoFill & Passwords** (`alt_name` in Info.plist).

Host note: Golden Gate 27.2.1 (26B131).

## Live chrome

1. Promo card → **Open Passwords** (launches Passwords.app) — chrome only
2. **AutoFill Passwords and Passkeys** — master toggle (`AutoFillToggle`)
3. **AutoFill from** — Passwords provider row (`AutoFillFromPasswordsToggle`)
4. **Delete After Use** — verification codes in Messages/Mail
5. **Set Up Codes In** — popup (Passwords on this host; no second option trapped)

## Stores (trapped 2026-12-06)

| Control | Store | Evidence |
| --- | --- | --- |
| AutoFill Passwords and Passkeys | `com.apple.Safari` `AutoFillPasswords` | AX master 1→0 → container Safari plist `AutoFillPasswords=false` **and** `AutoFillFromiCloudKeychain=false`. Restore 0→1 writes both `true`. |
| AutoFill from — Passwords | `com.apple.Safari` `AutoFillFromiCloudKeychain` | AX from 1→0 with master still ON → only `AutoFillFromiCloudKeychain=false`. `fs_usage` saw `cfprefsd` write `com.apple.Safari.plist`. |
| Delete After Use | `com.apple.onetimepasscodes` + `com.apple.MobileSMS` `DeleteVerificationCodes` | AX OFF → both domains `False` (async ~1–2s). Restore ON → both `True`. |
| Set Up Codes In | LaunchServices `otpauth` / `apple-otpauth` / `otpauth-migration` default handler | AX popup sole item **Passwords**; `LSCopyDefaultHandlerForURLScheme(otpauth)` → `com.apple.Passwords`. Only one handler installed on this host. Public token `passwords`. |

Safari Settings reads the **container** plist:
`~/Library/Containers/com.apple.Safari/Data/Library/Preferences/com.apple.Safari.plist`.

`CFPreferences` / `defaults write com.apple.Safari` from a non-Safari process hits
`~/Library/Preferences/com.apple.Safari.plist` (wrong file — Settings ignores it).

**Write rule:** `/usr/bin/defaults write <container-plist-path> <key> -bool …`
only. Never rewrite the whole Safari container plist with the `plist` crate
(XML date precision can corrupt; full rewrite wipes sibling keys — recovered
here by relaunching Safari so it reseeded ~85 keys).

Earlier lead (`shouldAutoFillFromICloudKeychain` / `SFCredentialProviderExtensionManager`)
was the AuthenticationServices API surface — Settings still commits the Safari bools above.

## AX note (27.2)

Computer Use / empty AX windows when Settings not frontmost. Activate System Settings first (`NSRunningApplication.activate` or quit+reopen URL), then Swift AX dump/press works.

## Crate

`passwords::get` / `apply_field` — public tokens `on`/`off` + `set-up-codes-in=passwords`
(LS `otpauth` handler). Clients: `ss2` + Slint proto synced.

**Set Up Codes In SET (2026-12-06):** identity write via `LSSetDefaultHandlerForURLScheme`
for the three otpauth schemes. On this Mac the only installed handler is
`com.apple.Passwords` — menu AX confirms a single **Passwords** item — so SET
`passwords` is a no-op success / confirm. Alternate providers require another
app claiming `otpauth:` (none here).
