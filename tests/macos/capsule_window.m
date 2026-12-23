// Exercise the production panel and NSWindow responder chain. Events remain
// inside this process. The host window contains no user data.
#import <assert.h>
#import "../../desktop/native/capsule.m"

static int lastAction = -1;
static void action(int value) { lastAction = value; }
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
        PacerStartCapsule(1,0,0,action);
        data = (PacerGauge){1,0,0,0,80,90,10,20,30,40};
        top = YES;
        trackFrame(host.frame);
        assert(anchor.edge == 1 && anchor.ratio == .5);
        checkDock(host);
        click(plus);
        assert(lastAction == 1);
        NSPoint text = center(summary);
        [panel sendEvent:mouse(NSEventTypeLeftMouseDown,text)];
        [panel sendEvent:mouse(NSEventTypeLeftMouseUp,text)];
        assert(lastAction == 0 && anchor.edge == 1);
        for (NSInteger edge=1;edge<=4;edge++) {
            NSRect dest = docked(host.frame, panel.frame.size, (PacerAnchor){edge,.32});
            // Release eight points inside the window, including the last
            // movement in mouseUp rather than the previous dragged event.
            CGFloat dx = edge==2 ? -8 : edge==4 ? 8 : 0;
            CGFloat dy = edge==1 ? -8 : edge==3 ? 8 : 0;
            drag(edge%2 ? knob : summary, NSOffsetRect(dest,dx,dy).origin);
            assert(anchor.edge == edge && fabs(anchor.ratio-.32)<.01);
            checkDock(host);
            CGFloat ratio = anchor.ratio;
            click(foldButton);
            assert(folded && plus.hidden && NSWidth(panel.frame)==52 && NSHeight(panel.frame)==26);
            checkDock(host);
            [host setFrame:NSOffsetRect(NSInsetRect(base,edge*4,edge*5),edge*6,-edge*4) display:YES];
            trackFrame(host.frame);
            checkDock(host);
            click(foldButton);
            assert(!folded && !plus.hidden && anchor.ratio==ratio);
            checkDock(host);
        }
        [followItem.target menu:followItem];
        assert(!anchor.edge);
        NSPoint middle = NSMakePoint(round(NSMidX(base)-180),round(NSMidY(base)));
        drag(summary, middle);
        assert(!anchor.edge && NSEqualPoints(panel.frame.origin,middle));
        [host setFrame:base display:YES];
        trackFrame(host.frame);
        assert(NSEqualPoints(panel.frame.origin,middle));
        [followItem.target menu:followItem];
        assert(anchor.edge==1 && anchor.ratio==.5);
        checkDock(host);
        click(foldButton);
        drag(knob,docked(host.frame,panel.frame.size,(PacerAnchor){2,.4}).origin);
        assert(folded && anchor.edge==2);
        click(foldButton);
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
        puts("AppKit windows OK: first click, move, resize, four edges, detach, fold, drag folded and restore.");
    }
    return 0;
}
