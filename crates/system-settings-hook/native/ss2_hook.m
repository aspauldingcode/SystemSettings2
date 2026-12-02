// ss2-hook.m — arm64e inject dylib for System Settings RE
// Build: clang -arch arm64e -dynamiclib ... -o libss2_hook.dylib
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreFoundation/CoreFoundation.h>
#include <ctype.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define DYLD_INTERPOSE(_replacement, _replacee)                           \
  __attribute__((used)) static struct {                                   \
    const void *replacement;                                              \
    const void *replacee;                                                 \
  } _interpose_##_replacee __attribute__((section("__DATA,__interpose"))) = { \
      (const void *)(unsigned long)&_replacement,                         \
      (const void *)(unsigned long)&_replacee}

static void log_line(const char *line) {
  const char *path = getenv("SS2_HOOK_LOG");
  if (!path || !*path) path = "/tmp/ss2-hook.log";
  FILE *f = fopen(path, "a");
  if (!f) return;
  fprintf(f, "%s\n", line);
  fclose(f);
}

static NSString *ss2_safe(id obj) {
  if (!obj) return @"";
  if ([obj isKindOfClass:[NSString class]]) return (NSString *)obj;
  if ([obj isKindOfClass:[NSNumber class]]) return [(NSNumber *)obj stringValue];
  if ([obj respondsToSelector:@selector(description)]) return [obj description];
  return @"";
}

static void dump_indent(FILE *f, int depth) {
  for (int i = 0; i < depth; i++) fputs("  ", f);
}

static void dump_view(FILE *f, NSView *view, int depth, int *count) {
  if (!view || *count > 20000) return;
  (*count)++;
  NSString *cls = NSStringFromClass([view class]);
  NSRect frame = view.frame;
  NSString *ident = view.identifier ?: @"";
  dump_indent(f, depth);
  fprintf(f, "VIEW class=%s frame=(%.1f,%.1f %.1fx%.1f) hidden=%d ident=%s",
          cls.UTF8String, frame.origin.x, frame.origin.y, frame.size.width,
          frame.size.height, view.hidden ? 1 : 0, ident.UTF8String);
  if ([view isKindOfClass:[NSControl class]]) {
    fprintf(f, " enabled=%d", ((NSControl *)view).enabled ? 1 : 0);
  }
  if ([view isKindOfClass:[NSButton class]]) {
    NSButton *b = (NSButton *)view;
    if (b.title.length) fprintf(f, " button=%s", b.title.UTF8String);
    fprintf(f, " state=%ld", (long)b.state);
  }
  if ([view isKindOfClass:[NSTextField class]]) {
    NSString *s = ((NSTextField *)view).stringValue ?: @"";
    if (s.length && s.length < 300) fprintf(f, " text=%s", s.UTF8String);
  }
  if ([view isKindOfClass:[NSPopUpButton class]]) {
    NSPopUpButton *p = (NSPopUpButton *)view;
    if (p.titleOfSelectedItem.length)
      fprintf(f, " popup=%s", p.titleOfSelectedItem.UTF8String);
    fprintf(f, " items=%lu", (unsigned long)p.numberOfItems);
  }
  fputc('\n', f);
  for (NSView *sub in view.subviews) dump_view(f, sub, depth + 1, count);
}

static CFTypeRef ax_attr(AXUIElementRef el, CFStringRef attr) {
  CFTypeRef value = NULL;
  if (AXUIElementCopyAttributeValue(el, attr, &value) == kAXErrorSuccess) return value;
  return NULL;
}

