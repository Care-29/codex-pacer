#import <AppKit/AppKit.h>
#import <assert.h>
extern uint32_t PacerHoldIdle(void);
extern void PacerReleaseIdle(uint32_t);
extern void PacerObserveClock(NSNotificationCenter *, NSNotificationCenter *, void (^)(void));
int main(void){ @autoreleasepool {
 NSNotificationCenter *w=[NSNotificationCenter new], *l=[NSNotificationCenter new];__block unsigned hits=0;
 PacerObserveClock(w,l,^{++hits;});
 [w postNotificationName:NSWorkspaceDidWakeNotification object:nil];
 [l postNotificationName:NSSystemTimeZoneDidChangeNotification object:nil];
 [l postNotificationName:NSSystemClockDidChangeNotification object:nil];assert(hits==3);
 uint32_t id=PacerHoldIdle();assert(id!=0);PacerReleaseIdle(id);
 NSLog(@"Power fixture OK: isolated wake/time zone/clock signals; native idle assertion acquired and released.");
}return 0;}
