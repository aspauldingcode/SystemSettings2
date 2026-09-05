# Apple Account

Pane: `com.apple.systempreferences.AppleIDSettings` (also iCloud scene
`…AppleIDSettings:icloud`). Host: Tahoe 26.5.1 (25F80).

## Live catalog

Loctable navigation: Overview, iCloud, Name/Phone/Email, Sign in with Apple,
Password & Security, Payment & Shipping, Media & Purchases, Family, Devices,
Contact Key Verification, Find My Mac, Age Range for Apps.

Search terms also list iCloud Drive, Photos, Mail, Contacts, Calendars,
Reminders, Notes, Safari, Hide My Email, Private Relay.

AX of the overview is icon tiles without titles (NSRemoteView). Identity
lines are the account name + email.

## Stores

| Control | Store |
| --- | --- |
| Signed in / email | `MobileMeAccounts` `Accounts[].AccountID` |
| Name | `com.apple.appleaccount.informationcache` `AAAccountFullName` |
| iCloud apps | `ACAccountStore` `setEnabled:forDataclass:` + `saveAccount:` (`ss2-aamgmt`). Inventory also in `MobileMeAccounts` `Services` (`ServiceID`, `Enabled` / `status=active`). |
| Optimize Mac Storage | `com.apple.bird` `optimize-storage` (int 0/1) + notify `com.apple.bird` |
| Find My Mac | dataclass `com.apple.Dataclass.DeviceLocator` |
| Sign out / payment / password | withheld |
| Private Relay / Hide My Email | not flipped — `com.apple.networkserviceproxy` is NSKeyedArchiver blobs (`PrivacyProxyServiceStatus` inside `NSPServiceStatusManagerInfo`). No user-plist toggle. Stay GET. |

Public tokens are kebab service ids (`icloud-drive`, `photos`, `mail`, …)
and `optimize-storage`. Values `on` / `off`.
