// All frames are in AppKit points. edge 0 is detached, then top, right, bottom, left.
typedef struct { NSInteger edge; CGFloat ratio; } PacerAnchor;
static PacerAnchor anchor={1,.5};
static NSRect targetFrame;
static BOOL dragging, folded, fixtureMode;
static NSButton *foldButton;
static NSMenuItem *followItem, *foldItem;
static CGFloat unit(CGFloat x){return MAX(0.,MIN(1.,x));}
static NSRect docked(NSRect host, NSSize size, PacerAnchor a){
    CGFloat dx=MAX(0,host.size.width-size.width),dy=MAX(0,host.size.height-size.height);
    CGFloat x=(a.edge==4?0:a.edge==2?1:a.ratio)*dx;
    CGFloat y=(a.edge==3?0:a.edge==1?1:a.ratio)*dy;
    return NSMakeRect(round(NSMinX(host)+x),round(NSMinY(host)+y),size.width,size.height);
}
static PacerAnchor nearestEdge(NSRect host,NSRect f){
    if(NSIsEmptyRect(host)||!NSIntersectsRect(NSInsetRect(host,-18,-18),f))return (PacerAnchor){0,.5};
    CGFloat edges[]={fabs(NSMaxY(host)-NSMaxY(f)),fabs(NSMaxX(host)-NSMaxX(f)),fabs(NSMinY(host)-NSMinY(f)),fabs(NSMinX(host)-NSMinX(f))};
    NSInteger i=0;for(NSInteger j=1;j<4;j++)if(edges[j]<edges[i])i=j;
    if(edges[i]>22)return (PacerAnchor){0,.5};
    CGFloat fraction=i%2?(NSMinY(f)-NSMinY(host))/MAX(1,host.size.height-f.size.height):(NSMinX(f)-NSMinX(host))/MAX(1,host.size.width-f.size.width);
    return (PacerAnchor){i+1,unit(fraction)};
}
// Read geometry only, never titles, pixels or thread identity.
static NSRect workspaceFrame(NSArray *rows, pid_t pid) {
    for(NSDictionary *row in rows){
        if([row[(id)kCGWindowOwnerPID] intValue]!=pid||[row[(id)kCGWindowLayer] intValue]!=0)continue;
        CGRect b;
        if(!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)row[(id)kCGWindowBounds],&b))continue;
        // Codex also owns layer-zero notification windows (332 x 232).
        // A transient window must not displace the frontmost workspace.
        if (b.size.width < 416 || b.size.height < 260) continue;
        return NSMakeRect(b.origin.x,NSMaxY(NSScreen.screens.firstObject.frame)-CGRectGetMaxY(b),b.size.width,b.size.height);
    }
    return NSZeroRect;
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
static void reposition(void){
    if(dragging)return;
    NSRect host=usableHost(targetFrame);
    if(anchor.edge&&!NSIsEmptyRect(host)){
        NSRect rect=docked(host,panel.frame.size,anchor);
        if(!NSEqualRects(rect,panel.frame))[panel setFrame:rect display:NO];
    }
    constrain();
}
