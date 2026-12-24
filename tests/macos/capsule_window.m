// Exercise the production panel and NSWindow responder chain. Events remain
// inside this process. The host window contains no user data.
#import <assert.h>
#import "../../desktop/native/capsule.m"

@interface ObservedPanel : NSWindow
@property NSUInteger stackingChanges;
@end
@implementation ObservedPanel
- (void)setLevel:(NSWindowLevel)level {
    self.stackingChanges++;
    [super setLevel:level];
}
- (void)orderWindow:(NSWindowOrderingMode)place relativeTo:(NSInteger)other {
    self.stackingChanges++;
    [super orderWindow:place relativeTo:other];
}
@end

static int lastAction = -1;
static void action(int value) {
    lastAction = value;
    if (value == 0 || value == 1) PacerPresentMain();
    if (value == 6) PacerCollapse();
}
static NSEvent *mouse(NSEventType type, NSPoint screen) {
    return [NSEvent mouseEventWithType:type location:[panel convertPointFromScreen:screen]
        modifierFlags:0 timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:panel.windowNumber
        context:nil eventNumber:0 clickCount:1 pressure:1];
}
static NSPoint center(NSView *view) {
    NSPoint point = NSMakePoint(NSMidX(view.frame), NSMidY(view.frame));
    assert([panel.contentView hitTest:point] == view);
    return [panel convertPointToScreen:point];
}
static void drag(NSView *view, NSPoint target) {
    NSPoint down = center(view);
    CGFloat dx = target.x - NSMinX(panel.frame), dy = target.y - NSMinY(panel.frame);
    [panel sendEvent:mouse(NSEventTypeLeftMouseDown, down)];
    assert(dragging);
    [panel sendEvent:mouse(NSEventTypeLeftMouseDragged, NSMakePoint(down.x+dx/2,down.y+dy/2))];
    NSRect midway = panel.frame;
    render();
    assert(NSEqualRects(midway,panel.frame));
    // Exercise both a coalesced final movement and releasing a stationary
    // pointer after the full movement was already delivered.
    if (view == knob) {
        [panel sendEvent:mouse(NSEventTypeLeftMouseDragged, NSMakePoint(down.x+dx,down.y+dy))];
        render();
    }
    NSRect beforeRelease = panel.frame;
    [panel sendEvent:mouse(NSEventTypeLeftMouseUp, NSMakePoint(down.x+dx,down.y+dy))];
    assert(!dragging && lastAction == 9);
    if (view == knob && NSContainsRect(NSScreen.mainScreen.visibleFrame,beforeRelease))
        assert(NSEqualRects(beforeRelease, panel.frame));
}
static void click(NSButton *button) {
    NSPoint point = center(button);
    NSEvent *down = mouse(NSEventTypeLeftMouseDown, point);
    assert([button acceptsFirstMouse:down]);
    // NSButton tracks the release in its own nested event loop.
    [NSApp postEvent:mouse(NSEventTypeLeftMouseUp,point) atStart:YES];
    [panel sendEvent:down];
}
static void waitIdleMorph(void) {
    NSDate *deadline=[NSDate dateWithTimeIntervalSinceNow:1.5];
    while(idleMorphing && deadline.timeIntervalSinceNow>0)
        [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.015]];
    assert(!idleMorphing && !idleMorphTimer);
}
static void checkDock(NSWindow *host) {
    assert(panel.visible);
    NSRect want = docked(host.frame, panel.frame.size, anchor);
    assert(NSEqualRects(want, panel.frame));
}
// Only use the test process's windows. Simulate a new WindowServer sample
// with the actual, unchanged host frame and a specified front-to-back order.
static void sampleOrder(NSWindow *host, NSArray<NSWindow *> *windows) {
    NSMutableArray *rows = [NSMutableArray array];
    for (NSWindow *w in windows) {
        [rows addObject:@{(id)kCGWindowNumber:@(w.windowNumber), (id)kCGWindowLayer:@(w.level)}];
    }
    targetWindowNumber = host.windowNumber;
    targetNeedsOrdering = needsHostOrder(rows, targetWindowNumber, panel.windowNumber);
    trackFrame(host.frame);
}
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSRect visible = NSScreen.mainScreen.visibleFrame;
        NSRect base = NSInsetRect(visible, 85, 85);
        NSWindow *host = [[NSWindow alloc] initWithContentRect:base
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        [host orderFrontRegardless];
        ObservedPanel *shell = [[ObservedPanel alloc] initWithContentRect:NSMakeRect(0,0,610,680)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        PacerStartCapsule((__bridge void *)shell,1,0,0,action);
        data = (PacerGauge){1,0,0,0,80,90,10,20,30,40};
        top = NO;
        targetWindowNumber = host.windowNumber;
        trackFrame(host.frame);
        assert(anchor.edge == 1 && anchor.ratio == .5);
        assert(!panel.hidesOnDeactivate);
        assert(panel.level == host.level && panel.level == NSNormalWindowLevel);
        checkDock(host);
        NSInteger number = panel.windowNumber;
        NSRect start = panel.frame;
        drag(knob, NSOffsetRect(start,0,14).origin);
        assert(anchor.edge == 1 && NSMaxY(panel.frame) == NSMaxY(start)+14);
        drag(knob, start.origin);
        click(plus);
        assert(lastAction == 1 && expanded && !editor.hidden);
        assert(panel == shell && panel.windowNumber == number && editor.window == panel);
        assert(NSWidth(panel.frame) == NSWidth(start) && NSHeight(panel.frame) > NSHeight(start));
        assert(NSMaxY(panel.frame) == NSMaxY(start) && NSMinX(panel.frame) == NSMinX(start));
        assert(NSMaxY(editor.frame) == NSMinY(summary.frame));
        // A downward-expanding editor is anchored at the TOP of its full
        // frame. Its origin must survive mouse-up and the next quota render.
        NSRect lifted = NSOffsetRect(panel.frame, 12, 38);
        assert(NSContainsRect(visible, lifted));
        drag(knob, lifted.origin);
        assert(expanded && anchor.edge && !(PacerCapsulePrefs() & 64) && NSEqualRects(lifted, panel.frame));
        render();
        assert(NSEqualRects(lifted, panel.frame));
        [host setFrame:NSOffsetRect(base, 21, -9) display:YES];
        trackFrame(host.frame);
        assert(!(PacerCapsulePrefs()&64) && NSEqualRects(NSOffsetRect(lifted,21,-9),panel.frame));
        [host setFrame:base display:YES];
        trackFrame(host.frame);
        assert(NSEqualRects(lifted,panel.frame));
        click(foldButton);
        assert(NSMaxY(panel.frame) == NSMaxY(lifted));
        drag(knob, start.origin);
        assert(anchor.edge == 1 && NSEqualRects(start, panel.frame));
        click(plus);
        // Focus moves away from the docked editor. The original shell must
        // follow the synthetic host without requesting a collapse or focus.
        lastAction = -1;
        [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidResignActiveNotification object:NSApp];
        NSWindow *cover = [[NSWindow alloc] initWithContentRect:panel.frame
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        [cover orderFrontRegardless];
        applicationActivated(@"fixture.other");
        assert(lastAction == -1 && expanded && !editor.hidden && panel.visible);
        assert(panel.level == cover.level && panel.orderedIndex > cover.orderedIndex);
        NSRect expandedFrame = panel.frame;
        [host setFrame:NSOffsetRect(base, 24, 0) display:YES];
        trackFrame(host.frame);
        assert(panel.visible && expanded && panel.windowNumber == number);
        assert(NSMinX(panel.frame) == NSMinX(expandedFrame) + 24);
        [host setFrame:base display:YES];
        trackFrame(host.frame);
        assert(panel.orderedIndex > cover.orderedIndex);
        [cover orderOut:nil];
        [host orderFrontRegardless];
        assert(panel.orderedIndex > host.orderedIndex);
        __block NSUInteger collapseFrames = 0;
        __block CGFloat previousHeight = NSHeight(panel.frame);
        id monitor = [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidResizeNotification
            object:panel queue:nil usingBlock:^(NSNotification *note) {
                (void)note;
                if (!transitioning || expanded) return;
                assert(panel.visible && panel.windowNumber == number && !editor.hidden && !editorClip.hidden);
                assert(panel.orderedIndex < host.orderedIndex && panel.level == host.level + 1);
                assert(NSHeight(panel.frame) <= previousHeight);
                previousHeight = NSHeight(panel.frame);
                collapseFrames++;
            }];
        applicationActivated(@"com.openai.codex");
        NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:2];
        while (expanded && deadline.timeIntervalSinceNow > 0)
            [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
        [NSNotificationCenter.defaultCenter removeObserver:monitor];
        assert(collapseFrames > 0);
        assert(lastAction == 6);
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        lastAction = -1;
        assert(panel.level == host.level + 1);
        NSUInteger changes = shell.stackingChanges;
        for (int i = 0; i < 3; i++) {
            [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidResignActiveNotification object:NSApp];
            [host orderFrontRegardless];
            // The host can move forward before the notification is delivered.
            assert(panel.orderedIndex < host.orderedIndex);
            applicationActivated(@"com.openai.codex");
            trackFrame(host.frame);
            assert(shell.stackingChanges == changes && !expanded && lastAction == -1);
            assert(panel.visible && panel.windowNumber == number && NSEqualRects(start,panel.frame));
        }
        [cover orderFrontRegardless];
        applicationActivated(@"fixture.other");
        assert(panel.level == cover.level && panel.orderedIndex > cover.orderedIndex);
        // Show Desktop may restore the workspace in front of the bar, with
        // Finder still active. No host resize or reactivation follows.
        [host orderFrontRegardless];
        [cover orderFrontRegardless];
        assert(host.orderedIndex < panel.orderedIndex);
        sampleOrder(host, @[cover, host, panel]);
        assert(cover.orderedIndex < panel.orderedIndex && panel.orderedIndex < host.orderedIndex);
        changes = shell.stackingChanges;
        sampleOrder(host, @[cover, panel, host]);
        assert(shell.stackingChanges == changes);
        // A non-overlapping Finder window must not hide the bar either.
        [cover setFrame:NSMakeRect(NSMinX(base),NSMinY(base),90,70) display:YES];
        assert(!NSIntersectsRect(cover.frame, panel.frame));
        [panel orderOut:nil];
        sampleOrder(host, @[cover, host]);
        assert(panel.visible && panel.orderedIndex < host.orderedIndex && cover.orderedIndex < panel.orderedIndex);
        assert(!expanded && NSEqualRects(panel.frame,start));
        // Restore both windows after a sample with no visible workspace.
        fixtureMode = NO;
        [host orderOut:nil];
        trackFrame(NSZeroRect);
        assert(!panel.visible);
        [host orderWindow:NSWindowBelow relativeTo:cover.windowNumber];
        sampleOrder(host, @[cover, host]);
        assert(panel.visible && panel.orderedIndex < host.orderedIndex && cover.orderedIndex < panel.orderedIndex);
        fixtureMode = YES;
        [cover orderOut:nil];
        applicationActivated(@"com.openai.codex");
        assert(panel.level == host.level + 1 && !expanded && lastAction == -1);
        checkDock(host);
        // Supply geometry directly to the production visibility path. Do not
        // query real windows. A hidden host must not leave a floating bar.
        fixtureMode = NO;
        trackFrame(NSZeroRect);
        assert(!panel.visible);
        trackFrame(host.frame);
        checkDock(host);
        hidden = YES;
        renderCurrent();
        assert(!panel.visible);
        sampleOrder(host, @[host]);
        assert(!panel.visible);
        hidden = NO;
        fixtureMode = YES;
        renderCurrent();
        checkDock(host);
        NSPoint text = center(summary);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown,text)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp,text)];
        assert(lastAction == 0 && anchor.edge == 1 && expanded);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown,text)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp,text)];
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        click(foldButton);
        assert(expanded);
        [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidBecomeActiveNotification object:NSApp];
        click(foldButton);
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        assert(panel.level == host.level + 1);
        changes = shell.stackingChanges;
        [NSNotificationCenter.defaultCenter postNotificationName:NSApplicationDidResignActiveNotification object:NSApp];
        [host orderFrontRegardless];
        assert(panel.orderedIndex < host.orderedIndex);
        applicationActivated(@"com.openai.codex");
        assert(shell.stackingChanges == changes && NSEqualRects(start,panel.frame));
        applicationActivated(@"fixture.other");
        // Detailed mode: bar center alignment + clicking reset detail line toggles expand/collapse
        PacerCapsuleSet(2 | 8);
        assert(panel.level == NSNormalWindowLevel);
        assert(!detail.hidden && fabs(NSMidX(summary.frame) - NSMidX(detail.frame)) < 0.01);
        NSPoint detailPt = [panel convertPointToScreen:NSMakePoint(NSMidX(detail.frame), NSMidY(detail.frame))];
        assert([panel.contentView hitTest:NSMakePoint(NSMidX(detail.frame), NSMidY(detail.frame))] == cardView);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown, detailPt)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp, detailPt)];
        assert(expanded);
        NSPoint detailExpandedPt = [panel convertPointToScreen:NSMakePoint(NSMidX(detail.frame), NSMidY(detail.frame))];
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown, detailExpandedPt)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp, detailExpandedPt)];
        assert(!expanded);
        PacerCapsuleSet(1 | 8);
        // All 6 themes (including peeking sage-cat topPad & customWidth width expand/collapse)
        customWidth = 500;
        for (int th = 0; th < 6; th++) {
            PacerCapsuleSetTheme(th);
            click(plus);
            assert(expanded && NSWidth(panel.frame) == 500 && !editor.hidden);
            assert(fabs(NSWidth(editor.frame) - (500 - (th == 3 ? 3.0 : 2.0))) < 0.01);
            click(foldButton);
            assert(!expanded && editor.hidden && NSWidth(panel.frame) == 416);
        }
        customWidth = 0;
        PacerCapsuleSetTheme(0);
        // A top-cap theme and a resizable detailed editor use different
        // collapsed and expanded heights and widths.
        PacerCapsuleSet(2);
        PacerCapsuleSetTheme(2);
        customWidth = 520;
        customEditorHeight = 360;
        NSRect capBar = panel.frame;
        click(plus);
        NSRect capDrop = NSOffsetRect(panel.frame, -15, 12);
        drag(knob, capDrop.origin);
        assert(expanded && anchor.edge == 1 && NSEqualRects(capDrop,panel.frame));
        render();
        assert(NSEqualRects(capDrop,panel.frame));
        click(foldButton);
        assert(NSEqualRects(panel.frame,NSOffsetRect(capBar,-15,12)));
        click(foldButton);
        assert(NSEqualRects(panel.frame,capDrop));
        click(foldButton);
        customWidth = customEditorHeight = 0;
        PacerCapsuleSetTheme(0);
        PacerCapsuleSet(1);
        drag(knob, NSMakePoint(NSMinX(visible)-40,NSMaxY(visible)+20));
        assert(NSContainsRect(visible,panel.frame) && NSMinX(panel.frame)==NSMinX(visible) &&
               NSMaxY(panel.frame)==NSMaxY(visible));
        NSInteger edges[]={1,3};
        for (int idx=0;idx<2;idx++) {
            NSInteger edge=edges[idx];
            NSRect dest = docked(host.frame, panel.frame.size, (PacerAnchor){edge,.32,0});
            CGFloat dy = edge==1 ? -8 : 8;
            drag(edge==1 ? knob : summary, NSOffsetRect(dest,0,dy).origin);
            assert(anchor.edge == edge && fabs(anchor.ratio-.32)<.01 && anchor.offsetY == 0);
            assert(NSEqualRects(panel.frame,dest));
            checkDock(host);
            CGFloat ratio = anchor.ratio;
            NSRect dock = panel.frame;
            click(plus);
            assert(expanded && expandedUp == (edge==3) && panel.windowNumber == number && NSContainsRect(visible,panel.frame));
            click(foldButton);
            assert(NSEqualRects(dock,panel.frame) && !expanded);
            click(foldButton);
            assert(expanded && lastAction == 0 && !plus.hidden);
            [host setFrame:NSOffsetRect(NSInsetRect(base,edge*4,edge*5),edge*6,-edge*4) display:YES];
            trackFrame(host.frame);
            click(foldButton);
            assert(!expanded && !plus.hidden && anchor.ratio==ratio);
            checkDock(host);
        }
        // Outside bottom edge (-8pt outside) must NOT magnetically snap inside; a far drop remains followed.
        NSRect bottomDest = docked(host.frame, panel.frame.size, (PacerAnchor){3,.5,0});
        drag(summary, NSOffsetRect(bottomDest, 0, -8).origin);
        assert(anchor.edge == 3 && fabs(anchor.offsetY + 8) < 0.5 && NSEqualRects(panel.frame, NSOffsetRect(bottomDest, 0, -8)));
        NSRect topDest = docked(host.frame, panel.frame.size, (PacerAnchor){1,.5,0});
        drag(knob, NSOffsetRect(topDest, 0, -26).origin);
        assert(anchor.edge && !(PacerCapsulePrefs()&64) && NSEqualRects(panel.frame,NSOffsetRect(topDest,0,-26)));
        drag(knob, NSOffsetRect(topDest, 0, -10).origin);
        assert(anchor.edge == 1 && anchor.offsetY == 0 && NSEqualRects(panel.frame, topDest));
        // With no host geometry, moving a still-followed capsule must keep
        // the flag and the actual drop, then rebase at the next host sample.
        PacerCapsuleSet(PacerCapsulePrefs() | 8); // keep float visible when host is hidden
        trackFrame(NSZeroRect);
        // AppKit may quantize native window origins to whole points. An odd
        // visible-screen height creates a half-point midpoint, so select an
        // integral fixture drop before asserting exact post-drag geometry.
        NSPoint missingHostDrop=NSMakePoint(round(NSMinX(visible)+140),round(NSMidY(visible)));
        drag(knob,missingHostDrop);
        assert(!(PacerCapsulePrefs()&64)&&pendingDockRebase&&NSEqualPoints(panel.frame.origin,missingHostDrop));
        assert([capsulePreferences()[@"pendingDockRebase"] boolValue]);
        trackFrame(host.frame);
        assert(!pendingDockRebase&&!(PacerCapsulePrefs()&64)&&NSEqualPoints(panel.frame.origin,missingHostDrop));
        NSRect priorHost=host.frame;
        [host setFrame:NSOffsetRect(priorHost,14,11) display:YES];trackFrame(host.frame);
        assert(NSEqualPoints(panel.frame.origin,NSMakePoint(missingHostDrop.x+14,missingHostDrop.y+11)));
        [host setFrame:priorHost display:YES];trackFrame(host.frame);
        PacerCapsuleSet(PacerCapsulePrefs() & ~8);
        assert(!(PacerCapsulePrefs()&64)&&NSEqualPoints(panel.frame.origin,missingHostDrop));
        [followItem.target menu:followItem];
        assert(!anchor.edge && (PacerCapsulePrefs()&64));
        // A fixed capsule remains fixed even when dragged near an edge;
        // it must not magnetically snap or re-enable following by itself.
        NSRect fixedNear=NSOffsetRect(topDest,0,-10);
        drag(knob,fixedNear.origin);
        assert(!anchor.edge&&(PacerCapsulePrefs()&64)&&NSEqualRects(panel.frame,fixedNear));
        // Upper half relative to host -> expands downward; lower half -> expands upward
        NSPoint upperMid = NSMakePoint(round(NSMidX(base)-180),round(NSMidY(base)+120));
        drag(summary, upperMid);
        assert(!anchor.edge && NSEqualPoints(panel.frame.origin,upperMid));
        lastAction = -1;
        applicationActivated(@"com.apple.finder");
        [host orderFrontRegardless];
        sampleOrder(host, @[host, panel]);
        assert(panel.visible && panel.level == host.level && panel.orderedIndex < host.orderedIndex);
        assert(NSEqualPoints(panel.frame.origin,upperMid) && lastAction == -1);
        click(plus);
        assert(expanded && !expandedUp && NSMaxY(panel.frame)==upperMid.y+40);
        click(foldButton);
        assert(!expanded && NSEqualPoints(panel.frame.origin,upperMid));
        NSPoint lowerMid = NSMakePoint(round(NSMidX(base)-180),round(NSMidY(base)-120));
        drag(summary, lowerMid);
        assert(!anchor.edge && NSEqualPoints(panel.frame.origin,lowerMid));
        click(plus);
        assert(expanded && expandedUp && NSMinY(panel.frame)==lowerMid.y);
        // Dragging while expanded upward preserves bottom anchor on collapse
        NSPoint movedUpOrigin = NSMakePoint(lowerMid.x + 24, lowerMid.y - 18);
        drag(knob, movedUpOrigin);
        assert(expanded && expandedUp);
        click(foldButton);
        assert(!expanded && NSEqualPoints(panel.frame.origin, movedUpOrigin));
        [host setFrame:base display:YES];
        trackFrame(host.frame);
        assert(NSEqualPoints(panel.frame.origin,movedUpOrigin));
        NSRect fixedBeforeFollow=panel.frame;
        [followItem.target menu:followItem];
        assert(anchor.edge && !(PacerCapsulePrefs()&64) && NSEqualRects(panel.frame,fixedBeforeFollow));
        checkDock(host);
        click(foldButton);
        assert(expanded);
        click(foldButton);
        assert(!expanded);
        checkDock(host);
        // Detaching an open panel after the host moves must keep its actual
        // screen coordinates, not restore the frame captured on expansion.
        click(foldButton);
        assert(expanded);
        [host setFrame:NSOffsetRect(base, 36, -12) display:YES];
        trackFrame(host.frame);
        NSRect beforeDetach = panel.frame;
        PacerCapsuleSet(PacerCapsulePrefs() | 64);
        assert(!anchor.edge && NSEqualRects(beforeDetach, panel.frame));
        [host setFrame:base display:YES];
        trackFrame(host.frame);
        render();
        assert(NSEqualRects(beforeDetach, panel.frame));
        click(foldButton);
        NSRect beforeFollow=panel.frame;
        PacerCapsuleSet(PacerCapsulePrefs() & ~64);
        assert(anchor.edge && NSEqualRects(panel.frame,beforeFollow));
        checkDock(host);
        trackFrame(NSScreen.mainScreen.frame);
        assert(NSContainsRect(visible,panel.frame));
        // Exercise a real AppKit resize animation without a live idle timer,
        // mouse movement or touching another process. The window number and
        // focus stay unchanged while the same shell changes presentation.
        testing=YES;
        PacerCapsuleSet(PacerCapsulePrefs() | 128);
        testing=NO;
        NSRect fullFrame=panel.frame;
        __block NSUInteger idleFrames=0;
        id idleMonitor=[NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidResizeNotification
            object:panel queue:nil usingBlock:^(NSNotification *n){(void)n;if(idleMorphing)idleFrames++;}];
        [NSNotificationCenter.defaultCenter postNotificationName:NSMenuDidBeginTrackingNotification object:capsuleMenu];
        assert(!idleEligible());
        idleTick(idleEligible(),NO,NO);
        assert(!idleMinimized);
        [NSNotificationCenter.defaultCenter postNotificationName:NSMenuDidEndTrackingNotification object:capsuleMenu];
        assert(idleEligible());
        idleTick(YES,NO,NO);
        assert(idleMorphing&&NSEqualRects(panel.frame,fullFrame));
        waitIdleMorph();
        assert(idleMinimized&&panel.windowNumber==number&&NSWidth(panel.frame)==idleDiameter&&miniView.visibleRect.size.width==idleDiameter);
        assert(!miniView.hidden&&summary.hidden);
        idleTick(YES,YES,NO);
        waitIdleMorph();
        assert(!idleMinimized&&NSEqualRects(fullFrame,panel.frame)&&panel.windowNumber==number&&!summary.hidden&&miniView.hidden&&idleFrames>1);
        [NSNotificationCenter.defaultCenter removeObserver:idleMonitor];
        // Restore the mini bar and drag it; moving alone cannot change the
        // selected follow preference, even after a rapid leave/enter cycle.
        NSRect afterHover=NSOffsetRect(panel.frame,40,-35);
        drag(knob,afterHover.origin);
        assert(!(PacerCapsulePrefs()&64)&&NSEqualRects(panel.frame,afterHover));
        idleTick(YES,NO,NO); waitIdleMorph(); assert(idleMinimized && !(PacerCapsulePrefs()&64));
        idleTick(YES,YES,NO); waitIdleMorph(); assert(!idleMinimized && NSEqualRects(panel.frame,afterHover));
        PacerCapsuleSet(PacerCapsulePrefs() | 64);
        idleTick(YES,NO,NO); waitIdleMorph(); assert(idleMinimized && (PacerCapsulePrefs()&64));
        idleTick(YES,YES,NO);waitIdleMorph();assert(!idleMinimized);
        drag(knob,NSOffsetRect(afterHover,20,-15).origin);
        assert((PacerCapsulePrefs()&64)&&NSEqualRects(panel.frame,NSOffsetRect(afterHover,20,-15)));
        PacerCapsuleSet(PacerCapsulePrefs() & ~(128|64));
        sessionActive=NO;
        render();
        assert(!panel.visible);
        sessionActive=YES;
        render();
        assert(panel.visible);
        [panel orderOut:nil];
        [host orderOut:nil];
        puts("AppKit windows OK: desktop restore, focus, stacking, drag release, screen edges, top/bottom dock, detached up/down expand, collapse and restore.");
    }
    return 0;
}
