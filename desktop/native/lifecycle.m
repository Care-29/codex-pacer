#import "lifecycle.h"

@interface PacerSubscription : NSObject
@property(nonatomic, strong) NSNotificationCenter *center;
@property(nonatomic, strong) NSMutableArray *tokens;
@end
@implementation PacerSubscription
- (void)invalidate {
    for (id token in _tokens) [_center removeObserver:token];
    [_tokens removeAllObjects];
}
- (void)dealloc {
    [self invalidate];
}
@end

id PacerObserveDesktop(NSNotificationCenter *center, NSString *target,
                       BOOL (^sample)(void), PacerPresenceChanged changed) {
    NSCAssert([NSThread isMainThread], @"register on main thread");
    PacerSubscription *subscription = [PacerSubscription new];
    subscription.center = center;
    subscription.tokens = [NSMutableArray new];
    for (NSNotificationName name in @[NSWorkspaceDidLaunchApplicationNotification,
                                      NSWorkspaceDidTerminateApplicationNotification]) {
        id token = [center addObserverForName:name object:nil queue:NSOperationQueue.mainQueue
                                   usingBlock:^(NSNotification *notice) {
            NSRunningApplication *app = notice.userInfo[NSWorkspaceApplicationKey];
            if (!app || ![target isEqualToString:app.bundleIdentifier]) return;
            // Resample on both events. Never turn a launch event directly into
            // permission to act. Also invalidate on a restart with no sampled gap.
            changed(sample());
        }];
        [subscription.tokens addObject:token];
    }
    // Subscribe first: an instance starting during setup must not be missed.
    changed(sample());
    return subscription;
}

void PacerCancelObservation(id subscription) {
    [(PacerSubscription *)subscription invalidate];
}

void PacerStartDesktopObservation(void (*changed)(int)) {
    // Register once for the process; no timer, subprocess, app activation, AX,
    // Apple Event, window enumeration, or on-disk account/session lookup.
    static id subscription;
    if (subscription) return;
    NSString *target = @"com.openai.codex";
    subscription = PacerObserveDesktop(NSWorkspace.sharedWorkspace.notificationCenter,
                                       target, ^BOOL {
        for (NSRunningApplication *app in
             [NSRunningApplication runningApplicationsWithBundleIdentifier:target]) {
            if (!app.isTerminated) return YES;
        }
        return NO;
    }, ^(BOOL possibleDesktop) { changed(possibleDesktop ? 1 : 0); });
}

// Only the local build's known installation. Never launch or activate a GUI.
int PacerExistingCodexPID(void) {
    @autoreleasepool {
        NSArray<NSRunningApplication *> *apps =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.openai.codex"];
        if (apps.count != 1) return 0;
        NSRunningApplication *app = apps.firstObject;
        if (app.isTerminated || ![app.bundleURL.path isEqualToString:@"/Applications/ChatGPT.app"]) return 0;
        return app.processIdentifier;
    }
}
