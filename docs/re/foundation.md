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

## Golden Gate source build — 2027-01-01

Source revision `d48a557ae61cbd0822d0c70d3e6158258cd46117` was checked on macOS
27.2.1 with rustc `1.98.0` from the repository Nix development shell:
`nix develop --command cargo check --locked --workspace` passed. The output
included existing Slint deprecated/ineffective property warnings, two keyboard
dead-code warnings, and a nix-wrapped hook compiler cross-target warning. This
is source compilation only; it does not establish a GUI launch, helper package,
or live Settings acceptance. The prior full package record (rustc 1.100.1,
SDK 27.2, five helpers and `nix build .#system-settings`) is separate historical
evidence and was not rerun in this pass.