static void dump_ax(FILE *f, AXUIElementRef el, int depth, int *count) {
  if (!el || *count > 20000) return;
  (*count)++;
  CFTypeRef role = ax_attr(el, kAXRoleAttribute);
  CFTypeRef subrole = ax_attr(el, kAXSubroleAttribute);
  CFTypeRef title = ax_attr(el, kAXTitleAttribute);
  CFTypeRef value = ax_attr(el, kAXValueAttribute);
  CFTypeRef desc = ax_attr(el, kAXDescriptionAttribute);
  CFTypeRef ident = ax_attr(el, kAXIdentifierAttribute);

  dump_indent(f, depth);
  fputs("AX", f);
  if (role) {
    fprintf(f, " role=%s", [(__bridge NSString *)role UTF8String]);
    CFRelease(role);
  }
  if (subrole) {
    fprintf(f, " subrole=%s", [(__bridge NSString *)subrole UTF8String]);
    CFRelease(subrole);
  }
  if (title) {
    fprintf(f, " title=%s", [(__bridge NSString *)title UTF8String]);
    CFRelease(title);
  }
  if (value) {
    NSString *vs = ss2_safe((__bridge id)value);
    if (vs.length && vs.length < 240) fprintf(f, " value=%s", vs.UTF8String);
    CFRelease(value);
  }
  if (desc) {
    fprintf(f, " desc=%s", [(__bridge NSString *)desc UTF8String]);
    CFRelease(desc);
  }
  if (ident) {
    fprintf(f, " id=%s", [(__bridge NSString *)ident UTF8String]);
    CFRelease(ident);
  }
  fputc('\n', f);

  CFTypeRef children = ax_attr(el, kAXChildrenAttribute);
  if (children && CFGetTypeID(children) == CFArrayGetTypeID()) {
    CFArrayRef arr = (CFArrayRef)children;
    CFIndex n = CFArrayGetCount(arr);
    for (CFIndex i = 0; i < n; i++) {
      dump_ax(f, (AXUIElementRef)CFArrayGetValueAtIndex(arr, i), depth + 1, count);
    }
  }
  if (children) CFRelease(children);
}

static void dump_now(NSString *path, NSString *label) {
  FILE *f = fopen(path.fileSystemRepresentation, "w");
  if (!f) return;
  fprintf(f, "# ss2 recursive view dump\n# label=%s\n# pid=%d\n# time=%s\n",
          label.UTF8String ?: "", getpid(),
          [[[NSDate date] description] UTF8String]);

  NSArray<NSWindow *> *windows = NSApp.windows;
  fprintf(f, "\n## NSWindow count=%lu\n", (unsigned long)windows.count);
  int vcount = 0;
  for (NSWindow *w in windows) {
    fprintf(f, "\n### WINDOW title=%s class=%s visible=%d sheet=%d\n",
            (w.title ?: @"").UTF8String, NSStringFromClass(w.class).UTF8String,
            w.visible ? 1 : 0, w.sheet ? 1 : 0);
    if (w.contentView) dump_view(f, w.contentView, 1, &vcount);
    for (NSWindow *sheet in w.sheets) {
      fprintf(f, "\n#### SHEET title=%s\n", (sheet.title ?: @"").UTF8String);
      if (sheet.contentView) dump_view(f, sheet.contentView, 1, &vcount);
    }
  }
  fprintf(f, "\n# view_nodes=%d\n", vcount);

  fprintf(f, "\n## Accessibility tree\n");
  AXUIElementRef app = AXUIElementCreateApplication(getpid());
  int acount = 0;
  if (app) {
    dump_ax(f, app, 0, &acount);
    CFRelease(app);
  }
  fprintf(f, "\n# ax_nodes=%d\n", acount);
  fclose(f);
}

static void run_dump(const char *label) {
  const char *dir = getenv("SS2_VIEW_DUMP_DIR");
  if (!dir || !*dir) dir = "/tmp/ss2-view-dumps";
  mkdir(dir, 0755);
  char safe[128];
  size_t n = 0;
  for (const char *p = label; *p && n + 1 < sizeof(safe); p++) {
    char c = *p;
    safe[n++] = (isalnum((unsigned char)c) || c == '-' || c == '_') ? c : '_';
  }
  safe[n] = 0;
  char path[512];
  snprintf(path, sizeof(path), "%s/%s-%ld.txt", dir, safe, (long)time(NULL));
  NSString *p = [NSString stringWithUTF8String:path];
  NSString *l = [NSString stringWithUTF8String:label];
  void (^block)(void) = ^{ dump_now(p, l); };
  if ([NSThread isMainThread])
    block();
  else
    dispatch_sync(dispatch_get_main_queue(), block);
  char msg[640];
  snprintf(msg, sizeof(msg), "view-dump label=%s path=%s", label, path);
  log_line(msg);
}

