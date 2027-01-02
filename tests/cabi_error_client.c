#include "ss2.h"

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    if (ss2_apply("ss2-test-unknown-pane", "unknown", "on") != 1) {
        return 1;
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

    char model[512];
    if (ss2_get("general", "model", model, sizeof(model)) != 0 ||
        strncmp(model, "model=", 6) != 0) {
        return 5;
    }

    char serial[128];
    if (ss2_get("general", "serial", serial, sizeof(serial)) != 0 ||
        strcmp(serial, "serial=••••••••") != 0) {
        return 6;
    }
    puts(model);
    return 0;
}
