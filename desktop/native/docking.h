// All frames are in AppKit points. edge 0 is detached, 1 is top, 3 is bottom.
typedef struct { NSInteger edge; CGFloat ratio, offsetY, offsetX; } PacerAnchor;
static const CGFloat edgeRange = 22;
static PacerAnchor anchor={1,.5,0,0};
static NSRect targetFrame;
static NSInteger targetWindowNumber;
static BOOL targetNeedsOrdering;
static BOOL dragging, fixtureMode;
static NSButton *foldButton;
static NSMenuItem *followItem, *foldItem;
static CGFloat unit(CGFloat x){return MAX(0.,MIN(1.,x));}
static NSRect docked(NSRect host, NSSize size, PacerAnchor a){
    CGFloat dx=MAX(0,host.size.width-size.width),dy=MAX(0,host.size.height-size.height);
    CGFloat x=a.ratio*dx;
    CGFloat y=(a.edge==3?0:1)*dy;
    return NSMakeRect(round(NSMinX(host)+x)+a.offsetX,round(NSMinY(host)+y)+a.offsetY,size.width,size.height);
}
// Preserve the actual followed bar position after resizing or dragging,
// including offsets beyond the host and widths larger than horizontal travel.
// Keep the relative ratio bounded and store the residual separately.
static PacerAnchor anchorForBar(NSRect host, NSRect bar, NSInteger edge) {
    CGFloat travel = MAX(0, NSWidth(host) - NSWidth(bar));
    PacerAnchor a = {edge, travel > 0 ? unit((NSMinX(bar)-NSMinX(host))/travel) : .5, 0, 0};
    NSRect predicted = docked(host, bar.size, a);
    a.offsetX = NSMinX(bar) - NSMinX(predicted);
    a.offsetY = NSMinY(bar) - NSMinY(predicted);
    return a;
}
static PacerAnchor nearestEdge(NSRect host,NSRect f){
    // Choose a nearby magnetic edge only; this helper does not select the
    // user's follow preference. Farther drops retain their follow offset.
    if (NSIsEmptyRect(host) || NSMinX(f) < NSMinX(host) || NSMaxX(f) > NSMaxX(host))
        return (PacerAnchor){0,.5,0,0};
    CGFloat top = NSMaxY(f)-NSMaxY(host), bottom = NSMinY(f)-NSMinY(host);
    BOOL atTop = fabs(top) <= fabs(bottom);
    CGFloat offset = atTop ? top : bottom;
    if (fabs(offset) > edgeRange) return (PacerAnchor){0,.5,0,0};
    CGFloat travel = NSWidth(host)-NSWidth(f);
    return (PacerAnchor){atTop ? 1 : 3, travel > 0 ? (NSMinX(f)-NSMinX(host))/travel : .5, offset,0};
}
// The number is only for window ordering, never for identifying a thread.
static NSRect workspaceFrame(NSArray *rows, pid_t pid, NSInteger *number) {
    NSRect front = NSZeroRect, largest = NSZeroRect;
    NSInteger frontNumber = 0, largestNumber = 0;
    for(NSDictionary *row in rows){
        if([row[(id)kCGWindowOwnerPID] intValue]!=pid||[row[(id)kCGWindowLayer] intValue]!=0)continue;
        CGRect b;
        if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)row[(id)kCGWindowBounds],&b))continue;
        // Codex also owns layer-zero notification windows (332 x 232).
        // A transient window must not displace the frontmost workspace.
        if (b.size.width < 416 || b.size.height < 260) continue;
        NSRect rect = NSMakeRect(b.origin.x, NSMaxY(NSScreen.screens.firstObject.frame)-CGRectGetMaxY(b),
                                 b.size.width,b.size.height);
        if (NSIsEmptyRect(front)) {
            front = rect;
            frontNumber = [row[(id)kCGWindowNumber] integerValue];
        }
        if (NSWidth(rect)*NSHeight(rect) > NSWidth(largest)*NSHeight(largest)) {
            largest = rect;
            largestNumber = [row[(id)kCGWindowNumber] integerValue];
        }
    }
    // Larger transient previews also sit at layer zero. Prefer the front window
    // among similarly sized workspaces. Ignore previews dwarfed by the workspace.
    BOOL useLargest = NSWidth(front)*NSHeight(front)*2 < NSWidth(largest)*NSHeight(largest);
    *number = useLargest ? largestNumber : frontNumber;
    return useLargest ? largest : front;
}
// WindowServer returns front-to-back order. A desktop restore can change
// just this order, without an activation or any change to host geometry.
static BOOL needsHostOrder(NSArray *rows, NSInteger hostNumber, NSInteger panelNumber) {
    if (hostNumber <= 0 || panelNumber <= 0) return NO;
    BOOL foundPanel = NO;
    CGRect bar = CGRectNull;
    for (NSDictionary *row in rows) {
        if ([row[(id)kCGWindowLayer] integerValue] != NSNormalWindowLevel) continue;
        NSInteger number = [row[(id)kCGWindowNumber] integerValue];
        if (number == hostNumber) return !foundPanel;
        if (number == panelNumber) {
            foundPanel = YES;
            NSDictionary *bounds = row[(id)kCGWindowBounds];
            if (bounds) CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)bounds, &bar);
            continue;
        }
        // AppKit can leave unrelated helper windows between the two IDs.
        // Only move below an intervening window if the panel obscures it.
        if (!foundPanel || number <= 0 || CGRectIsNull(bar)) continue;
        NSNumber *alpha = row[(id)kCGWindowAlpha];
        if (alpha && alpha.doubleValue <= 0) continue;
        NSDictionary *bounds = row[(id)kCGWindowBounds];
        CGRect other;
        if (bounds && CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)bounds, &other)
            && CGRectIntersectsRect(bar, other)) return YES;
    }
    return NO;
}
static NSRect codexFrame(NSInteger panelNumber){
    targetWindowNumber = 0;
    targetNeedsOrdering = NO;
    NSArray *apps=[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.openai.codex"];
    if(apps.count!=1)return NSZeroRect;
    NSRunningApplication *app=apps.firstObject;
    if(app.terminated||app.hidden)return NSZeroRect;
    NSArray *rows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
    NSRect frame = workspaceFrame(rows, app.processIdentifier, &targetWindowNumber);
    targetNeedsOrdering = !app.active && needsHostOrder(rows, targetWindowNumber, panelNumber);
    return frame;
}
// Match the display by host area, not by the panel's previous position.
static NSRect usableHost(NSRect host) {
    NSRect best = NSZeroRect;
    CGFloat area = 0;
    for (NSScreen *screen in NSScreen.screens) {
        NSRect part = NSIntersectionRect(host, screen.visibleFrame);
        CGFloat candidate = NSWidth(part) * NSHeight(part);
        if (candidate > area) {
            area = candidate;
            best = part;
        }
    }
    return best;
}
static NSRect screenForHost(NSRect host) {
    NSRect best = NSZeroRect;
    CGFloat area = 0;
    for (NSScreen *screen in NSScreen.screens) {
        NSRect part = NSIntersectionRect(host, screen.frame);
        CGFloat candidate = NSWidth(part) * NSHeight(part);
        if (candidate > area) {
            area = candidate;
            best = screen.frame;
        }
    }
    return best;
}
