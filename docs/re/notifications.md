# Notifications — RE notes

Host: macOS Tahoe 26.5.1 (25F80).
`com.apple.Notifications-Settings.extension`.

## Static/injected map

`NotificationsSettings.appex` links NotificationPreferences,
UserNotificationsCore/Kit/Services/Settings and Settings frameworks. It
has private Notification Center preferences access, Focus service client
identifiers, Focus Status TCC manager read/write access and the
`com.apple.usernotifications.settings-vendor` service lookup.

GhidraVibe remained unavailable. Real System Settings was launched with
both arm64e observers; `notifications-main-1788421811-swiftui.txt`
captured the pane and application rows.

Top-level injected values:

- Show when display is sleeping: Off
- Show when screen is locked: On
- Show when mirroring/sharing: Notifications Off
- Allow notifications from iPhone: On
- 32 visible application rows in the current viewport

## Store

The full 95-entry application inventory and global settings live in the
binary plist:

`~/Library/Group Containers/group.com.apple.usernoted/Library/Preferences/group.com.apple.usernoted.plist`

Each app record contains bundle ID, authorization, flags, grouping,
content visibility, path and notification-source code requirements.
Global values include content visibility, sort order, preview summary
and forwarded-notification sounds.

`dnd_prefs` is itself a nested binary plist. Decoding it produced:

```
dndDisplaySleep = true
dndDisplayLock = false
dndMirrored = true
```

These are suppression flags, so the user-visible allow values are their
inverse: Off, On, Off — matching injected Settings 1:1.

## Crate/UI

`system-settings-core::notifications` parses the outer and nested binary
plists in pure Rust and exposes global policy plus sorted app bundle IDs.
`ss2 get notifications` and Slint page `09 notifications` use only the
crate.

Writes (2026-09-04): the group-container plist is the store Settings
persists. Crate writes `content_visibility` (`always`/`when-unlocked`/`never`),
`sort_order` (`automatic`/`by-app`/`off`), `summarize_previews`,
`play_forwarded_notifications_sounds`, nested `dnd_prefs` allow flags, and
per-app `app:<bundle-id>` `on`/`off` (flags 0 vs existing non-zero).

`ss2` / Slint use those tokens (not raw ints / `true`).
