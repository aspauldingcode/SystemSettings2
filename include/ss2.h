#ifndef SS2_H
#define SS2_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Last error from ss2_* / wallpaperkit_* (NUL if none). */
const char *ss2_last_error(void);
const char *wallpaperkit_last_error(void);

/* 1 if SIP is disabled on this host. */
int ss2_sip_is_disabled(void);

/* Appearance theme: light | dark | auto. */
int ss2_appearance_set_theme(const char *theme);

/* Same page/key/value tokens as `ss2 set`. GET catalog rows return 1. */
int ss2_apply(const char *page, const char *key, const char *value);

/* Same tokens as `ss2 get <page> [key]`. key may be NULL for every pair.
   Writes a NUL-terminated buffer. Returns 0 on success. */
int ss2_get(const char *page, const char *key, char *out, size_t out_len);

/* wallpaperkit.h names — scale: fill | crop | fit | stretch | center.
   also_idle non-zero copies into Idle. */
int wallpaperkit_apply_all_spaces(const char *path, const char *scale, int also_idle);
int ss2_wallpaper_apply_all_spaces(const char *path, const char *scale, int also_idle);

#ifdef __cplusplus
}
#endif

#endif /* SS2_H */
