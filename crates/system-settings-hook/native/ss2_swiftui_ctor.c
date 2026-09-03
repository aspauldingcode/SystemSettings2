// Ensure dylib constructor runs (Swift -parse-as-library skips top-level side effects).
#include <stdint.h>

void ss2_swiftui_dump_start(void);

__attribute__((constructor))
static void ss2_swiftui_dump_ctor(void) {
  ss2_swiftui_dump_start();
}
