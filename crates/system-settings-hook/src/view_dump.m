// Recursive AppKit + AX dump for System Settings RE (injected dylib).
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static void dump_indent(FILE *f, int depth) {
  for (int i = 0; i < depth; i++) fputs("  ", f);
}

static NSString *ss2_safe(id obj) {
  if (!obj) return @"";
  if ([obj isKindOfClass:[NSString class]]) return (NSString *)obj;
  if ([obj isKindOfClass:[NSNumber class]]) return [(NSNumber *)obj stringValue];
  if ([obj respondsToSelector:@selector(description)]) {
    return [obj description];
  }
  return @"";
}

static void dump_view(FILE *f, NSView *view, int depth, int *count) {
  if (!view || *count > 20000) return;
  (*count)++;
  NSString *cls = NSStringFromClass([view class]);
  NSRect frame = view.frame;
  NSString *ident = view.identifier ?: @"";
  NSString *tool = view.toolTip ?: @"";
  dump_indent(f, depth);
  fprintf(f, "VIEW class=%s frame=(%.1f,%.1f %.1fx%.1f) hidden=%d ident=%s",
          cls.UTF8String, frame.origin.x, frame.origin.y, frame.size.width,
          frame.size.height, view.isHidden ? 1 : 0, ident.UTF8String);
  if (tool.length) fprintf(f, " tip=%s", tool.UTF8String);
  if ([view isKindOfClass:[NSControl class]]) {
    NSControl *c = (NSControl *)view;
    fprintf(f, " enabled=%d", c.isEnabled ? 1 : 0);
  }
  if ([view isKindOfClass:[NSButton class]]) {
    NSButton *b = (NSButton *)view;
    NSString *t = b.title ?: @"";
    if (t.length) fprintf(f, " button=%s", t.UTF8String);
    fprintf(f, " state=%ld", (long)b.state);
  }
  if ([view isKindOfClass:[NSTextField class]]) {
    NSTextField *t = (NSTextField *)view;
    NSString *s = t.stringValue ?: @"";
    if (s.length && s.length < 300) fprintf(f, " text=%s", s.UTF8String);
  }
  if ([view isKindOfClass:[NSPopUpButton class]]) {
    NSPopUpButton *p = (NSPopUpButton *)view;
    NSString *t = p.titleOfSelectedItem ?: @"";
    if (t.length) fprintf(f, " popup=%s", t.UTF8String);
    fprintf(f, " items=%lu", (unsigned long)p.numberOfItems);
  }
  fputc('\n', f);
  for (NSView *sub in view.subviews) {
    dump_view(f, sub, depth + 1, count);
  }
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
  CFTypeRef enabled = ax_attr(el, kAXEnabledAttribute);
  CFTypeRef focused = ax_attr(el, kAXFocusedAttribute);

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
  if (enabled) {
    if (CFGetTypeID(enabled) == CFBooleanGetTypeID())
      fprintf(f, " enabled=%d", CFBooleanGetValue(enabled) ? 1 : 0);
    CFRelease(enabled);
  }
  if (focused) {
    if (CFGetTypeID(focused) == CFBooleanGetTypeID())
      fprintf(f, " focused=%d", CFBooleanGetValue(focused) ? 1 : 0);
    CFRelease(focused);
  }
  fputc('\n', f);

  CFTypeRef children = ax_attr(el, kAXChildrenAttribute);
  if (children && CFGetTypeID(children) == CFArrayGetTypeID()) {
    CFArrayRef arr = (CFArrayRef)children;
    CFIndex n = CFArrayGetCount(arr);
    for (CFIndex i = 0; i < n; i++) {
      AXUIElementRef child = (AXUIElementRef)CFArrayGetValueAtIndex(arr, i);
      dump_ax(f, child, depth + 1, count);
    }
  }
  if (children) CFRelease(children);
}

static void dump_now(NSString *path, NSString *label) {
  FILE *f = fopen(path.fileSystemRepresentation, "w");
  if (!f) return;
  fprintf(f, "# ss2 recursive view dump\n");
  fprintf(f, "# label=%s\n", label.UTF8String ?: "");
  fprintf(f, "# pid=%d\n", getpid());
  fprintf(f, "# time=%s\n", [[[NSDate date] description] UTF8String]);

  NSArray<NSWindow *> *windows = [NSApplication sharedApplication].windows;
  fprintf(f, "\n## NSWindow count=%lu\n", (unsigned long)windows.count);
  int vcount = 0;
  for (NSWindow *w in windows) {
    fprintf(f, "\n### WINDOW title=%s class=%s visible=%d sheet=%d\n",
            (w.title ?: @"").UTF8String, NSStringFromClass([w class]).UTF8String,
            w.isVisible ? 1 : 0, w.isSheet ? 1 : 0);
    if (w.contentView) dump_view(f, w.contentView, 1, &vcount);
    // Attached sheets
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

int ss2_dump_views_to_file(const char *path, const char *label) {
  if (!path) return -1;
  NSString *p = [NSString stringWithUTF8String:path];
  NSString *l = label ? [NSString stringWithUTF8String:label] : @"unnamed";
  if ([NSThread isMainThread]) {
    dump_now(p, l);
    return 0;
  }
  dispatch_sync(dispatch_get_main_queue(), ^{ dump_now(p, l); });
  return 0;
}
