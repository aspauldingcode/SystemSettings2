#include "ss2.h"

#include <stdlib.h>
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
    return matches ? 0 : 4;
}
