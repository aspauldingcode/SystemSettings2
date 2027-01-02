#include "ss2.h"

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

static int appearance_option(uint32_t field, size_t index, uint32_t *value,
    char *token, size_t token_capacity) {
    ss2_appearance_enum_option_descriptor_v1 option = {0};
    option.struct_size = sizeof(option);
    option.token = token;
    option.token_capacity = token_capacity;
    const int status = ss2_appearance_enum_option_v1(field, index, &option);
    if (status != SS2_APPEARANCE_ENUM_OPTION_OK || option.field != field) {
        return status ? status : SS2_APPEARANCE_ENUM_OPTION_INVALID_ARGUMENT;
    }
    *value = option.value;
    return 0;
}

static int print_appearance_options(void) {
    const uint32_t fields[] = { SS2_APPEARANCE_ENUM_THEME, SS2_APPEARANCE_ENUM_ACCENT };
    const char *names[] = { "theme", "accent" };
    for (size_t f = 0; f < 2; f++) {
        const size_t count = ss2_appearance_enum_option_count_v1(fields[f]);
        for (size_t index = 0; index < count; index++) {
            uint32_t value = UINT32_MAX;
            char token[32];
            if (appearance_option(fields[f], index, &value, token, sizeof(token)) != 0) {
                return 29;
            }
            printf("%s/%u=%s\n", names[f], value, token);
        }
    }
    return 0;
}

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
        char token[32];
        int found = 0;
        for (size_t index = 0; index < ss2_appearance_enum_option_count_v1(SS2_APPEARANCE_ENUM_THEME); index++) {
            uint32_t option_value = UINT32_MAX;
            if (appearance_option(SS2_APPEARANCE_ENUM_THEME, index, &option_value,
                    token, sizeof(token)) != 0) {
                return 23;
            }
            if (option_value == theme) { found = 1; break; }
        }
        if (!found) {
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
        char token[32];
        int found = 0;
        for (size_t index = 0; index < ss2_appearance_enum_option_count_v1(SS2_APPEARANCE_ENUM_ACCENT); index++) {
            uint32_t option_value = UINT32_MAX;
            if (appearance_option(SS2_APPEARANCE_ENUM_ACCENT, index, &option_value,
                    token, sizeof(token)) != 0) {
                return 26;
            }
            if (option_value == accent) { found = 1; break; }
        }
        if (!found) {
            return 26;
        }
        printf("accent=%s\n", token);
        return 0;
    }
    if (argc == 2 && strcmp(argv[1], "--appearance-options") == 0) {
        return print_appearance_options();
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

    ss2_appearance_enum_option_descriptor_v1 option = {0};
    option.struct_size = sizeof(option);
    if (ss2_appearance_enum_option_count_v1(SS2_APPEARANCE_ENUM_THEME) != 3 ||
        ss2_appearance_enum_option_count_v1(SS2_APPEARANCE_ENUM_ACCENT) != 9 ||
        ss2_appearance_enum_option_count_v1(99) != 0 ||
        ss2_appearance_enum_option_v1(99, 0, &option) != SS2_APPEARANCE_ENUM_OPTION_UNSUPPORTED_FIELD ||
        ss2_last_error_code_v1() != SS2_ERROR_UNSUPPORTED ||
        ss2_appearance_enum_option_v1(SS2_APPEARANCE_ENUM_THEME, 3, &option) !=
            SS2_APPEARANCE_ENUM_OPTION_INDEX_OUT_OF_RANGE) {
        return 30;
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
