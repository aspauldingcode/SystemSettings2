# Family

Pane: `com.apple.Family-Settings.extension`
(`FamilySettings.appex`). URL
`x-apple.systempreferences:com.apple.Family-Settings.extension`.
Host: Tahoe 26.5.1. English from FamilyCircleUI
`Localizable.loctable` `en`.

## Live home (Settings)

1. Members — circular photo, `FAMILY_MEMBER_ME_MARKER_FORMAT`
   `%@ (You)` for `is-me`, else `member-display-label`. Subtitle
   `ORGANIZER_SUBTITLE` / `OTHER_ADULT_SUBTITLE` / Child /
   `GUARDIAN_SUBTITLE`. Chevron → member page.
2. Footer chrome — `FAMILY_MEMBER_FOOTER_3P_INVITES` (not a store).
3. `ADD_MEMBER_BUTTON_MACOS` **Add Member…** — invite XPC. GET
   `circle.family-meta-info.show-add-member-button`. Apply withheld.
4. **Recommended for Your Family** —
   `FAMILY_CHECKLIST_ITEMS_LEFT_NEW` (`%d active items` / `All set`).
   Ranking config:
   `~/Library/Caches/FamilyCircle/FamilyChecklistRankingConfigCache.json`
   (`familykit/familyChecklistRankingConfig`). Count is live
   FamilyCircleUI checklist, not CircleCache.
5. **Subscriptions** —
   `com.apple.FamilyCircle`
   `SubscriptionFamilyCache.subscriptionLabel.en`.
6. **Purchase Sharing** — `PURCHASE_SHARING_SETUP` /
   `PURCHASE_SHARING_ENABLED`. Store:
   `circle.family-meta-info.family-share-payment-enabled` and
   `PurchaseSharingFamilyCache.subscription`.
7. **Location Sharing** — `SHARING_WITH_ALL_FAMILY` /
   `DONT_SHARE_LOCATION`. FMF (`FMFSession`), not CircleCache.
   `FriendCacheData.data` is encrypted. `show-location-splash-screen`
   is splash only.

## Stores

| Control | Store |
| --- | --- |
| In a family | CircleCache `circle.is-member-of-family` + `FamilyRowState` |
| Members | `circle.family-members` (`member-altDSID`, names, `is-me`, roles, `member-sort-order`) |
| Pending invites | `circle.pending-members` |
| Add Member… enabled | `family-meta-info.show-add-member-button` + `add-member-enabled` |
| Member title | first name + ` (You)` if `is-me`; else `member-display-label` |
| Role kebab | `member-is-organizer` / `member-is-child-account` / `member-is-parent-account` → `organizer` / `child` / `parent-guardian` / `adult` |
| Photos | `FAProfilePictureStore` via `ss2-aamgmt family-photos`. Not `FamilyCircle/Images`. |
| Subscriptions subtitle | `SubscriptionFamilyCache.subscriptionLabel.en` |
| Purchase Sharing | `family-share-payment-enabled` + `PurchaseSharingFamilyCache.subscription` |
| Recommended count | FamilyCircleUI checklist (helper `family-home` `recommended-count` when present) |
| Location Sharing | `ss2-aamgmt family-home` → `FMFSession` vs member count → `all-family` / `off` |
| Ask To Buy | `is-ask-to-buy-enabled` on the member row |

Do not bake this host's names, altDSIDs, or member count.

## Public

`family` `on`/`off`. `member:<altDSID>=Display (You)|organizer`.
`member-picture:<altDSID>=path`. `add-member` `on`/`off` (button
shown). `recommended` Settings subtitle or `—`. `subscriptions`
cache English. `purchase-sharing` `Set up Purchase Sharing` /
`Enabled`. `location-sharing` `Sharing with all family` /
`You don’t share location` / `—`. Apply for invite / purchase /
location / member edit is withheld.

## Not this pass

Member nested tree beyond Ask To Buy + purchase flag. Checklist
item list (11 ranking types). Add Member invite sheet. Inject dump
of FamilySettings.appex (binary is small; UI is FamilyCircleUI).
