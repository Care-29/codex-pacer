// Exercise the production panel and NSWindow responder chain. Events remain
// inside this process. The host window contains no user data.
#import <assert.h>
#import "../../desktop/native/capsule.m"

static int lastAction = -1;
static void action(int value) {
    lastAction = value;
    if (value == 0 || value == 1) PacerPresentMain();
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
    [panel sendEvent:mouse(NSEventTypeLeftMouseUp, NSMakePoint(down.x+dx,down.y+dy))];
    assert(!dragging && lastAction == 9);
}
static void click(NSButton *button) {
    NSPoint point = center(button);
    NSEvent *down = mouse(NSEventTypeLeftMouseDown, point);
    assert([button acceptsFirstMouse:down]);
    // NSButton tracks the release in its own nested event loop.
    [NSApp postEvent:mouse(NSEventTypeLeftMouseUp,point) atStart:YES];
    [panel sendEvent:down];
}
static void checkDock(NSWindow *host) {
    assert(panel.visible);
    NSRect want = docked(host.frame, panel.frame.size, anchor);
    assert(NSEqualRects(want, panel.frame));
}
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSRect visible = NSScreen.mainScreen.visibleFrame;
        NSRect base = NSInsetRect(visible, 85, 85);
        NSWindow *host = [[NSWindow alloc] initWithContentRect:base
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        [host orderFrontRegardless];
        NSWindow *shell = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        PacerStartCapsule((__bridge void *)shell,1,0,0,action);
        data = (PacerGauge){1,0,0,0,80,90,10,20,30,40};
        top = YES;
        trackFrame(host.frame);
        assert(anchor.edge == 1 && anchor.ratio == .5);
        checkDock(host);
        NSInteger number = panel.windowNumber;
        NSRect start = panel.frame;
        click(plus);
        assert(lastAction == 1 && expanded && !editor.hidden);
        assert(panel == shell && panel.windowNumber == number && editor.window == panel);
        assert(NSWidth(panel.frame) == NSWidth(start) && NSHeight(panel.frame) > NSHeight(start));
        assert(NSMaxY(panel.frame) == NSMaxY(start) && NSMinX(panel.frame) == NSMinX(start));
        assert(NSMaxY(editor.frame) == NSMinY(summary.frame));
        click(foldButton);
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        NSPoint text = center(summary);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown,text)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp,text)];
        assert(lastAction == 0 && anchor.edge == 1 && expanded);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown,text)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp,text)];
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        click(foldButton);
        assert(expanded);
        click(foldButton);
        assert(!expanded && editor.hidden && NSEqualRects(start,panel.frame));
        // Detailed mode: bar center alignment + clicking reset detail line toggles expand/collapse
        PacerCapsuleSet(2 | 8);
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
        NSInteger edges[]={1,3};
        for (int idx=0;idx<2;idx++) {
            NSInteger edge=edges[idx];
            NSRect dest = docked(host.frame, panel.frame.size, (PacerAnchor){edge,.32});
            CGFloat dy = edge==1 ? -8 : 8;
            drag(edge==1 ? knob : summary, NSOffsetRect(dest,0,dy).origin);
            assert(anchor.edge == edge && fabs(anchor.ratio-.32)<.01);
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
        [followItem.target menu:followItem];
        assert(!anchor.edge);
        // Upper half relative to host -> expands downward; lower half -> expands upward
        NSPoint upperMid = NSMakePoint(round(NSMidX(base)-180),round(NSMidY(base)+120));
        drag(summary, upperMid);
        assert(!anchor.edge && NSEqualPoints(panel.frame.origin,upperMid));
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
        [followItem.target menu:followItem];
        assert(anchor.edge==1 && anchor.ratio==.5);
        checkDock(host);
        click(foldButton);
        assert(expanded);
        click(foldButton);
        assert(!expanded);
        checkDock(host);
        trackFrame(NSScreen.mainScreen.frame);
        assert(NSContainsRect(visible,panel.frame));
        sessionActive=NO;
        render();
        assert(!panel.visible);
        sessionActive=YES;
        render();
        assert(panel.visible);
        [panel orderOut:nil];
        [host orderOut:nil];
        puts("AppKit windows OK: first click, move, resize, top/bottom dock, detached up/down expand, collapse and restore.");
    }
    return 0;
}