static void *watcher(void *arg) {
  (void)arg;
  sleep(2);
  run_dump("boot");
  const char *req = getenv("SS2_VIEW_DUMP_REQUEST");
  if (!req || !*req) req = "/tmp/ss2-dump.request";
  char last[256] = {0};
  for (;;) {
    FILE *f = fopen(req, "r");
    if (f) {
      char buf[256] = {0};
      if (fgets(buf, sizeof(buf), f)) {
        // trim
        size_t len = strlen(buf);
        while (len && (buf[len - 1] == '\n' || buf[len - 1] == '\r')) buf[--len] = 0;
        if (len && strcmp(buf, last) != 0) {
          strncpy(last, buf, sizeof(last) - 1);
          usleep(800000);
          run_dump(buf);
          unlink(req);
        }
      }
      fclose(f);
    }
    usleep(250000);
  }
  return NULL;
}

static void CFPreferencesSetAppValue_hook(CFStringRef key, CFTypeRef value,
                                          CFStringRef applicationID) {
  char msg[512];
  char kbuf[128] = {0}, abuf[128] = {0};
  if (key)
    CFStringGetCString(key, kbuf, sizeof(kbuf), kCFStringEncodingUTF8);
  if (applicationID)
    CFStringGetCString(applicationID, abuf, sizeof(abuf), kCFStringEncodingUTF8);
  snprintf(msg, sizeof(msg), "CFPreferencesSetAppValue key=%s app=%s", kbuf, abuf);
  log_line(msg);
  CFPreferencesSetAppValue(key, value, applicationID);
}

DYLD_INTERPOSE(CFPreferencesSetAppValue_hook, CFPreferencesSetAppValue);

static void log_pref_value(CFStringRef key, CFTypeRef value) {
  char msg[512];
  char kbuf[128] = {0};
  if (key) CFStringGetCString(key, kbuf, sizeof(kbuf), kCFStringEncodingUTF8);
  if (value && CFGetTypeID(value) == CFBooleanGetTypeID()) {
    snprintf(msg, sizeof(msg), "pref key=%s value=%d", kbuf, CFBooleanGetValue(value) ? 1 : 0);
  } else {
    snprintf(msg, sizeof(msg), "pref key=%s value=%@", kbuf, value);
  }
  log_line(msg);
}

static void CFPreferencesSetValue_hook(CFStringRef key, CFTypeRef value,
                                       CFStringRef applicationID,
                                       CFStringRef userName, CFStringRef hostName) {
  log_pref_value(key, value);
  CFPreferencesSetValue(key, value, applicationID, userName, hostName);
}

DYLD_INTERPOSE(CFPreferencesSetValue_hook, CFPreferencesSetValue);

static void CFPreferencesSetMultiple_hook(CFDictionaryRef keysToSet,
                                          CFArrayRef keysToRemove,
                                          CFStringRef applicationID,
                                          CFStringRef userName,
                                          CFStringRef hostName) {
  char msg[256];
  char abuf[128] = {0};
  if (applicationID)
    CFStringGetCString(applicationID, abuf, sizeof(abuf), kCFStringEncodingUTF8);
  snprintf(msg, sizeof(msg), "pref set-multiple app=%s keys=%ld remove=%ld", abuf,
           keysToSet ? (long)CFDictionaryGetCount(keysToSet) : 0L,
           keysToRemove ? (long)CFArrayGetCount(keysToRemove) : 0L);
  log_line(msg);
  if (keysToSet) {
    CFIndex n = CFDictionaryGetCount(keysToSet);
    const void **keys = calloc((size_t)n, sizeof(void *));
    const void **values = calloc((size_t)n, sizeof(void *));
    CFDictionaryGetKeysAndValues(keysToSet, keys, values);
    for (CFIndex i = 0; i < n; i++) {
      log_pref_value((CFStringRef)keys[i], (CFTypeRef)values[i]);
    }
    free(keys);
    free(values);
  }
  CFPreferencesSetMultiple(keysToSet, keysToRemove, applicationID, userName, hostName);
}

DYLD_INTERPOSE(CFPreferencesSetMultiple_hook, CFPreferencesSetMultiple);

__attribute__((constructor)) static void ss2_init(void) {
  char msg[256];
  snprintf(msg, sizeof(msg), "ss2-hook loaded pid=%d arm64e", getpid());
  log_line(msg);
  pthread_t t;
  pthread_create(&t, NULL, watcher, NULL);
  pthread_detach(t);
}
