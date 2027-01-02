#include "ss2.h"

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

static int print_catalog(int general_only) {
    const size_t count = ss2_catalog_count_v1();
    if (count == 0) {
        return 10;
    }
    ss2_catalog_descriptor_v1 out = {0};
    out.struct_size = sizeof(out);
    if (ss2_catalog_item_v1(count, &out) != SS2_CATALOG_INDEX_OUT_OF_RANGE) {
        return 11;
    }

    size_t general_rows = 0;
    for (size_t index = 0; index < count; index++) {
        ss2_catalog_descriptor_v1 item = {0};
        item.struct_size = sizeof(item);
        if (ss2_catalog_item_v1(index, &item) != SS2_CATALOG_BUFFER_TOO_SMALL) {
            return 12;
        }
        item.section = calloc(item.section_required, 1);
        item.subsection = calloc(item.subsection_required, 1);
        item.key = calloc(item.key_required, 1);
        item.label = calloc(item.label_required, 1);
        if (item.section == NULL || item.subsection == NULL ||
            item.key == NULL || item.label == NULL) {
            free(item.section);
            free(item.subsection);
            free(item.key);
            free(item.label);
            return 13;
        }
        item.section_capacity = item.section_required;
        item.subsection_capacity = item.subsection_required;
        item.key_capacity = item.key_required;
        item.label_capacity = item.label_required;
        if (ss2_catalog_item_v1(index, &item) != SS2_CATALOG_OK) {
            free(item.section);
            free(item.subsection);
            free(item.key);
            free(item.label);
            return 14;
        }
        if (!general_only || strcmp(item.section, "general") == 0) {
            const char *access = item.access == SS2_CATALOG_ACCESS_GET ? "GET" :
                item.access == SS2_CATALOG_ACCESS_SET ? "SET" : NULL;
            if (access == NULL) {
                free(item.section);
                free(item.subsection);
                free(item.key);
                free(item.label);
                return 15;
            }
            printf("%s/%s/%s  %s  %s%s\n", item.section, item.subsection,
                item.key, item.label, access,
                (item.flags & SS2_CATALOG_FLAG_SENSITIVE) ? "  sensitive" : "");
            general_rows++;
        }
        free(item.section);
        free(item.subsection);
        free(item.key);
        free(item.label);
    }
    return general_only && general_rows == 0 ? 16 : 0;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--catalog") == 0) {
        return print_catalog(1);
    }
    if (argc == 2 && strcmp(argv[1], "--catalog-all") == 0) {
        return print_catalog(0);
    }
    if (argc == 2 && strcmp(argv[1], "--appearance-theme") == 0) {
        char theme[128];
        if (ss2_get("appearance", "theme", theme, sizeof(theme)) != 0 ||
            strncmp(theme, "theme=", 6) != 0) {
            return 18;
        }
        puts(theme);
        return 0;
    }
    if (argc == 2 && strcmp(argv[1], "--appearance-theme-v1") == 0) {
        uint32_t theme = UINT32_MAX;
        uint32_t compatibility_theme = UINT32_MAX;
        if (ss2_appearance_get_enum_v1(SS2_APPEARANCE_ENUM_THEME, &theme) != 0 ||
            ss2_appearance_get_theme_v1(&compatibility_theme) != 0 ||
            compatibility_theme != theme) {
            return 22;
        }
        const char *token = theme == SS2_THEME_LIGHT ? "light" :
            theme == SS2_THEME_DARK ? "dark" :
            theme == SS2_THEME_AUTO ? "auto" : NULL;
        if (token == NULL) {
            return 23;
        }
        printf("theme=%s\n", token);
        return 0;
    }
    if (argc == 2 && strcmp(argv[1], "--appearance-accent-v1") == 0) {
        uint32_t accent = UINT32_MAX;
        uint32_t compatibility_accent = UINT32_MAX;
        if (ss2_appearance_get_enum_v1(SS2_APPEARANCE_ENUM_ACCENT, &accent) != 0 ||
            ss2_appearance_get_accent_v1(&compatibility_accent) != 0 ||
            compatibility_accent != accent) {
            return 25;
        }
        const char *token = accent == SS2_ACCENT_MULTICOLOR ? "multicolor" :
            accent == SS2_ACCENT_BLUE ? "blue" :
            accent == SS2_ACCENT_PURPLE ? "purple" :
            accent == SS2_ACCENT_PINK ? "pink" :
            accent == SS2_ACCENT_RED ? "red" :
            accent == SS2_ACCENT_ORANGE ? "orange" :
            accent == SS2_ACCENT_YELLOW ? "yellow" :
            accent == SS2_ACCENT_GREEN ? "green" :
            accent == SS2_ACCENT_GRAPHITE ? "graphite" : NULL;
        if (token == NULL) {
            return 26;
        }
        printf("accent=%s\n", token);
        return 0;
    }
    if (argc != 1) {
        return 17;
    }
    if (ss2_apply("ss2-test-unknown-pane", "unknown", "on") != 1) {
        return 1;
    }
    if (ss2_last_error_code_v1() != SS2_ERROR_UNSUPPORTED) {
        return 19;
    }
    size_t required = 0;
    if (ss2_last_error_copy_v1(NULL, 0, &required) != 1 || required == 0) {
        return 2;
    }

    char *message = malloc(required);
    if (message == NULL) {
        return 3;
    }
    const int copy_status = ss2_last_error_copy_v1(message, required, &required);
    const char *legacy = ss2_last_error();
    const int matches = copy_status == 0 && legacy != NULL &&
        strcmp(message, "unknown ss2_apply page") == 0 &&
        strcmp(legacy, message) == 0;
    free(message);
    if (!matches) {
        return 4;
    }

    if (ss2_appearance_get_theme_v1(NULL) != 1 ||
        ss2_last_error_code_v1() != SS2_ERROR_INVALID_ARGUMENT) {
        return 24;
    }
    if (ss2_appearance_get_accent_v1(NULL) != 1 ||
        ss2_last_error_code_v1() != SS2_ERROR_INVALID_ARGUMENT) {
        return 27;
    }
    uint32_t unsupported_enum = UINT32_MAX;
    if (ss2_appearance_get_enum_v1(99, &unsupported_enum) != 1 ||
        ss2_last_error_code_v1() != SS2_ERROR_UNSUPPORTED ||
        unsupported_enum != UINT32_MAX) {
        return 28;
    }

    if (ss2_apply("general", "model", "untouched") != 1 ||
        ss2_last_error_code_v1() != SS2_ERROR_READ_ONLY) {
        return 21;
    }

    char model[512];
    if (ss2_get("general", "model", model, sizeof(model)) != 0 ||
        strncmp(model, "model=", 6) != 0 ||
        ss2_last_error_code_v1() != SS2_ERROR_NONE) {
        return 5;
    }

    char short_buffer[2];
    if (ss2_get("general", "model", short_buffer, sizeof(short_buffer)) == 0 ||
        ss2_last_error_code_v1() != SS2_ERROR_BUFFER_TOO_SMALL) {
        return 20;
    }

    char serial[128];
    if (ss2_get("general", "serial", serial, sizeof(serial)) != 0 ||
        strcmp(serial, "serial=••••••••") != 0) {
        return 6;
    }
    puts(model);
    return 0;
}
