# iCloud

Sidebar row `com.apple.systempreferences.AppleIDSettings:icloud` (Tahoe
`Sidebar124.plist` group with Internet Accounts / Game Center / Wallet).
Same Apple Account store; not a separate appex. Also the nested push from
Apple Account → iCloud.

## Live catalog

iCloudSettings `Localizable-iCloud.loctable`:

- `TITLE_ICLOUD_PLUS` / `TITLE_ICLOUD_PLUS_FEATURES` — Private Relay, Hide My Email, Custom Email
- `TITLE_SAVED_TO_ICLOUD` — Photos, Drive, Mail, Passwords, Messages, Notes, then remaining dataclasses
- `MANAGE_STORAGE` / `STORAGE_BAR_LABEL`
- Optimize Mac Storage (`com.apple.bird`)

## Stores

Same as `docs/re/apple-account.md`. Writes: `ss2 set icloud <token> on|off`
and `ss2 set apple-account <token> on|off` both hit `apple_account::apply_field`.
