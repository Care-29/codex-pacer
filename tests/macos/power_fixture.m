#import <AppKit/AppKit.h>
#import <assert.h>
extern uint32_t PacerHoldIdle(void);
extern void PacerReleaseIdle(uint32_t);
extern void PacerObserveClock(NSNotificationCenter *, NSNotificationCenter *, void (^)(void));
extern NSAlert *PacerQuitAlert(void);
extern void PacerInstallQuit(int (*allow)(void));
static int permit=0;static int gate(void){return permit;}
int main(void){ @autoreleasepool {
 NSNotificationCenter *w=[NSNotificationCenter new], *l=[NSNotificationCenter new];__block unsigned hits=0;
 PacerObserveClock(w,l,^{++hits;});
 [w postNotificationName:NSWorkspaceDidWakeNotification object:nil];
 [l postNotificationName:NSSystemTimeZoneDidChangeNotification object:nil];
 [l postNotificationName:NSSystemClockDidChangeNotification object:nil];assert(hits==3);
 uint32_t id=PacerHoldIdle();assert(id!=0);PacerReleaseIdle(id);
 [NSApplication sharedApplication];PacerInstallQuit(gate);
 assert([NSApp.delegate applicationShouldTerminate:NSApp]==NSTerminateCancel);permit=1;assert([NSApp.delegate applicationShouldTerminate:NSApp]==NSTerminateNow);
 NSAlert *alert=PacerQuitAlert();assert(alert.buttons.count==2);assert([alert.buttons[0].title isEqual:@"继续运行"]&&[alert.buttons[1].title isEqual:@"退出"]);
 NSLog(@"Power fixture OK: quit cancel/allow and safe default button; isolated wake/time zone/clock signals; native idle assertion acquired and released.");
}return 0;}
