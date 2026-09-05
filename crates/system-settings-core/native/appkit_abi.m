#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>
#import <objc/message.h>
#import <objc/runtime.h>

// rustc cannot pass CGRect HFAs into objc_msgSend. Window + glyph raster
// stay in this shim; Settings apply logic is the Rust helpers.

id ss2_titled_window(const char *title) {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    NSWindow *window = [[NSWindow alloc]
        initWithContentRect:NSMakeRect(0, 0, 420, 160)
                  styleMask:NSWindowStyleMaskTitled
                    backing:NSBackingStoreBuffered
                      defer:NO];
    window.title = title ? @(title) : @"";
    window.releasedWhenClosed = NO;
    [window center];
    [window makeKeyAndOrderFront:nil];
    return window;
}

void ss2_window_close(id window) {
    [(NSWindow *)window close];
}

static NSColor *style_color(NSString *token) {
    struct {
        const char *name;
        CGFloat r, g, b;
    } colors[] = {
        {"gray", 0.557, 0.557, 0.576},
        {"blue", 0.353, 0.784, 0.980},
        {"purple", 0.686, 0.322, 0.871},
        {"pink", 1.0, 0.176, 0.333},
        {"red", 1.0, 0.231, 0.188},
        {"orange", 1.0, 0.584, 0.0},
        {"yellow", 1.0, 0.800, 0.0},
        {"green", 0.204, 0.780, 0.349},
        {"cyan", 0.667, 0.941, 0.949},
        {"magenta", 0.941, 0.718, 0.925},
        {"greenish-cyan", 0.694, 0.957, 0.765},
        {"dark-gray", 0.561, 0.561, 0.561},
        {"grayish-cyan", 0.816, 0.910, 0.918},
        {"grayish-purple", 0.839, 0.808, 0.871},
        {"grayish-green", 0.831, 0.867, 0.816},
        {"grayish-orange", 0.851, 0.831, 0.812},
        {"cyan-blue", 0.780, 0.843, 0.906},
        {"tan", 0.902, 0.839, 0.749},
        {NULL, 0, 0, 0},
    };
    NSString *key = token.lowercaseString;
    for (int i = 0; colors[i].name; i++) {
        if ([key isEqualToString:@(colors[i].name)]) {
            return [NSColor colorWithSRGBRed:colors[i].r green:colors[i].g blue:colors[i].b alpha:1];
        }
    }
    return [NSColor colorWithSRGBRed:0.353 green:0.784 blue:0.980 alpha:1];
}

id ss2_eligible_watches(void) {
    Class Mgr = NSClassFromString(@"SFAutoUnlockManager");
    if (!Mgr) {
        return @[];
    }
    id mgr = [[Mgr alloc] init];
    __block NSArray *out = @[];
    __block BOOL done = NO;
    void (^finish)(id, id) = ^(id devices, id error) {
        (void)error;
        if ([devices isKindOfClass:[NSArray class]]) {
            out = devices;
        } else if ([devices isKindOfClass:[NSSet class]]) {
            out = [devices allObjects];
        }
        done = YES;
    };
    ((void (*)(id, SEL, id))objc_msgSend)(
        mgr, sel_registerName("eligibleAutoUnlockDevicesWithCompletionHandler:"), finish);
    NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:2.0];
    while (!done && [deadline timeIntervalSinceNow] > 0) {
        [[NSRunLoop currentRunLoop] runMode:NSDefaultRunLoopMode
                                 beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
    }
    return out;
}

int ss2_write_glyph_jpeg(const char *glyph, const char *style, int monogram, const char *dest) {
    NSSize size = NSMakeSize(512, 512);
    NSImage *image = [[NSImage alloc] initWithSize:size];
    [image lockFocus];
    [style_color(style ? @(style) : @"blue") setFill];
    NSRectFill(NSMakeRect(0, 0, size.width, size.height));
    CGFloat font_size = monogram ? 220 : 280;
    NSDictionary *attrs = @{
        NSFontAttributeName : [NSFont systemFontOfSize:font_size],
        NSForegroundColorAttributeName : [NSColor whiteColor],
    };
    NSString *text = glyph ? @(glyph) : @"";
    NSSize text_size = [text sizeWithAttributes:attrs];
    NSPoint origin = NSMakePoint((size.width - text_size.width) / 2.0,
        (size.height - text_size.height) / 2.0);
    [text drawAtPoint:origin withAttributes:attrs];
    [image unlockFocus];
    NSData *tiff = [image TIFFRepresentation];
    NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:tiff];
    NSData *jpeg = [rep representationUsingType:NSBitmapImageFileTypeJPEG properties:@{
        NSImageCompressionFactor : @0.9
    }];
    return [jpeg writeToFile:@(dest) atomically:YES] ? 0 : 3;
}

int ss2_rasterize_trackpad_chapter(
    const char *movie, const char *chapter, const char *out_dir, int max_frames) {
    if (!movie || !chapter || !out_dir) {
        return 2;
    }
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:[NSURL fileURLWithPath:@(movie)] options:nil];
    NSMutableArray *langs = [NSMutableArray array];
    for (NSLocale *loc in asset.availableChapterLocales) {
        if (loc.localeIdentifier.length) {
            [langs addObject:loc.localeIdentifier];
        }
    }
    NSArray *groups = [asset chapterMetadataGroupsBestMatchingPreferredLanguages:langs];
    CMTimeRange range = kCMTimeRangeInvalid;
    for (AVTimedMetadataGroup *group in groups) {
        NSString *title = @"";
        for (AVMetadataItem *item in group.items) {
            NSString *value = item.stringValue;
            if (value.length) {
                title = value;
            }
        }
        if ([title isEqualToString:@(chapter)]) {
            range = group.timeRange;
            break;
        }
    }
    if (CMTIMERANGE_IS_INVALID(range) || CMTIMERANGE_IS_EMPTY(range)) {
        fprintf(stderr, "chapter not found: %s\n", chapter);
        return 1;
    }
    [[NSFileManager defaultManager] createDirectoryAtPath:@(out_dir)
                              withIntermediateDirectories:YES
                                               attributes:nil
                                                    error:NULL];
    AVAssetImageGenerator *gen = [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
    gen.appliesPreferredTrackTransform = YES;
    gen.maximumSize = CGSizeMake(640, 400);
    gen.requestedTimeToleranceBefore = kCMTimeZero;
    gen.requestedTimeToleranceAfter = kCMTimeZero;
    int n = max_frames < 2 ? 2 : max_frames;
    for (int i = 0; i < n; i++) {
        double frac = (double)i / (double)n;
        CMTime t = CMTimeAdd(range.start, CMTimeMultiplyByFloat64(range.duration, frac));
        NSError *err = nil;
        CGImageRef cg = [gen copyCGImageAtTime:t actualTime:NULL error:&err];
        if (!cg) {
            continue;
        }
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:cg];
        CGImageRelease(cg);
        NSData *jpeg = [rep representationUsingType:NSBitmapImageFileTypeJPEG properties:@{
            NSImageCompressionFactor : @0.72
        }];
        NSString *dest = [@(out_dir) stringByAppendingPathComponent:
            [NSString stringWithFormat:@"%02d.jpg", i]];
        [jpeg writeToFile:dest atomically:YES];
    }
    printf("ok %s %d\n", chapter, n);
    return 0;
}
