// All frames are in AppKit points. edge 0 is detached, 1 is top, 3 is bottom.
typedef struct { NSInteger edge; CGFloat ratio; } PacerAnchor;
static PacerAnchor anchor={1,.5};
static NSRect targetFrame;
static BOOL dragging, fixtureMode;
static NSButton *foldButton;
static NSMenuItem *followItem, *foldItem;
static CGFloat unit(CGFloat x){return MAX(0.,MIN(1.,x));}
static NSRect docked(NSRect host, NSSize size, PacerAnchor a){
    CGFloat dx=MAX(0,host.size.width-size.width),dy=MAX(0,host.size.height-size.height);
    CGFloat x=a.ratio*dx;
    CGFloat y=(a.edge==3?0:1)*dy;
    return NSMakeRect(round(NSMinX(host)+x),round(NSMinY(host)+y),size.width,size.height);
}
static PacerAnchor nearestEdge(NSRect host,NSRect f){
    if(NSIsEmptyRect(host)||!NSIntersectsRect(NSInsetRect(host,-18,-18),f))return (PacerAnchor){0,.5};
    CGFloat topDist=fabs(NSMaxY(host)-NSMaxY(f));
    CGFloat botDist=fabs(NSMinY(host)-NSMinY(f));
    NSInteger edge=(topDist<=botDist)?1:3;
    CGFloat dist=(edge==1)?topDist:botDist;
    if(dist>22)return (PacerAnchor){0,.5};
    CGFloat fraction=(NSMinX(f)-NSMinX(host))/MAX(1,host.size.width-f.size.width);
    return (PacerAnchor){edge,unit(fraction)};
}
// Read geometry only, never titles, pixels or thread identity.
static NSRect workspaceFrame(NSArray *rows, pid_t pid) {
    NSRect front = NSZeroRect, largest = NSZeroRect;
    for(NSDictionary *row in rows){
        if([row[(id)kCGWindowOwnerPID] intValue]!=pid||[row[(id)kCGWindowLayer] intValue]!=0)continue;
        CGRect b;
        if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)row[(id)kCGWindowBounds],&b))continue;
        // Codex also owns layer-zero notification windows (332 x 232).
        // A transient window must not displace the frontmost workspace.
        if (b.size.width < 416 || b.size.height < 260) continue;
        NSRect rect = NSMakeRect(b.origin.x, NSMaxY(NSScreen.screens.firstObject.frame)-CGRectGetMaxY(b),
                                 b.size.width,b.size.height);
        if (NSIsEmptyRect(front)) front = rect;
        if (NSWidth(rect)*NSHeight(rect) > NSWidth(largest)*NSHeight(largest)) largest = rect;
    }
    // Larger transient previews also sit at layer zero. Prefer the front window
    // among similarly sized workspaces. Ignore previews dwarfed by the workspace.
    return NSWidth(front)*NSHeight(front)*2 < NSWidth(largest)*NSHeight(largest) ? largest : front;
}
static NSRect codexFrame(void){
    NSArray *apps=[NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.openai.codex"];
    if(apps.count!=1)return NSZeroRect;
    NSRunningApplication *app=apps.firstObject;
    if(app.terminated||app.hidden)return NSZeroRect;
    NSArray *rows=CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly|kCGWindowListExcludeDesktopElements,kCGNullWindowID));
    return workspaceFrame(rows, app.processIdentifier);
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
