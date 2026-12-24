// Test real NSWindow geometry, but never show a window, read a host, or write
// preferences. All host frames and screen-edge cases are synthetic.
#import <assert.h>
#import "../../desktop/native/capsule.m"
static void action(int n) { (void)n; }
static void expectFrame(NSRect expected) {
    if (!NSEqualRects(panel.frame, expected)) {
        fprintf(stderr, "Expected %s, got %s\n", NSStringFromRect(expected).UTF8String,
            NSStringFromRect(panel.frame).UTF8String);
    }
    assert(NSEqualRects(panel.frame, expected));
}
static void expectAnchor(NSRect before, BOOL up) {
    assert(NSMinX(panel.frame) == NSMinX(before));
    assert(up ? NSMinY(panel.frame) == NSMinY(before) : NSMaxY(panel.frame) == NSMaxY(before));
}
static void expectPersistedBar(BOOL up) {
    NSDictionary *prefs = capsulePreferences();
    NSRect bar = expanded ? barAtDrop(panel.frame) : panel.frame;
    assert(NSEqualPoints(NSPointFromString(prefs[@"topLeft"]), NSMakePoint(NSMinX(bar), NSMaxY(bar))));
    PacerAnchor restored = anchorFromPreferences(prefs);
    assert(restored.edge == anchor.edge && restored.ratio == anchor.ratio &&
           restored.offsetX == anchor.offsetX && restored.offsetY == anchor.offsetY);
    if (anchor.edge) assert(NSEqualRects(docked(usableHost(targetFrame), bar.size, restored), bar));
    if (expanded) assert(up == expandedUp);
}
static void expandFixture(void) {
    assert(!expanded);
    restingFrame = panel.frame;
    expandedUp = shouldExpandUp(restingFrame, usableHost(targetFrame), panel.screen.visibleFrame);
    expanded = YES;
    renderCurrent();
}
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSWindow *shell = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        PacerStartCapsule((__bridge void *)shell,1,0,1,action);
        sessionActive = NO; // Layout only, never present/activate these fixtures.
        data = (PacerGauge){.ready=1,.five=80,.week=90};
        NSRect screen = NSScreen.mainScreen.visibleFrame;
        NSRect host = NSInsetRect(screen, 80, 80);
        assert(NSWidth(host) > 500 && NSHeight(host) > 440);
        customWidth = 500;
        customEditorHeight = 340;
        for (NSInteger edge=1; edge<=3; edge+=2) {
            BOOL up = edge == 3;
            // Start at an off-center horizontal attachment, then resize and
            // move its host while the panel is open.
            mode=1; themeId=0; hidden=NO; top=NO; used=NO;
            anchor=(PacerAnchor){edge,.26,0,0};
            trackFrame(host);
            renderCurrent();
            expandFixture();
            assert(expandedUp == up);
            NSRect movedHost=NSOffsetRect(host,31,up ? 18 : -18);
            trackFrame(movedHost);
            NSRect before = panel.frame;
            if (up) [followItem.target menu:followItem];
            else PacerCapsuleSet(PacerCapsulePrefs() | 64);
            assert(!anchor.edge);
            expectFrame(before);
            trackFrame(host);
            render();
            expectFrame(before);
            expectPersistedBar(up);
            // Reattach from the current actual EXPANDED frame (top or bottom),
            // including a moved host and custom width. Both switch directions
            // and both entry points must preserve every frame coordinate.
            for (int pass=0;pass<3;pass++) {
                if(pass%2) [followItem.target menu:followItem];
                else PacerCapsuleSet(PacerCapsulePrefs() & ~64);
                assert(anchor.edge && !(PacerCapsulePrefs()&64));
                expectFrame(before); expectPersistedBar(up);
                trackFrame(NSOffsetRect(host,13,up?8:-8));
                expectFrame(NSOffsetRect(before,13,up?8:-8));
                trackFrame(host);expectFrame(before);
                if(pass%2) [followItem.target menu:followItem];
                else PacerCapsuleSet(PacerCapsulePrefs() | 64);
                assert(!anchor.edge&&(PacerCapsulePrefs()&64));expectFrame(before);
            }
            // Non-geometry settings must preserve all four coordinates.
            for (int bit=4; bit<=16; bit*=2) {
                PacerCapsuleSet(PacerCapsulePrefs() ^ bit);
                expectFrame(before);
                PacerCapsuleSet(PacerCapsulePrefs() ^ bit);
                expectFrame(before);
            }
            PacerCapsuleSetLang(1); expectFrame(before);
            PacerCapsuleSetLang(0); expectFrame(before);
            // Mode size changes keep the visible bar's edge; switching themes
            // including the cat's collapsed top cap cannot move the open window.
            for (int m=0;m<3;m++) {
                PacerCapsuleSet((PacerCapsulePrefs() & ~3) | m);
                expectAnchor(before, up);
                NSRect after = panel.frame;
                for (int th=0;th<6;th++) {
                    PacerCapsuleSetTheme(th);
                    expectFrame(after);
                    expectPersistedBar(up);
                    renderCurrent(); expectFrame(after);
                }
            }
            NSRect bar=barAtDrop(panel.frame);
            PacerCollapse(); expectFrame(bar);
            expandFixture();
            PacerCollapse(); expectFrame(bar);
            // Reattachment from a folded freeform placement is also in-place.
            // Subsequent host movement must still be followed.
            NSRect beforeAttach=panel.frame;
            PacerCapsuleSet(PacerCapsulePrefs() & ~64);
            expectFrame(beforeAttach);
            assert(anchor.edge);
            expectFrame(docked(usableHost(targetFrame),panel.frame.size,anchor));
            expectPersistedBar(up);
            PacerCapsuleSet(PacerCapsulePrefs() | 64); expectFrame(beforeAttach);
            assert(!anchor.edge);
        }
        // With a narrow host an enlarging docked bar may protrude from the
        // host. Its origin must remain fixed rather than jump to the new ratio.
        mode=0; themeId=0; customWidth=0;
        NSRect narrow=NSMakeRect(NSMinX(screen)+120,NSMinY(screen)+120,420,500);
        anchor=(PacerAnchor){1,1,0,0};
        trackFrame(narrow); renderCurrent();
        NSRect small=panel.frame;
        PacerCapsuleSet(1);
        expectAnchor(small,NO); expectPersistedBar(NO);
        assert(anchor.edge==1 && anchor.offsetX>0);
        NSRect big=panel.frame;
        renderCurrent(); expectFrame(big);
        trackFrame(NSOffsetRect(narrow,27,-13));
        expectFrame(NSOffsetRect(big,27,-13));
        expandFixture();
        NSRect dockOpen=panel.frame;
        PacerCapsuleSetTheme(2); expectFrame(dockOpen); expectPersistedBar(NO);
        PacerCapsuleSet(2); expectAnchor(dockOpen,NO); expectPersistedBar(NO);
        NSRect detailed=panel.frame;
        PacerCapsuleSet(2|4|8); expectFrame(detailed);
        // Both detachment paths share this same frame and persisted position.
        [followItem.target menu:followItem]; expectFrame(detailed);
        expectPersistedBar(NO);
        PacerCollapse();
        // Detached resizing at the right edge moves only by the amount
        // required to fit, and shrinking again does not resurrect the old X.
        PacerCapsuleSetTheme(0); PacerCapsuleSet(64);
        NSRect edgeBar=NSMakeRect(NSMaxX(screen)-296,NSMaxY(screen)-52,296,40);
        [panel setFrame:edgeBar display:NO];
        PacerCapsuleSet(64|1);
        NSRect fitted=NSMakeRect(NSMaxX(screen)-416,NSMinY(edgeBar),416,40);
        expectFrame(fitted);
        PacerCapsuleSet(64); expectAnchor(fitted,NO); expectPersistedBar(NO);
        // A fixed window anywhere on the screen, including at edges outside
        // the host's bounds, must attach in place and subsequently follow deltas.
        PacerCapsuleSet(64|1); PacerCapsuleSetTheme(0); trackFrame(host);
        NSRect placements[]={
            NSMakeRect(NSMinX(screen),NSMidY(screen)+90,416,40),
            NSMakeRect(NSMaxX(screen)-416,NSMidY(screen)-90,416,40),
            NSMakeRect(NSMidX(screen)-190,NSMaxY(screen)-40,416,40),
            NSMakeRect(NSMidX(screen)-220,NSMinY(screen),416,40),
            NSMakeRect(NSMinX(screen)+37,NSMinY(screen)+83,416,40)
        };
        for(size_t i=0;i<sizeof(placements)/sizeof(placements[0]);i++) {
            // Native NSWindow origins can be quantized to whole points.
            // Avoid half-point fixture midpoints on odd-sized displays while
            // keeping exact actual-frame assertions and fractional math below.
            NSRect fixed=placements[i];fixed.origin=NSMakePoint(round(NSMinX(fixed)),round(NSMinY(fixed)));
            [panel setFrame:fixed display:NO];renderCurrent();expectFrame(fixed);
            for(int pass=0;pass<3;pass++) {
                PacerCapsuleSet(PacerCapsulePrefs()&~64);expectFrame(fixed);expectPersistedBar(NO);
                renderCurrent();expectFrame(fixed);
                NSPoint delta=NSMakePoint(NSMidX(fixed)>NSMidX(screen)?-13:13,NSMidY(fixed)>NSMidY(screen)?-11:11);
                trackFrame(NSOffsetRect(host,delta.x,delta.y));expectFrame(NSOffsetRect(fixed,delta.x,delta.y));
                trackFrame(host);expectFrame(fixed);
                PacerCapsuleSet(PacerCapsulePrefs()|64);expectFrame(fixed);assert(!anchor.edge);
            }
        }
        // Repeat on each actual display available to this fixture, with a
        // synthetic host kept on the original display. No real user window is read.
        NSUInteger displayCount=0;
        for(NSScreen *display in NSScreen.screens) {
            NSRect displayFrame=display.visibleFrame;
            if(NSWidth(displayFrame)<480||NSHeight(displayFrame)<140)continue;
            NSRect fixed=NSMakeRect(round(NSMinX(displayFrame)+23),round(NSMidY(displayFrame)),416,40);
            [panel setFrame:fixed display:NO];renderCurrent();expectFrame(fixed);
            [followItem.target menu:followItem];expectFrame(fixed);expectPersistedBar(NO);
            trackFrame(NSOffsetRect(host,10,-7));expectFrame(NSOffsetRect(fixed,10,-7));
            trackFrame(host);expectFrame(fixed);
            [followItem.target menu:followItem];expectFrame(fixed);displayCount++;
        }
        // Attaching without any observable host defers the relative anchor,
        // saves the exact fallback, and establishes it on host return.
        trackFrame(NSZeroRect);
        NSRect deferred=panel.frame;
        PacerCapsuleSet(PacerCapsulePrefs()&~64);
        assert(anchor.edge&&pendingDockRebase&&[capsulePreferences()[@"pendingDockRebase"] boolValue]);expectFrame(deferred);
        trackFrame(host);assert(!pendingDockRebase);expectFrame(deferred);expectPersistedBar(NO);
        trackFrame(NSOffsetRect(host,10,-8));
        NSRect monitor=(panel.screen?:NSScreen.mainScreen).visibleFrame;
        expectFrame(constrainFrame(NSOffsetRect(deferred,10,-8),monitor));
        PacerCapsuleSet(PacerCapsulePrefs()|64);assert(!pendingDockRebase);
        printf("Actual fixture display placements verified: %lu\n", (unsigned long)displayCount);
        // Arbitrary AppKit point coordinates also support displays above or
        // to the left of the primary, fractional points, and zero travel.
        NSRect other=NSMakeRect(-1700,800,640,520);
        NSRect bar=NSMakeRect(-1200.25,1279.5,416,40);
        PacerAnchor preserved=anchorForBar(other,bar,1);
        assert(NSEqualRects(docked(other,bar.size,preserved),bar));
        assert(NSEqualRects(docked(NSOffsetRect(other,-40,80),bar.size,preserved),NSOffsetRect(bar,-40,80)));
        NSRect tooNarrow=NSMakeRect(-700,-920,300,400);
        bar=NSMakeRect(-650,-920,416,64);
        preserved=anchorForBar(tooNarrow,bar,3);
        assert(NSEqualRects(docked(tooNarrow,bar.size,preserved),bar));
        PacerAnchor legacy=anchorFromPreferences(@{@"edge":@1,@"ratio":@.4,@"offsetY":@12});
        assert(legacy.edge==1 && legacy.ratio==.4 && legacy.offsetY==12 && legacy.offsetX==0);
        assert(NSEqualRects(constrainFrame(NSMakeRect(-1750,1200,416,200),other),NSMakeRect(-1700,1120,416,200)));
        assert(!panel.visible && ephemeral);
        puts("AppKit preference geometry OK: moved host detach via IPC/menu, both expansion directions, mode/theme/flags, real follow, screen bounds, persisted and legacy anchors, negative/fractional display points.");
    }
    return 0;
}
