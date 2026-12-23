#import <AppKit/AppKit.h>
#import <math.h>
typedef struct {int ready,wait,attention,guard;double five,week;long long updated,freset,wreset,next;} PacerGauge;
static NSPanel *panel;
static NSButton *summary,*plus;
static NSTextField *detail;
static NSView *knob;
static BOOL ephemeral,hidden,used,top,sessionActive=YES,screensAwake=YES,testing;
static int mode=1; // compact / standard / detailed
static NSString *domain;
static PacerGauge data;
static void (*navigate)(int);
static NSString *stamp(long long n) {
    return n>0 ? [NSDateFormatter localizedStringFromDate:[NSDate dateWithTimeIntervalSince1970:n] dateStyle:NSDateFormatterShortStyle timeStyle:NSDateFormatterShortStyle] : @"暂不可用";
}
static NSString *eta(long long n) {
    if(n<=0)return @"—";long long t=MAX(0,n-(long long)NSDate.date.timeIntervalSince1970);
    if(t==0)return @"待刷新"; return t>=86400?[NSString stringWithFormat:@"%lld天%lld时",t/86400,t/3600%24]:[NSString stringWithFormat:@"%lld时%02lld分",t/3600,t/60%60];
}
static NSString *percent(double n) {
    if(!isfinite(n)||n<0||n>100)return @"暂不可用";
    return [NSString stringWithFormat:@"%.0f%%",used?100-n:n];
}
static NSString *level(double n) {return !isfinite(n)||n<0?@"未知":n==0?@"耗尽":n<=10?@"危险":n<=20?@"偏低":n<=40?@"中等":@"正常";}
static void constrain(void) {
    NSScreen *screen=panel.screen?:NSScreen.mainScreen;if(!screen)return;
    NSRect f=panel.frame, b=screen.visibleFrame;
    f.origin.x=MAX(NSMinX(b),MIN(f.origin.x,NSMaxX(b)-f.size.width));
    f.origin.y=MAX(NSMinY(b),MIN(f.origin.y,NSMaxY(b)-f.size.height));
    if(!NSEqualRects(f,panel.frame))[panel setFrame:f display:NO];
}
#import "docking.h"
static BOOL allowed(void) {
    NSString *f=NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier;
    return NSApp.active || [f isEqualToString:NSBundle.mainBundle.bundleIdentifier] || [f isEqualToString:@"com.openai.codex"];
}
static void renderCurrent(void) {
    if(!panel)return;
    BOOL show=(fixtureMode||!NSIsEmptyRect(targetFrame)||top) && data.ready && !hidden && sessionActive && screensAwake && (top||allowed());
    if(!data.ready || !show)[panel orderOut:nil];
    panel.level=NSFloatingWindowLevel; // Foreground filtering is independent of z-order.
    if(!data.ready){summary.title=@"暂不可用";summary.toolTip=nil;detail.stringValue=@"";return;}
    double min=MIN(data.five,data.week);
    NSString *text=[NSString stringWithFormat:@"5h %@   ·   周 %@   %@",percent(data.five),percent(data.week),used?@"已用":@"剩余"];
    if(mode>0)text=[text stringByAppendingFormat:@"   │   待发 %d",data.wait];
    NSString *status=[NSString stringWithFormat:@"%@%@%@",level(min),data.guard?@" · 已保护":@"",data.attention?@" · 需核对":@""];
    text=[text stringByAppendingFormat:@"   %@",status];
    summary.title=text;summary.accessibilityLabel=text;
    NSString *tip=[NSString stringWithFormat:@"5h 重置 %@；周重置 %@。下一项 %@。%@。最后更新 %@。",stamp(data.freset),stamp(data.wreset),data.next?stamp(data.next):@"无",status,stamp(data.updated)];
    summary.toolTip=tip;summary.accessibilityHelp=tip;panel.title=@"Codex Pacer · 额度";
    summary.contentTintColor=min>=0&&min<=20?NSColor.systemOrangeColor:NSColor.labelColor;
    BOOL detailed=mode==2&&!folded; detail.hidden=!detailed;plus.hidden=mode==0||folded;
    summary.hidden=folded;
    foldButton.title=folded?@"⌄":@"⌃";
    foldButton.toolTip=folded?@"展开浮窗":@"收起浮窗";
    foldButton.accessibilityLabel=foldButton.toolTip;
    followItem.title=anchor.edge?@"解除吸附":@"吸附到 Codex 顶部";
    foldItem.title=foldButton.toolTip;
    detail.stringValue=[NSString stringWithFormat:@"预计重置   5h %@     周 %@",eta(data.freset),eta(data.wreset)];
    NSRect b=panel.frame;CGFloat height=folded?26:detailed?64:40;CGFloat y=NSMaxY(b)-height;
    NSRect frame=NSMakeRect(b.origin.x,y,folded?52:mode==0?296:416,height);
    if(!NSEqualRects(panel.frame,frame))[panel setFrame:frame display:NO];
    knob.frame=NSMakeRect(0,0,20,height);
    summary.frame=folded?NSZeroRect:NSMakeRect(20,detailed?24:0,frame.size.width-(mode?90:54),40);
    plus.frame=plus.hidden?NSZeroRect:NSMakeRect(frame.size.width-70,detailed?24:0,36,40);
    detail.frame=NSMakeRect(31,5,330,17);
    foldButton.frame=folded?NSMakeRect(20,0,32,26):NSMakeRect(frame.size.width-34,detailed?24:0,34,40);
    if(show&&!testing){reposition();if(!panel.visible)[panel orderFront:nil];}
}
static void render(void) {
    if (!fixtureMode && !testing && data.ready && !dragging && (top || allowed()))
        targetFrame = codexFrame();
    renderCurrent();
}
static void trackFrame(NSRect frame) {
    if (!NSEqualRects(frame, targetFrame)) {
        targetFrame = frame;
        renderCurrent();
    }
}
static void save(void){
 if(!ephemeral)[NSUserDefaults.standardUserDefaults setObject:@{@"mode":@(mode),@"used":@(used),@"top":@(top),@"hidden":@(hidden),@"folded":@(folded),@"edge":@(anchor.edge),@"ratio":@(anchor.ratio),@"topLeft":NSStringFromPoint(NSMakePoint(NSMinX(panel.frame), NSMaxY(panel.frame)))} forKey:domain];
}
@interface PacerButton : NSButton @end
@implementation PacerButton
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
@end
// Track in screen coordinates so moving the panel does not move the reference
// point. Include the final mouse-up even if AppKit coalesced the drag events.
static NSPoint startMouse, startOrigin;
static BOOL moved;
static void beginDrag(NSEvent *event) {
    dragging = YES;
    moved = NO;
    startMouse = [panel convertPointToScreen:event.locationInWindow];
    startOrigin = panel.frame.origin;
}
static void moveDrag(NSEvent *event) {
    if (!dragging) return;
    NSPoint now = [panel convertPointToScreen:event.locationInWindow];
    CGFloat dx = now.x - startMouse.x, dy = now.y - startMouse.y;
    if (!moved && hypot(dx, dy) < 3) return;
    moved = YES;
    [panel setFrameOrigin:NSMakePoint(startOrigin.x + dx, startOrigin.y + dy)];
}
static BOOL endDrag(NSEvent *event) {
    if (!dragging) return NO;
    moveDrag(event);
    dragging = NO;
    if (!moved) return YES;
    constrain();
    anchor = nearestEdge(usableHost(targetFrame), panel.frame);
    render();
    save();
    navigate(9);
    return NO;
}
@interface PacerSummary : PacerButton @end
@implementation PacerSummary
- (void)mouseDown:(NSEvent *)event { beginDrag(event); }
- (void)mouseDragged:(NSEvent *)event { moveDrag(event); }
- (void)mouseUp:(NSEvent *)event { if (endDrag(event)) [self performClick:nil]; }
@end
@interface PacerKnob : NSView @end
@implementation PacerKnob
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (void)mouseDown:(NSEvent *)event { beginDrag(event); }
- (void)mouseDragged:(NSEvent *)event { moveDrag(event); }
- (void)mouseUp:(NSEvent *)event { endDrag(event); }
- (void)resetCursorRects { [self addCursorRect:self.bounds cursor:NSCursor.openHandCursor]; }
- (void)drawRect:(NSRect)rect {
    [NSColor.secondaryLabelColor setFill];
    for (int j = -1; j <= 1; j++)
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(8, NSMidY(self.bounds)-1.5+j*5, 3, 3)] fill];
}
@end
@interface PacerPanel:NSPanel @end
@implementation PacerPanel
-(BOOL)canBecomeKeyWindow{return YES;}
@end
@interface PacerCapsuleActions:NSObject @end
@implementation PacerCapsuleActions
-(void)open:(id)sender{(void)sender;navigate(0);}
-(void)add:(id)sender{(void)sender;navigate(1);}
-(void)fold:(id)sender{(void)sender;folded=!folded;render();save();navigate(9);}
-(void)menu:(NSMenuItem*)sender{if(sender.tag==8){[self fold:sender];}else if(sender.tag==7){anchor=(PacerAnchor){anchor.edge?0:1,.5};render();save();navigate(9);}else if(sender.tag==3){hidden=YES;save();render();navigate(9);}else navigate((int)sender.tag);}
@end
static void observeWorkspace(NSNotificationCenter *w){
 for(NSString *name in @[NSWorkspaceActiveSpaceDidChangeNotification,NSWorkspaceDidActivateApplicationNotification,NSWorkspaceSessionDidResignActiveNotification,NSWorkspaceSessionDidBecomeActiveNotification,NSWorkspaceScreensDidSleepNotification,NSWorkspaceScreensDidWakeNotification]){
  [w addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){if([n.name isEqual:NSWorkspaceSessionDidResignActiveNotification])sessionActive=NO;if([n.name isEqual:NSWorkspaceSessionDidBecomeActiveNotification])sessionActive=YES;if([n.name isEqual:NSWorkspaceScreensDidSleepNotification])screensAwake=NO;if([n.name isEqual:NSWorkspaceScreensDidWakeNotification])screensAwake=YES;render();}];
 }
}
void PacerStartCapsule(int fixture,int persist,int test,void (*action)(int)){
 NSCAssert(NSThread.isMainThread,@"main thread");fixtureMode=fixture;ephemeral=!persist;testing=test;domain=fixture?@"FixtureCapsule":@"QuotaCapsule";navigate=action;
 NSDictionary *p=persist?[NSUserDefaults.standardUserDefaults dictionaryForKey:domain]:nil;
 if(p){mode=MAX(0,MIN(2,[p[@"mode"] intValue]));used=[p[@"used"] boolValue];top=[p[@"top"] boolValue];hidden=[p[@"hidden"] boolValue];folded=[p[@"folded"] boolValue];
 if(p[@"edge"]){anchor.edge=MAX(0,MIN(4,[p[@"edge"] integerValue]));anchor.ratio=unit([p[@"ratio"] doubleValue]);}}
 NSRect b=NSScreen.mainScreen.visibleFrame;
 NSSize initial = NSMakeSize(folded ? 52 : mode==0 ? 296 : 416, folded ? 26 : mode==2 ? 64 : 40);
 panel=[[PacerPanel alloc] initWithContentRect:NSMakeRect(NSMidX(b)-initial.width/2,NSMaxY(b)-initial.height-12,initial.width,initial.height) styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
 panel.becomesKeyOnlyIfNeeded=YES;panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary;panel.releasedWhenClosed=NO;panel.hidesOnDeactivate=NO;panel.hasShadow=YES;panel.opaque=NO;panel.backgroundColor=NSColor.clearColor;
 if(persist && !anchor.edge){
    if(p[@"topLeft"]) [panel setFrameTopLeftPoint:NSPointFromString(p[@"topLeft"])];
    else [panel setFrameUsingName:domain];
 }
 constrain();
 NSVisualEffectView *v=[NSVisualEffectView new];v.material=NSVisualEffectMaterialPopover;v.state=NSVisualEffectStateActive;v.wantsLayer=YES;v.layer.cornerRadius=14;v.layer.masksToBounds=YES;panel.contentView=v;
 static PacerCapsuleActions *a;a=[PacerCapsuleActions new];
 summary=[PacerSummary buttonWithTitle:@"暂不可用" target:a action:@selector(open:)];summary.bordered=NO;summary.font=[NSFont monospacedDigitSystemFontOfSize:13 weight:NSFontWeightMedium];[v addSubview:summary];
 plus=[PacerButton buttonWithTitle:@"＋" target:a action:@selector(add:)];plus.bordered=NO;plus.accessibilityLabel=@"新建任务";[v addSubview:plus];detail=[NSTextField labelWithString:@""];detail.font=[NSFont systemFontOfSize:11];detail.textColor=NSColor.secondaryLabelColor;[v addSubview:detail];
 foldButton=[PacerButton buttonWithTitle:@"⌃" target:a action:@selector(fold:)];foldButton.bordered=NO;foldButton.font=[NSFont systemFontOfSize:17 weight:NSFontWeightSemibold];[v addSubview:foldButton];
 knob=[[PacerKnob alloc] initWithFrame:NSMakeRect(0,0,20,40)];knob.toolTip=@"拖动浮窗";[v addSubview:knob];
 NSMenu *menu=[NSMenu new]; int tags[]={2,5,7,8,3,4}; int idx=0;for(NSString *title in @[@"浮窗设置",@"安排「继续」…",@"解除吸附",@"收起浮窗",@"隐藏浮窗",@"退出 Pacer…"]){NSMenuItem *item=[[NSMenuItem alloc] initWithTitle:title action:@selector(menu:) keyEquivalent:@""];item.tag=tags[idx++];item.target=a;if(item.tag==7)followItem=item;if(item.tag==8)foldItem=item;[menu addItem:item];}v.menu=menu;summary.menu=menu;plus.menu=menu;foldButton.menu=menu;knob.menu=menu;
 if(!testing&&!fixtureMode){
    NSTimer *timer=[NSTimer scheduledTimerWithTimeInterval:0.20 repeats:YES block:^(NSTimer *t){
        if(!data.ready||hidden||dragging||!sessionActive||!screensAwake||(!top&&!allowed())){t.fireDate=[NSDate dateWithTimeIntervalSinceNow:1];return;}
        trackFrame(codexFrame());
    }];
    timer.tolerance=.04;
 }
 observeWorkspace(NSWorkspace.sharedWorkspace.notificationCenter);
 [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidResignActiveNotification object:NSApp queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;if(!testing)navigate(6);}];
 [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;constrain();render();}];
 render();
}
// All Objective-C window/preference accesses run on the main queue.
void PacerShowGauge(PacerGauge g){dispatch_async(dispatch_get_main_queue(), ^{data=g;render();});}
int PacerCapsulePrefs(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerCapsulePrefs();});return n;}return mode|((int)used<<2)|((int)top<<3)|((int)hidden<<4)|((int)folded<<5)|((int)(!anchor.edge)<<6);}
void PacerCapsuleSet(int v){if(!NSThread.isMainThread){dispatch_sync(dispatch_get_main_queue(),^{PacerCapsuleSet(v);});return;}mode=v&3;used=(v&4)!=0;top=(v&8)!=0;hidden=(v&16)!=0;folded=(v&32)!=0;
 if(v&64)anchor.edge=0;else if(!anchor.edge)anchor=(PacerAnchor){1,.5};render();save();}
