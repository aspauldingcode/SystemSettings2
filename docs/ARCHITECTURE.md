# Architecture

```
┌─────────────────────────────────────────────┐
│  any client                                 │
│  Slint proto · CLI · dendritic · other lang │
└─────────────────┬───────────────────────────┘
                  │ Rust API / C ABI
┌─────────────────▼───────────────────────────┐
│  system-settings-core                       │
│  sip · prefs · appearance · wallpaper · …   │
│  inject (optional listener dylib)           │
└─────────────────┬───────────────────────────┘
                  │ CFPreferences / plist / sqlite / XPC
┌─────────────────▼───────────────────────────┐
│  macOS stores                               │
│  .GlobalPreferences · Index.plist · agents  │
└─────────────────────────────────────────────┘
```

## Crate surface (target)

```text
system_settings_core::catalog::{all, find, apply, Access}
  // section / subsection / key + SET vs GET + sensitive
system_settings_core::sip::status() -> SipStatus
system_settings_core::appearance::{get, set_theme, set_glass, …}
system_settings_core::wallpaper::{status, apply_all_spaces, …}
system_settings_core::general::{about, hosted_panes, apply_field}
system_settings_core::inject::{can_inject, launch_settings_with_hook}
```

C ABI (names grow per section):

```c
int ss2_sip_is_disabled(void);
int ss2_appearance_set_theme(const char *light_dark_auto);
int ss2_wallpaper_apply_all_spaces(const char *path, const char *scale, int also_idle);
const char *ss2_last_error(void);
int ss2_last_error_copy_v1(char *out, size_t out_len, size_t *required);
uint32_t ss2_last_error_code_v1(void);
int ss2_appearance_get_theme_v1(uint32_t *out_theme);
int ss2_appearance_get_accent_v1(uint32_t *out_accent);
size_t ss2_catalog_count_v1(void);
int ss2_catalog_item_v1(size_t index, ss2_catalog_descriptor_v1 *out);
```

`ss2_last_error_copy_v1` copies the calling thread's error into caller-owned
memory and reports the required size including NUL. It returns `0` on copy,
`1` when the buffer is too small (a null, zero-capacity buffer queries size),
and `2` for invalid arguments. Existing error symbols remain available; their
borrowed pointers are isolated per thread and remain valid until that thread
next records or clears an error through an `ss2_*` or `wallpaperkit_*` call.

`ss2_last_error_code_v1` returns the stable coarse category stored with the
calling thread's last error state: none, invalid argument, unsupported,
read-only, operation failed, or buffer too small. The string remains available
for detail; backend-specific failures are grouped under operation failed
unless the core reports `Unsupported`.

`ss2_appearance_get_enum_v1` reads theme (`SS2_APPEARANCE_ENUM_THEME`) or
accent (`SS2_APPEARANCE_ENUM_ACCENT`) from one existing Rust Appearance
snapshot. The field-specific versioned functions are compatibility wrappers.
Theme and accent values have explicit stable codes in `ss2.h`. The full
registry still exposes metadata rather than typed value/default/bounds
contracts for every key.

`ss2_appearance_enum_option_count_v1` and
`ss2_appearance_enum_option_v1` expose the stable value IDs and public tokens
for those two enum fields. Their ordering, tokens and wire IDs come from the
Rust `Theme` and `AccentColor` definitions, so a C client can populate a
typed picker and map reads without maintaining a second token table. This is
the first typed-option slice, not enum metadata for the full registry.

The catalog enumerator returns typed access/sensitive flags with caller-owned
strings, from the same ordered catalog consumed by `ss2 catalog`. Numeric
indices are for one enumeration; clients should key durable records by the
returned section/subsection/key tuple. This descriptor version covers current
catalog metadata; value bounds, defaults and runtime capability fields remain
separate open work.

Wallpaper C ABI matches [WallpaperKit](https://github.com/aspauldingcode/macos-wallpaper-daemon-rse/blob/main/include/wallpaperkit.h) so dendritic can switch from the Swift dylib to this crate without a new caller.

## Preferred I/O (Rust)

1. `CFPreferences` + `CFNotificationCenter` (appearance, scroll bars, sidebar size).
2. Documented store files (Wallpaper `~/Library/Application Support/com.apple.wallpaper/Store/Index.plist`).
3. Mach XPC / `launchctl kickstart` to Apple agents when the file write alone is not enough (`com.apple.wallpaper.agent`).
4. Listener dylib (`DYLD_INSERT_LIBRARIES`) only to **discover** writes during RE.

No Swift package dependency. Port proven store contracts into Rust.

## Slint proto

`ui/app.slint` + `src/main.rs` call the crate. Sidebar = crate-backed sections. Each row shows a SET/GET chip from `catalog`. Sensitive values (serial) render as `••••••••` until the eye toggle. `ss2 catalog [section]` prints the same table.

## Nix

`nix develop --command cargo …` is the toolchain. After `Cargo.lock` changes: `crate2nix generate` and keep `Cargo.nix` tracked.
