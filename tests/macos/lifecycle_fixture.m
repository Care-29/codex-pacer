#import "../../desktop/native/lifecycle.h"
#import <assert.h>

// Synthetic process metadata and an isolated notification center. This test
// never enumerates, launches or signals a real process or workspace app.
@interface FixtureApp : NSObject
@property(nonatomic, copy) NSString *bundleIdentifier;
@end
@implementation FixtureApp
@end

int main(void) {
    @autoreleasepool {
        NSNotificationCenter *center = [NSNotificationCenter new];
        NSString *target = @"local.pacer.fixture";
        FixtureApp *desktop = [FixtureApp new], *other = [FixtureApp new];
        desktop.bundleIdentifier = target;
        other.bundleIdentifier = @"local.pacer.fixture.cli";
        __block BOOL present = NO;
        NSMutableArray *history = [NSMutableArray new];
        __attribute__((objc_precise_lifetime)) id sub =
            PacerObserveDesktop(center, target, ^BOOL { return present; },
                              ^(BOOL value) { [history addObject:@(value)]; });
        assert([history isEqual:@[@NO]]);
        void (^post)(NSNotificationName, id) = ^(NSNotificationName name, id app) {
            [center postNotificationName:name object:nil userInfo:@{NSWorkspaceApplicationKey:app}];
        };
        post(NSWorkspaceDidLaunchApplicationNotification, other);
        assert(history.count == 1); // A CLI/helper cannot activate Pacer.
        present = YES;
        post(NSWorkspaceDidLaunchApplicationNotification, desktop);
        post(NSWorkspaceDidTerminateApplicationNotification, desktop); // replacement already exists
        present = NO;
        post(NSWorkspaceDidTerminateApplicationNotification, desktop);
        BOOL matches = [history isEqual:@[@NO,@YES,@YES,@NO]];
        assert(matches);
        PacerCancelObservation(sub);
        post(NSWorkspaceDidLaunchApplicationNotification, desktop);
        assert(history.count == 4);
        NSLog(@"native lifecycle fixture OK: absence, CLI, launch, replacement, exit, unsubscribe");
    }
    return 0;
}
