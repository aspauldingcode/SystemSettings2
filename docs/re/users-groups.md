# Users & Groups

Status: **writable guest, guest sharing, admin, full name, add/remove** on
macOS Tahoe 26.5.1 (25F80). Automatic login is FileVault-blocked on this host.

appex: `/System/Library/ExtensionKit/Extensions/UsersGroups.appex`  
bundle: `com.apple.Users-Groups-Settings.extension`

## Live pane (loctable + Settings English)

- Users (8amps, admin, alex on this host)
- Add User…
- Allow guests to log in to this computer
- Allow guest users to connect to shared folders
- Automatically log in as
- Allow this user to administer this computer
- Delete User…
- Picture → Edit Picture sheet (Memoji / Emoji / Monogram / Camera / Photos / Suggestions). See `users-groups-picture.md`.

## Write path (same types Settings uses)

`ss2-usermgmt` dlopens `SystemAdministration` and calls:

| Control | API |
| --- | --- |
| Guest | `ADMGuestUserConfig +isGuestEnabled` / `+setGuestEnabled:` / `+syncGuestState` |
| Automatic login | `ADMLoginPrefs setAutomaticLoginUser:password:` (FileVault refuses on) |
| Full name | `ADMUser setFullName:` + `commitChanges` |
| Admin | `ADMUser setAdministrator:` + `commitChanges` |
| Add | `ADMUser newUser` + `setName:` / `setPassword:` / `createHomeDirectory` / `commitChanges` |
| Delete | `ADMUser deleteUser` (refuses logged-in user and last admin) |
| Guest shared folders | `sysadminctl -smbGuestAccess` / `-afpGuestAccess` |

This host: Guest **off**, SMB guest **off**, FileVault **on**, automatic login
**off**, three admins (`8amps` 503 current, `admin` 502, `alex` 501).

Do not delete `8amps` / `admin` / `alex` in probes. Add a temporary user and
remove it. Restore guest after a flip.

## ss2

```
ss2 set users-groups guest on
ss2 set users-groups guest-shared-folders on
ss2 set users-groups allow-admin:ss2probe off
ss2 set users-groups full-name:ss2probe 'SS2 Probe'
ss2 set users-groups add ss2probe,SS2 Probe,temporary,standard
ss2 set users-groups remove:ss2probe run
```
