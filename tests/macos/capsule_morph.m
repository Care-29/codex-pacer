// Production AppKit window/frame animator; synthetic host and input only.
// The controllable monotonic sample permits exact intermediate-frame checks
// without moving the system cursor or any of the user's own windows.
#import <assert.h>
#import "../../desktop/native/capsule.m"
static void action(int n){(void)n;}
static void nearFrame(NSRect expected) {
    if(!almostSameRect(panel.frame,expected,.01))fprintf(stderr,"Expected %s got %s\n",NSStringFromRect(expected).UTF8String,NSStringFromRect(panel.frame).UTF8String);
    assert(almostSameRect(panel.frame,expected,.01));
}
static void step(CGFloat fraction){assert(idleMorphTimer&&idleMorphing);advanceIdleMorph(idleMorphStart+idleMorphDuration*fraction);}
static void finish(void){assert(idleMorphTimer);advanceIdleMorph(idleMorphStart+idleMorphDuration+.001);assert(!idleMorphing&&!idleMorphTimer);}
static void capture(NSString *label){
    NSString *dir=NSProcessInfo.processInfo.environment[@"PACER_MORPH_SCREENSHOTS"];
    if(!dir.length)return;
    NSView *v=panel.contentView;
    NSBitmapImageRep *im=[v bitmapImageRepForCachingDisplayInRect:v.bounds];
    [v cacheDisplayInRect:v.bounds toBitmapImageRep:im];
    NSData *png=[im representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    assert(png.length>100&&[png writeToFile:[dir stringByAppendingPathComponent:label] atomically:YES]);
}
int main(void){@autoreleasepool{
    [NSApplication sharedApplication];
    // These are our own test windows. Never activate Pacer or Codex.
    NSWindow *shell=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    PacerStartCapsule((__bridge void *)shell,1,0,1,action);
    NSRect screen=NSScreen.mainScreen.visibleFrame, host=NSInsetRect(screen,100,100);
    data=(PacerGauge){.ready=1,.five=74,.week=43,.wait=5};
    trackFrame(host);renderCurrent();
    PacerCapsuleSet(1|128); // no real pointer timer in test mode
    [panel orderFrontRegardless];
    testing=NO;
    assert(panel.visible&&!idleTimer&&idleEligible());
    NSInteger number=panel.windowNumber;
    BOOL canAnimate=!NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    for(NSInteger edge=1;edge<=3;edge+=2){
        for(int th=0;th<6;th++){
            anchor=(PacerAnchor){edge,.27,0,0};
            PacerCapsuleSet((th%3)|128); PacerCapsuleSetTheme(th); renderCurrent();
            NSRect bar=panel.frame;
            BOOL up=edge==3;
            if(th==0&&edge==1)capture(@"00-full.png");
            idleTick(YES,NO,NO);
            if(!canAnimate){assert(!idleMorphing&&idleMinimized);idleTick(YES,YES,NO);assert(!idleMorphing&&!idleMinimized);nearFrame(bar);continue;}
            assert(idleMinimized&&idleMorphing&&idleMorphTimer&&fabs(idleMorphDuration-idleMorphSeconds)<.001);
            nearFrame(bar);
            NSRect ring=idleToFrame;
            step(.45); NSRect mid=panel.frame; CGFloat blend=idleBlend;
            assert(NSWidth(mid)>idleDiameter&&NSWidth(mid)<NSWidth(bar));
            assert(blend>0&&blend<1&&summary.alphaValue>0&&summary.alphaValue<1&&miniView.alphaValue>0&&miniView.alphaValue<1);
            assert(mascotView.alphaValue==0&&knob.alphaValue==0);
            assert(!cardView.hidden&&cardView.layer.cornerRadius>0);
            assert(fabs(NSMinX(mid)-NSMinX(bar))<1);
            assert(fabs((up?NSMinY(mid):NSMaxY(mid))-(up?NSMinY(bar):NSMaxY(bar)))<1);
            if(th==0&&edge==1)capture(@"01-mid.png");
            // Rapid reverse starts at the exact visible frame and alpha, not
            // at either end. A second reversal cannot resurrect an old timer.
            NSTimer *old=idleMorphTimer;
            idleTick(YES,YES,NO); assert(!idleMinimized&&idleMorphing&&idleMorphTimer!=old);
            nearFrame(mid); assert(idleFromBlend==blend&&NSEqualRects(idleFromFrame,mid));
            step(.4); mid=panel.frame; blend=idleBlend; old=idleMorphTimer;
            idleTick(YES,NO,NO); assert(idleMinimized&&idleMorphTimer!=old);
            nearFrame(mid); assert(idleFromBlend==blend&&NSEqualRects(idleFromFrame,mid));
            // Both attachment switch directions remain in place midway; the
            // canonical full frame, not a partially animated width, is saved.
            PacerCapsuleSet(PacerCapsulePrefs()|64);nearFrame(mid);assert(!anchor.edge);
            PacerCapsuleSet(PacerCapsulePrefs()&~64);nearFrame(mid);assert(anchor.edge);
            assert(NSEqualRects(restingFrame,bar));
            finish(); nearFrame(ring);assert(!miniView.hidden&&!cardView.hidden&&summary.hidden&&miniView.alphaValue==1);
            if(th==0&&edge==1)capture(@"02-ring.png");
            idleTick(YES,YES,NO);assert(idleMorphing);nearFrame(ring);
            step(.55);assert(idleBlend>0&&idleBlend<1);
            if(th==0&&edge==1)capture(@"03-opening.png");
            finish();nearFrame(bar);assert(!idleMinimized&&miniView.hidden&&summary.alphaValue==1&&panel.windowNumber==number);
        }
    }
    // Host translation partway through a transition preserves the animation's
    // progress/alpha and changes both endpoints by exactly its delta.
    anchor=(PacerAnchor){1,.28,0,0};PacerCapsuleSet(1|128);PacerCapsuleSetTheme(1);renderCurrent();
    NSRect bar=panel.frame;
    if(canAnimate){
        idleTick(YES,NO,NO); NSRect oldTo=idleToFrame;
        trackFrame(NSOffsetRect(host,21,-13));
        assert(idleMorphing&&almostSameRect(idleToFrame,NSOffsetRect(oldTo,21,-13),.01));
        finish();nearFrame(NSOffsetRect(oldTo,21,-13));
        idleTick(YES,YES,NO);finish();nearFrame(NSOffsetRect(bar,21,-13));
        // An explicit interaction completes the restoration before editor focus.
        idleTick(YES,NO,NO);step(.3);setIdleMinimized(NO,NO);
        assert(!idleMorphing&&!idleMorphTimer&&!idleMinimized);nearFrame(NSOffsetRect(bar,21,-13));
        // Visibility/account loss cancels pending visual frames instead of leaking
        // stale quota or replaying a completion when the account comes back.
        idleTick(YES,NO,NO);step(.4);data.ready=0;renderCurrent();
        assert(!idleMorphing&&!idleMorphTimer&&!idleMinimized&&miniView.hidden&&!panel.visible);
    }
    [panel orderOut:nil];
    puts("AppKit morph OK: 220ms eased native frames, continuous card/radius and overlapping alpha, reversible current frame, both anchor directions and all six themes, attachment during morph, host delta, visibility/interaction cancel, Reduce Motion path.");
}return 0;}
