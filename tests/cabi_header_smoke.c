#include "ss2.h"

int main(void) {
    size_t required = 0;
    int status = ss2_last_error_copy_v1(NULL, 0, &required);
    const char *legacy_ss2 = ss2_last_error();
    const char *legacy_wallpaper = wallpaperkit_last_error();
    return status + (legacy_ss2 != NULL) + (legacy_wallpaper != NULL);
}
