#ifndef SS2_H
#define SS2_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Last error from ss2_* / wallpaperkit_* (NUL if none). */
/* Borrowed pointer: valid until this thread next records or clears an ABI error. */
const char *ss2_last_error(void);
const char *wallpaperkit_last_error(void);

/* Stable, caller-owned copy of this thread's last error. `required` receives
   bytes including NUL. Returns 0 on copy, 1 if too small (null/zero is a size
   query), and 2 for invalid arguments. A short buffer is not modified. */
int ss2_last_error_copy_v1(char *out, size_t out_len, size_t *required);

/* Coarse stable category stored with the calling thread's last error state. */
#define SS2_ERROR_NONE 0u
#define SS2_ERROR_INVALID_ARGUMENT 1u
#define SS2_ERROR_UNSUPPORTED 2u
#define SS2_ERROR_READ_ONLY 3u
#define SS2_ERROR_OPERATION_FAILED 4u
#define SS2_ERROR_BUFFER_TOO_SMALL 5u
uint32_t ss2_last_error_code_v1(void);

/* Typed read-only Appearance theme: Light=0, Dark=1, Auto=2. */
#define SS2_APPEARANCE_ENUM_THEME 0u
#define SS2_APPEARANCE_ENUM_ACCENT 1u
int ss2_appearance_get_enum_v1(uint32_t field, uint32_t *out_value);
#define SS2_THEME_LIGHT 0u
#define SS2_THEME_DARK 1u
#define SS2_THEME_AUTO 2u
int ss2_appearance_get_theme_v1(uint32_t *out_theme);

/* Typed read-only Appearance accent; see constants for stable values. */
#define SS2_ACCENT_MULTICOLOR 0u
#define SS2_ACCENT_BLUE 1u
#define SS2_ACCENT_PURPLE 2u
#define SS2_ACCENT_PINK 3u
#define SS2_ACCENT_RED 4u
#define SS2_ACCENT_ORANGE 5u
#define SS2_ACCENT_YELLOW 6u
#define SS2_ACCENT_GREEN 7u
#define SS2_ACCENT_GRAPHITE 8u
int ss2_appearance_get_accent_v1(uint32_t *out_accent);

/* Stable enum option metadata. Count returns 0 for an unknown field. The
   option call reports token size including NUL, does not partially copy, and
   returns 0 copied, 1 too small, 2 invalid descriptor, 3 unknown index, or
   4 unsupported field. */
#define SS2_APPEARANCE_ENUM_OPTION_OK 0
#define SS2_APPEARANCE_ENUM_OPTION_BUFFER_TOO_SMALL 1
#define SS2_APPEARANCE_ENUM_OPTION_INVALID_ARGUMENT 2
#define SS2_APPEARANCE_ENUM_OPTION_INDEX_OUT_OF_RANGE 3
#define SS2_APPEARANCE_ENUM_OPTION_UNSUPPORTED_FIELD 4
typedef struct ss2_appearance_enum_option_descriptor_v1 {
    size_t struct_size;
    uint32_t field;
    uint32_t value;
    size_t token_required;
    char *token;
    size_t token_capacity;
} ss2_appearance_enum_option_descriptor_v1;

size_t ss2_appearance_enum_option_count_v1(uint32_t field);
int ss2_appearance_enum_option_v1(uint32_t field, size_t index,
    ss2_appearance_enum_option_descriptor_v1 *out);

/* Typed metadata from the same stable registry used by `ss2 catalog`. Index
   order matches the CLI; persist section/subsection/key, not a numeric index.
   access: GET=0 / SET=1. flags bit 0 means sensitive. String required sizes
   include NUL. Use NULL/0 buffers for the size query; a short buffer is not
   partially written. Return: 0 copied, 1 buffer too small, 2 invalid
   descriptor/pointer, 3 index out of range. */
#define SS2_CATALOG_ACCESS_GET 0u
#define SS2_CATALOG_ACCESS_SET 1u
#define SS2_CATALOG_FLAG_SENSITIVE 1u
#define SS2_CATALOG_OK 0
#define SS2_CATALOG_BUFFER_TOO_SMALL 1
#define SS2_CATALOG_INVALID_ARGUMENT 2
#define SS2_CATALOG_INDEX_OUT_OF_RANGE 3

typedef struct ss2_catalog_descriptor_v1 {
    size_t struct_size;
    uint32_t access;
    uint32_t flags;
    size_t section_required;
    size_t subsection_required;
    size_t key_required;
    size_t label_required;
    char *section;
    size_t section_capacity;
    char *subsection;
    size_t subsection_capacity;
    char *key;
    size_t key_capacity;
    char *label;
    size_t label_capacity;
} ss2_catalog_descriptor_v1;

size_t ss2_catalog_count_v1(void);
int ss2_catalog_item_v1(size_t index, ss2_catalog_descriptor_v1 *out);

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
