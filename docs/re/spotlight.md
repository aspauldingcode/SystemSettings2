# Spotlight

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.Spotlight-Settings.extension`.

## Index

`boot-volume-indexing` / `index` → `/usr/bin/mdutil -i on|off /`.

## Search results

`com.apple.Spotlight` `orderedItems` `{enabled, name}`. Public keys
`category:<token>` `on`/`off`.

Tokens: `applications`, `calculator`, `contacts`, `conversion`, `definition`,
`documents`, `events`, `folders`, `fonts`, `images`, `mail`, `movies`, `music`,
`other`, `pdf`, `presentations`, `suggestions`, `spreadsheets`, `system-settings`.

Probe: `category:fonts` off → on. Host all categories **on**.

## Privacy exclusions

`exclude` / `include` path. User `exclusions` array plus
`/System/Volumes/Data/.Spotlight-V100/VolumeConfiguration.plist` `Exclusions`
when passwordless sudo can write it.
