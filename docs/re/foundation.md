# Foundation — engine

No Settings pane. The crate is the product.

Verified 2026-09-02 as Appearance, Wallpaper, and General hub hit 100%:

| Piece | Evidence |
| --- | --- |
| SIP | `csr_get_active_config` → disabled on this host. `ss2_sip_is_disabled`. Inject refused if SIP on. |
| CFPreferences global | Appearance get/set via `SetValue`+`Synchronize` CurrentUser/AnyHost (cfprefsd flush before quit) + distributed/Darwin notify. |
| CFPreferences current-host | ByHost `com.apple.screensaver` `idleTime`. |
| Notify | `notify.rs` theme/color/scroll/wallpaper. |
| C ABI | `libsystem_settings_core.dylib`: `ss2_*`, `wallpaperkit_apply_all_spaces`, `wallpaperkit_last_error`. |
| Hook | `libsystem_settings_hook.dylib` constructor log + `CFPreferencesSetAppValue_hooked`. Listen-only. |
| Proto | Slint nav is general / appearance / wallpaper only. |

No orphan ABI. Hook is not the apply path.
