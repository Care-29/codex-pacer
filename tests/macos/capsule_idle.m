// Synthetic clock and window geometry only. No user settings, system cursor
// motion, Codex account, real host windows, or network access.
#import <assert.h>
#import "../../desktop/native/capsule.m"
static int lastAction;
static void action(int n){lastAction=n;}
static void assertFrame(NSRect frame){
    if(!NSEqualRects(panel.frame,frame)) fprintf(stderr,"Expected %s got %s\n",NSStringFromRect(frame).UTF8String,NSStringFromRect(panel.frame).UTF8String);
    assert(NSEqualRects(panel.frame,frame));
}
static void testMini(void){
    assert(idleMinimized && miniView && !miniView.hidden && cardView.hidden && knob.hidden && summary.hidden && plus.hidden && detail.hidden && foldButton.hidden && mascotView.hidden);
    assert(!expanded && NSWidth(panel.frame)==idleDiameter && NSHeight(panel.frame)==idleDiameter);
    assert(NSEqualSizes(miniView.frame.size,NSMakeSize(idleDiameter,idleDiameter)));
    assert(NSEqualPoints(NSPointFromString(capsulePreferences()[@"topLeft"]),NSMakePoint(NSMinX(restingFrame),NSMaxY(restingFrame))));
    assert([miniView isAccessibilityElement]);
}
static NSData *renderRing(void){
    NSBitmapImageRep *image=[miniView bitmapImageRepForCachingDisplayInRect:miniView.bounds];
    [miniView cacheDisplayInRect:miniView.bounds toBitmapImageRep:image];
    return [image representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
}
static void blockedTick(CFTimeInterval now){idleTick(now,NO,NO,NO);idleTick(now+10,NO,NO,NO);assert(!idleMinimized);}
int main(void){@autoreleasepool{
    [NSApplication sharedApplication];
    NSWindow *shell=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    PacerStartCapsule((__bridge void *)shell,1,0,1,action);
    NSRect screen=NSScreen.mainScreen.visibleFrame;
    NSRect host=NSInsetRect(screen,100,100);
    data=(PacerGauge){.ready=1,.wait=3,.five=70,.week=40};
    trackFrame(host);renderCurrent();
    assert(!(PacerCapsulePrefs()&128)&&!idleMinimized&&miniView.hidden);
    // In test mode the real timer is not installed. The same production tick
    // consumes an explicit monotonic time and a verified pointer result.
    PacerCapsuleSet(PacerCapsulePrefs()|128);
    assert(idleMiniEnabled&&!idleTimer&&[capsulePreferences()[@"idleMini"] boolValue]);
    NSRect full=panel.frame;
    idleTick(100,YES,NO,NO);idleTick(102.999,YES,NO,NO);assert(!idleMinimized);
    idleTick(103,YES,YES,NO);assert(!idleMinimized);
    idleTick(104,YES,NO,NO);idleTick(107,YES,NO,NO);testMini();
    assertFrame(miniFrameForBar(full,screen));
    assert(miniFraction(data.five)==.7&&miniFraction(data.week)==.4&&[miniCount() isEqual:@"3"]);
    assert([[miniView accessibilityLabel] containsString:@"待发 3"]);
    NSData *old=renderRing();assert(old.length>100);
    data.five=0;data.week=100;data.wait=12;renderCurrent();testMini();
    assert(miniFraction(0)==0&&miniFraction(100)==1&&[miniCount() isEqual:@"12"]&&![[renderRing() copy] isEqual:old]);
    NSData *zero=renderRing();data.five=-1;renderCurrent();assert(miniFraction(data.five)<0&&![renderRing() isEqual:zero]);
    PacerCapsuleSet(PacerCapsulePrefs()|4);assert(miniFraction(100)==0&&miniFraction(-1)<0);
    data.stale=1;renderCurrent();assert(miniFraction(100)<0&&[miniCount() isEqual:@"–"]);
    data.stale=0;data.five=70;data.week=40;data.wait=3;renderCurrent();
    // Theme color changes must not move a minimized window or replace its data.
    NSString *snapshots=NSProcessInfo.processInfo.environment[@"PACER_IDLE_SCREENSHOTS"];
    NSRect ring=panel.frame;
    for(int th=0;th<6;th++){
        PacerCapsuleSetTheme(th);testMini();assertFrame(ring);
        NSData *image=renderRing();assert(image.length>100);
        if(snapshots.length) assert(([image writeToFile:[snapshots stringByAppendingPathComponent:[NSString stringWithFormat:@"ring-%d.png",th]] atomically:YES]));
    }
    PacerCapsuleSetTheme(0);
    // Host moves while minimized. The persisted full bar follows exactly.
    trackFrame(NSOffsetRect(host,30,20));assertFrame(NSOffsetRect(ring,30,20));
    NSRect followed=restingFrame;
    NSPoint center=NSMakePoint(NSMidX(panel.frame),NSMidY(panel.frame));
    assert(capsuleHoverAt(center,panel.windowNumber));
    assert(!capsuleHoverAt(center,panel.windowNumber+1)); // foreground cover
    idleTick(108,YES,YES,YES);assert(idleMinimized); // drag from another app
    idleTick(109,YES,YES,NO);assert(!idleMinimized&&miniView.hidden&&!summary.hidden&&!cardView.hidden);
    assertFrame(followed);
    // Same physical anchor after repeated ring -> full, settings off, and host detachment.
    idleTick(110,YES,NO,NO);idleTick(113,YES,NO,NO);testMini();
    PacerCapsuleSet(PacerCapsulePrefs()|64);assert(!anchor.edge&&idleMinimized);
    NSRect detached=panel.frame, detachedFull=restingFrame;
    trackFrame(host);assertFrame(detached);
    PacerCapsuleSet(PacerCapsulePrefs()&~128);assert(!idleMinimized&&!idleMiniEnabled&&miniView.hidden);assertFrame(detachedFull);
    PacerCapsuleSet(PacerCapsulePrefs()|128);idleTick(120,YES,NO,NO);idleTick(123,YES,NO,NO);testMini();
    [miniView accessibilityPerformPress];assert(!idleMinimized);assertFrame(detachedFull);
    // Expanded editor, active drag, live resize and hidden/sleep are ineligible.
    // Explicit synthetic time does not activate the user-facing window.
    dragging=YES;assert(!idleEligible());blockedTick(130);dragging=NO;
    liveResizing=YES;assert(!idleEligible());blockedTick(140);liveResizing=NO;
    expanded=YES;restingFrame=panel.frame;expandedUp=NO;renderCurrent();assert(!idleEligible());blockedTick(150);PacerCollapse();
    idleTick(160,YES,NO,NO);idleTick(163,YES,NO,NO);testMini();
    PacerCapsuleSet(PacerCapsulePrefs()|16);assert(!idleMinimized&&miniView.hidden&&!panel.visible);
    PacerCapsuleSet(PacerCapsulePrefs()&~16);
    idleTick(170,YES,NO,NO);idleTick(173,YES,NO,NO);testMini();
    fixtureMode=NO;trackFrame(NSZeroRect);assert(!idleMinimized&&!panel.visible);
    fixtureMode=YES;trackFrame(host);assert(!idleMinimized); // restore full, then wait again
    idleTick(180,YES,NO,NO);idleTick(183,YES,NO,NO);testMini();
    sessionActive=NO;renderCurrent();assert(!idleMinimized&&!panel.visible);
    sessionActive=YES;renderCurrent();assert(!idleMinimized);
    idleTick(190,YES,NO,NO);idleTick(193,YES,NO,NO);testMini();
    data.ready=0;renderCurrent();assert(!idleMinimized&&miniView.hidden&&!panel.visible);
    data.ready=1;renderCurrent();assert(!idleMinimized);
    // A bottom-attached ring uses the lower anchor. A host change and theme
    // switch still restore the full bar at the correct screen position.
    anchor=(PacerAnchor){3,.31,0,0};mode=1;renderCurrent();full=panel.frame;
    idleTick(200,YES,NO,NO);idleTick(203,YES,NO,NO);testMini();assert(idleMiniUp&&NSMinY(panel.frame)==NSMinY(full));
    NSRect bottomRing=panel.frame;PacerCapsuleSetTheme(2);assertFrame(bottomRing);
    PacerCapsuleSet(PacerCapsulePrefs()|64);assertFrame(bottomRing);
    PacerCapsuleSetTheme(0);assertFrame(bottomRing);
    detachedFull=restingFrame;idleTick(204,YES,YES,NO);assertFrame(detachedFull);
    // Pointer leaving immediately after hover starts a new three-second delay.
    idleTick(205,YES,NO,NO);idleTick(207.999,YES,NO,NO);assert(!idleMinimized);
    idleTick(208,YES,NO,NO);testMini();
    PacerCapsuleSet(PacerCapsulePrefs()&~128);assert(!idleMinimized&&!idleMiniEnabled);
    [panel orderOut:nil];
    puts("AppKit idle capsule OK: default off, synthetic 3s clock, dual rings/queue count, unknown vs zero, six themes, hover/cover, attach/detach, upward anchor, drag/editor hold, hide/host/screen/account visibility, disable and persisted full frame.");
}return 0;}
