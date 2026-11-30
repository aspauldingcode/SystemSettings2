# Apple Account

Pane: `com.apple.systempreferences.AppleIDSettings` (also iCloud scene
`…AppleIDSettings:icloud`). Host: Tahoe 26.5.1 (25F80).

## Live catalog

Hub English is AppleAccountUI `SPYGLASS_SPECIFIER_*`, matching the live
pane: Personal Information, Sign-In & Security, Payment & Shipping.
AppleIDSettings `NAVIGATION_*` is stale (`Name, Phone, Email` /
`Password & Security`).

Hub order (live AX / screenshots):

1. Name + email (identity header)
2. Personal Information
3. Sign-In & Security
4. Payment & Shipping
5. iCloud
6. Family
7. Media & Purchases
8. Sign in with Apple
9. Devices (live list — name + model)
10. Contact Key Verification
11. Sign Out...

iCloud nested / sidebar scene (`AppleIDSettings:icloud`) uses
iCloudSettings `TITLE_ICLOUD_PLUS_FEATURES` + `TITLE_SAVED_TO_ICLOUD`.

Search terms also list iCloud Drive, Photos, Mail, Contacts, Calendars,
Reminders, Notes, Safari, Hide My Email, Private Relay.

## Stores

| Control | Store |
| --- | --- |
| Signed in / email | `MobileMeAccounts` `Accounts[].AccountID` |
| Name | `com.apple.appleaccount.informationcache` `AAAccountFullName` |
| Picture | AppleIDSettings container `…/Caches/…/AAProfilePicture_<AccountUUID>.png` (`MobileMeAccounts` `AccountUUID`). GET. `~/Library/Caches/AAProfilePicture_*.png` is Setup Assistant local pic — do not use. No `dscl` fallback. |
| iCloud apps | `ACAccountStore` `setEnabled:forDataclass:` + `saveAccount:` (`ss2-aamgmt`). Inventory also in `MobileMeAccounts` `Services` (`ServiceID`, `Enabled` / `status=active`). |
| Optimize Mac Storage | `com.apple.bird` `optimize-storage` (int 0/1) + notify `com.apple.bird` |
| Find My Mac | dataclass `com.apple.Dataclass.DeviceLocator` |
| Devices | AuthKit `deviceListWithContext:error:` via `ss2-aamgmt devices`. Context needs `ACAccount` `altDSID`. Rows are `AKRemoteDevice` (`name` + `model` product type + `serialNumber`). Public subtitle is Settings family name via `general::marketing_family` (prefix table + CoreTypes `com.apple.device-model-code`). `AADeviceList` still `-4404`. No name/model in MobileMeAccounts or informationcache. Do not bake this host's device names. |
| Family members | `~/Library/Caches/FamilyCircle/CircleCache.plist` `circle.family-members` (first/last, role, is-me). `com.apple.FamilyCircle` `FamilyRowState`. Home rows: Add Member… / Recommended / Subscriptions / Purchase Sharing / Location Sharing — see `docs/re/family.md`. |
| Family member photos | Settings class `FAProfilePictureStore` (`initWithFamilyCircle:` + `fetchProfileImagesWithCompletion:` + `profilePictureForFamilyMember:pictureDiameter:`). Helper `ss2-aamgmt family-photos` writes `FamilyCircle/ss2-member-photos/<altDSID>.png`. `is-me` GET still AppleIDSettings `AAProfilePicture`. `FamilyCircle/Images` + `getMemberPhoto` are local 8-ball — do not use. |
| Birthday / phone | Same CircleCache `is-me` row (`member-date-of-birth`, `member-phone-numbers`). GET. |
| Subscriptions | `com.apple.FamilyCircle` `SubscriptionFamilyCache.subscriptionLabel.en` |
| Contact Key Verification | TransparencyUI `DEVICE_VERIFICATION_SPECIFIER_*`. No user-plist toggle (`com.apple.transparencyd` is CloudKit cache only). GET. |
| Sign out / payment / password | withheld |
| Private Relay / Hide My Email / Custom Email | GET — `com.apple.networkserviceproxy` is NSKeyedArchiver blobs. No user-plist toggle. |

Public tokens are kebab service ids (`icloud-drive`, `photos`, `mail`, …)
and `optimize-storage`. Values `on` / `off`.
