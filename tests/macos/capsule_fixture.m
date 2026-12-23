#import <AppKit/AppKit.h>
#import <assert.h>
// Unit fixture compiles the actual AppKit window and invokes its own controls.
#import "../../desktop/native/capsule.m"
static int opened=-1;static void action(int n){opened=n;}
int main(void){@autoreleasepool{[NSApplication sharedApplication];
 NSWindow *shell = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        PacerStartCapsule((__bridge void *)shell,1,0,1,action);assert(!panel.visible);assert([summary.title isEqual:@"暂不可用"]);
 data=(PacerGauge){1,3,1,1,14,0,10,20,30,40};render();
 assert([summary.title containsString:@"14%"] && [summary.title containsString:@"0%"] && [summary.title containsString:@"需核对"]);assert(!panel.visible);
 PacerCapsuleSet(2|4);assert([summary.title containsString:@"86%"]&&[summary.title containsString:@"100%"]&&!detail.hidden);
 [plus performClick:nil];assert(opened==1);[summary performClick:nil];assert(opened==0);
 PacerCapsuleSet(0);assert(plus.hidden&&detail.hidden);data.five=-1;render();assert([summary.title containsString:@"未知"]);
 NSDictionary *(^row)(CGFloat,CGFloat)=^NSDictionary *(CGFloat w,CGFloat h) {
   return @{(id)kCGWindowOwnerPID:@42,(id)kCGWindowLayer:@0,
            (id)kCGWindowBounds:CFBridgingRelease(CGRectCreateDictionaryRepresentation(CGRectMake(0,0,w,h)))};
 };
 assert(NSIsEmptyRect(workspaceFrame(@[row(332,232)],42)));
 assert(NSWidth(workspaceFrame(@[row(332,232),row(900,600),row(1100,800)],42))==900);
 assert(NSIsEmptyRect(workspaceFrame(@[row(900,600)],43)));
 assert(NSWidth(workspaceFrame(@[row(634,692),row(1620,836)],42))==1620);
 assert(NSWidth(workspaceFrame(@[row(692,512),row(1620,836)],42))==1620);
 NSRect host=NSMakeRect(100,200,900,600);
 NSInteger sides[]={1,3};
 for(int idx=0;idx<2;idx++){
  NSInteger side=sides[idx];
  NSRect box=docked(host,NSMakeSize(400,40),(PacerAnchor){side,.35});
  PacerAnchor snap=nearestEdge(host,box);assert(snap.edge==side&&fabs(snap.ratio-.35)<.003);
  NSRect moved=docked(NSOffsetRect(host,300,60),box.size,snap);
  assert(NSEqualRects(moved,NSOffsetRect(box,300,60)));
 }
 assert(nearestEdge(host,NSMakeRect(100,480,400,40)).edge==0);
 assert(nearestEdge(host,NSMakeRect(600,480,400,40)).edge==0);
 assert(nearestEdge(host,NSMakeRect(150,500,400,40)).edge==0);
 [foldButton performClick:nil];assert(opened==0&&!summary.hidden&&panel.frame.size.height==40);
 PacerCapsuleSet(65);assert(!anchor.edge);PacerCapsuleSet(1);assert(anchor.edge==1&&anchor.ratio==.5);
 // Isolated delivery; do not post a real workspace or lock event.
 NSNotificationCenter *fixture=[NSNotificationCenter new];observeWorkspace(fixture);
 [fixture postNotificationName:NSWorkspaceSessionDidResignActiveNotification object:nil];
 [fixture postNotificationName:NSWorkspaceScreensDidWakeNotification object:nil];assert(!sessionActive&&screensAwake);
 [fixture postNotificationName:NSWorkspaceSessionDidBecomeActiveNotification object:nil];assert(sessionActive);
 if(NSScreen.mainScreen){[panel setFrameOrigin:NSMakePoint(-100000,-100000)];constrain();assert(NSContainsRect((panel.screen?:NSScreen.mainScreen).visibleFrame,panel.frame));}
 data.ready=0;render();assert([summary.title isEqual:@"暂不可用"]&&!summary.toolTip&&!panel.visible);
 NSLog(@"AppKit capsule OK: three modes, percentage convention, attention, navigation, hidden unbound and privacy.");
}return 0;}
