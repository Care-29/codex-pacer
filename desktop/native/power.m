#import <AppKit/AppKit.h>
#import <IOKit/pwr_mgt/IOPMLib.h>
#import <time.h>
// Process-scoped idle assertion only; no system settings or display assertions.
uint32_t PacerHoldIdle(void) {
    IOPMAssertionID ident = kIOPMNullAssertionID;
    if (IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleSystemSleep,
        kIOPMAssertionLevelOn, CFSTR("Codex Pacer: scheduled work"), &ident) != kIOReturnSuccess) return 0;
    return ident;
}
void PacerReleaseIdle(uint32_t ident) { if (ident) IOPMAssertionRelease(ident); }
void PacerObserveClock(NSNotificationCenter *workspace, NSNotificationCenter *local, void (^changed)(void)) {
    [workspace addObserverForName:NSWorkspaceDidWakeNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){ (void)n; changed(); }];
    for (NSString *name in @[NSSystemTimeZoneDidChangeNotification, NSSystemClockDidChangeNotification]) {
        [local addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){ (void)n; tzset(); changed(); }];
    }
}
void PacerStartClock(void (*changed)(void)) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{PacerObserveClock(NSWorkspace.sharedWorkspace.notificationCenter, NSNotificationCenter.defaultCenter, ^{changed();});});
}
int PacerIdleEnabled(int fixture) {
    NSString *key = fixture ? @"FixturePreventIdle" : @"PreventIdle";
    id obj = [NSUserDefaults.standardUserDefaults objectForKey:key]; return !obj || [obj boolValue];
}
void PacerSaveIdle(int fixture, int value) {
    [NSUserDefaults.standardUserDefaults setBool:(value != 0) forKey:(fixture ? @"FixturePreventIdle" : @"PreventIdle")];
}
// The standard macOS Quit menu and Dock both send terminate: directly to
// NSApplication. Tao's normal programmatic exit callback is a separate path.
// Preserve the application's existing delegate for all unrelated messages.
@interface PacerQuitDelegate : NSObject<NSApplicationDelegate>
@property(nonatomic,strong) id<NSApplicationDelegate> previous;
@property(nonatomic,assign) int (*allow)(void);
@end
@implementation PacerQuitDelegate
- (BOOL)respondsToSelector:(SEL)s { return [super respondsToSelector:s] || [self.previous respondsToSelector:s]; }
- (id)forwardingTargetForSelector:(SEL)s { return [self.previous respondsToSelector:s] ? self.previous : [super forwardingTargetForSelector:s]; }
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)app {
    if (!self.allow()) return NSTerminateCancel;
    if ([self.previous respondsToSelector:_cmd]) return [self.previous applicationShouldTerminate:app];
    return NSTerminateNow;
}
@end
void PacerInstallQuit(int (*allow)(void)) {
    static PacerQuitDelegate *guard;
    if (!guard) { guard=[PacerQuitDelegate new];guard.allow=allow; guard.previous=NSApp.delegate; NSApp.delegate=guard; }
}
NSAlert *PacerQuitAlert(void) {
    NSAlert *a = [NSAlert new]; a.messageText = @"退出 Codex Pacer？";
    a.informativeText = @"尚有未完成任务。退出将暂停调度，不会撤回已提交的消息。持久模式下，已保存的任务将在下次打开时重新核对；临时演示数据不保留。";
    [a addButtonWithTitle:@"继续运行"]; [a addButtonWithTitle:@"退出"];
    return a;
}
int PacerConfirmQuit(void) {
    return [PacerQuitAlert() runModal] == NSAlertSecondButtonReturn;
}