int PacerGaugeTest(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerGaugeTest();});return n;}if(!testing||!data.ready)return 0;return [summary.title containsString:@"5h"]&&[summary.title containsString:@"周"]&&summary.toolTip.length>0;}

// Integration test only. Exercise the actual button and responder chain.
int PacerCheckClickAdd(void) {
    if(!NSThread.isMainThread || !testing || !data.ready || !plus.enabled)return 0;
    PacerCapsuleSet(1);
    NSView *hit=[panel.contentView hitTest:NSMakePoint(NSMidX(plus.frame),NSMidY(plus.frame))];
    if(hit!=plus) return 0;
    [plus performClick:nil];
    return 1;
}

// The capsule can be on a different Space or display from a hidden WebView.
// Present the existing window on this Space, retaining its WebView and draft.
void PacerPresentMain(void *pointer) {
    NSCAssert(NSThread.isMainThread, @"main thread");
    NSWindow *window = (__bridge NSWindow *)pointer;
    if (!(window.styleMask & NSWindowStyleMaskFullScreen) && panel.visible) {
        window.collectionBehavior = (window.collectionBehavior & ~NSWindowCollectionBehaviorCanJoinAllSpaces)
            | NSWindowCollectionBehaviorMoveToActiveSpace | NSWindowCollectionBehaviorFullScreenAuxiliary;
        if (!window.keyWindow || window.screen != panel.screen) {
            NSRect bounds = panel.screen.visibleFrame;
            NSRect bar = panel.frame, frame = window.frame;
            CGFloat x = NSMidX(bar) - frame.size.width / 2;
            CGFloat y = NSMinY(bar) - frame.size.height - 6;
            if (y < NSMinY(bounds) && NSMidY(bar) < NSMidY(bounds)) y = NSMaxY(bar) + 6;
            frame.origin.x = MAX(NSMinX(bounds), MIN(x, NSMaxX(bounds) - frame.size.width));
            frame.origin.y = MAX(NSMinY(bounds), MIN(y, NSMaxY(bounds) - frame.size.height));
            [window setFrameOrigin:frame.origin];
        }
    }
    if (window.miniaturized) [window deminiaturize:nil];
    if (NSApp.hidden) [NSApp unhide:nil];
    if (@available(macOS 14.0, *)) [NSApp activate];
    else [NSApp activateIgnoringOtherApps:YES];
    [window makeKeyAndOrderFront:nil];
    [window orderFrontRegardless];
}
