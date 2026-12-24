// Cross-process order cannot be verified with NSWindow.orderedIndex, which
// is app-local. Compare only the three window IDs owned by this fixture.
#import <assert.h>
#import "../../desktop/native/capsule.m"

static void action(int value) { (void)value; }

static NSArray *testOrder(NSInteger host, NSInteger cover) {
    NSMutableArray *rows = [NSMutableArray array];
    for (NSNumber *number in [NSWindow windowNumbersWithOptions:NSWindowNumberListAllApplications]) {
        NSInteger n = number.integerValue;
        if (n == host || n == cover || n == panel.windowNumber)
            [rows addObject:@{(id)kCGWindowNumber:number, (id)kCGWindowLayer:@0}];
    }
    return rows;
}

static void checkOrder(NSInteger host, NSInteger cover, NSRect frame) {
    NSArray *rows = testOrder(host,cover);
    targetNeedsOrdering = needsHostOrder(rows,host,panel.windowNumber);
    trackFrame(frame);
    rows = testOrder(host,cover);
    assert(rows.count == 3);
    assert([rows[0][(id)kCGWindowNumber] integerValue] == cover);
    assert([rows[1][(id)kCGWindowNumber] integerValue] == panel.windowNumber);
    assert([rows[2][(id)kCGWindowNumber] integerValue] == host);
    assert(panel.level == NSNormalWindowLevel && !panel.isKeyWindow);
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSRect frame = NSInsetRect(NSScreen.mainScreen.visibleFrame,85,85);
        NSWindow *(^window)(NSRect) = ^(NSRect rect) {
            return [[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless
                backing:NSBackingStoreBuffered defer:NO];
        };
        if (argc == 3) {
            NSInteger host = atol(argv[1]), cover = atol(argv[2]);
            NSWindow *shell = window(frame);
            PacerStartCapsule((__bridge void *)shell,1,0,0,action);
            targetWindowNumber = host;
            data = (PacerGauge){.ready=1, .five=80, .week=90};
            dockForeground = YES;
            trackFrame(frame);
            applicationActivated(@"com.apple.finder");
            checkOrder(host, cover, frame);
            [panel orderWindow:NSWindowBelow relativeTo:host];
            assert(needsHostOrder(testOrder(host,cover),host,panel.windowNumber));
            checkOrder(host, cover, frame);
            [panel orderOut:nil];
            checkOrder(host, cover, frame);
            [panel orderOut:nil];
            return 0;
        }
        NSWindow *host = window(frame);
        NSWindow *cover = window(NSMakeRect(NSMidX(frame)-90, NSMaxY(frame)-80, 180, 80));
        [host orderFrontRegardless];
        [cover orderFrontRegardless];
        NSTask *child = [NSTask new];
        child.executableURL = NSBundle.mainBundle.executableURL;
        child.arguments = @[@(host.windowNumber).stringValue, @(cover.windowNumber).stringValue];
        NSError *error = nil;
        assert([child launchAndReturnError:&error]);
        [child waitUntilExit];
        [cover orderOut:nil];
        [host orderOut:nil];
        if (child.terminationStatus) return 1;
        puts("AppKit cross-process order OK: foreground > panel > workspace, restore without key focus.");
    }
    return 0;
}
