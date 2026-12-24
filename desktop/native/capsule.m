#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import <math.h>
typedef struct {int ready,wait,attention,guard;double five,week;long long updated,freset,wreset,next;int stale;} PacerGauge;
static NSWindow *panel;
static NSView *editor;
static BOOL expanded;
static NSRect restingFrame;
// A followed panel can be dragged while its host is temporarily unavailable.
// Remember the dropped bar and rebase only when the next host is observable.
static BOOL pendingDockRebase;
static void render(void);
static void save(void);
void PacerCollapse(void);
void PacerPresentMain(void);
static NSButton *summary,*plus;
static NSTextField *detail;
static NSView *knob, *resizeGrip, *cardView, *mascotView, *editorClip, *miniView;
// The mini presentation uses the same window and collapsed restingFrame.
// It never stores a second independent screen position.
static BOOL idleMiniEnabled, idleMinimized, idleMiniUp, idleMorphing, idleAnimate;
static const CGFloat idleDiameter = 54;
static const CFTimeInterval idleMorphSeconds = .22;
static CGFloat idleBlend, idleFromBlend, idleToBlend; // 0 = bar, 1 = ring
static NSRect idleFromFrame, idleToFrame;
static CFTimeInterval idleMorphStart, idleMorphDuration;
static NSTimer *idleMorphTimer;
static void stopIdleMorph(void);
static void animateIdleTo(NSRect target);
static NSRect idleHoverGrace;
static NSTimer *idleTimer;
static BOOL idleCheckQueued;
static NSUInteger idleMenuDepth;
static void setIdleMinimized(BOOL mini, BOOL animate);
static void configureIdleTimer(void);
static void scheduleIdleCheck(void);
static CALayer *actionDivider;
static NSStatusItem *statusItem;
static int lastStatusTheme = -1, lastStatusMood = -1;
static BOOL lastStatusDark = NO;
static void syncStatusItemIcon(void);
static BOOL ephemeral,hidden,used,top,sessionActive=YES,screensAwake=YES,testing,applyingFrame,liveResizing,transitioning,expandedUp,isFadingOut,isFadingIn,hostMinimizing,hostSpaceSliding,presenting,editingCompose,dragSettling;
static void stopDragSnapTimer(void);
static NSUInteger visibilitySeq;
static NSRect lastStableHostFrame, pendingMorphFrame, fadeTargetFrame;
static NSInteger lastStableHostWid, pendingMorphWid;
static int morphTicks;
static CGFloat customWidth = 0, customEditorHeight = 548, animTargetEditorW = 416, animTargetEditorH = 548;
static int mode=1, themeId=0, langId=0; // themes: 0..5, lang: 0=zh, 1=en
static NSMenu *capsuleMenu;
static NSString *domain;
static PacerGauge data;
static void (*navigate)(int);
static NSColor *hex(uint32_t rgb, CGFloat a) {
    return [NSColor colorWithSRGBRed:((rgb>>16)&0xff)/255.0 green:((rgb>>8)&0xff)/255.0 blue:(rgb&0xff)/255.0 alpha:a];
}
static NSColor *themeBg(void) {
    switch (themeId) {
        case 1: return hex(0xFAF8F5, 1.0);
        case 2: return hex(0xFFFFFF, 1.0);
        case 3: return hex(0xF3F1EB, 1.0);
        case 4: return hex(0x121417, 1.0);
        case 5: return hex(0x0F141F, 1.0);
        default: return hex(expanded ? 0x181818 : 0x141414, 1.0);
    }
}
static NSColor *themeBorder(void) {
    switch (themeId) {
        case 1: return hex(0xE5E1D8, 1.0);
        case 2: return hex(0xE2E8F0, 1.0);
        case 3: return hex(0x1C1C1C, 1.0);
        case 4: return hex(0x262A30, 1.0);
        case 5: return hex(0x1E293B, 1.0);
        default: return hex(0x2A2A2A, 1.0);
    }
}
static NSColor *themeInk(void) {
    switch (themeId) {
        case 1: return hex(0x18181B, 1.0);
        case 2: return hex(0x0F172A, 1.0);
        case 3: return hex(0x1C1C1C, 1.0);
        case 4: return hex(0xF3F4F6, 1.0);
        case 5: return hex(0xF8FAFC, 1.0);
        default: return hex(0xF4F4F5, 1.0);
    }
}
static NSColor *themeMuted(void) {
    switch (themeId) {
        case 1: return hex(0x71717A, 1.0);
        case 2: return hex(0x64748B, 1.0);
        case 3: return hex(0x57534E, 1.0);
        case 4: return hex(0x8B949E, 1.0);
        case 5: return hex(0x94A3B8, 1.0);
        default: return hex(0xA1A1AA, 1.0);
    }
}
static NSColor *themeAccent(void) {
    switch (themeId) {
        case 1: return hex(0x1F1F1F, 1.0);
        case 2: return hex(0x5B7A5E, 1.0);
        case 3: return hex(0xD99B26, 1.0);
        case 4: return hex(0x34D399, 1.0);
        case 5: return hex(0x3B6BFF, 1.0);
        default: return hex(0xE06C47, 1.0);
    }
}
static void applyWebViewTheme(NSView *root, NSColor *bg) {
    if (!root) return;
    if ([NSStringFromClass(root.class) containsString:@"WebView"] || [root respondsToSelector:NSSelectorFromString(@"evaluateJavaScript:completionHandler:")]) {
        @try { [root setValue:@NO forKey:@"drawsBackground"]; } @catch (NSException *e) {}
        if ([root respondsToSelector:NSSelectorFromString(@"setUnderPageBackgroundColor:")]) {
            @try { [root setValue:bg forKey:@"underPageBackgroundColor"]; } @catch (NSException *e) {}
        }
    }
    for (NSView *sub in root.subviews) applyWebViewTheme(sub, bg);
}
static NSColor *statusColor(double min, BOOL guard, BOOL attention) {
    if (attention || min == 0 || (min > 0 && min <= 10)) return hex(themeId == 1 || themeId == 3 ? 0xB91C1C : 0xF87171, 1.0);
    if (guard || (min > 10 && min <= 20)) {
        if (themeId == 0) return hex(0xE06C47, 1.0);
        if (themeId == 3) return hex(0xD99B26, 1.0);
        return hex(themeId == 1 || themeId == 2 ? 0xB45309 : 0xFBBF24, 1.0);
    }
    if (themeId == 0 || themeId == 5) return hex(0x22C55E, 1.0);
    return themeAccent();
}
static NSColor *pctColor(double v) {
    if (!isfinite(v) || v < 0) return themeMuted();
    if (v <= 10) return hex(themeId == 1 || themeId == 3 ? 0xB91C1C : 0xF87171, 1.0);
    if (v <= 20) return themeId == 0 ? hex(0xE06C47, 1.0) : themeId == 3 ? hex(0xB45309, 1.0) : hex(themeId == 1 || themeId == 2 ? 0xB45309 : 0xFBBF24, 1.0);
    return themeInk();
}
static CGFloat themeTopPad(void);
#import "docking.h"
@interface PacerButton : NSButton
@property (nonatomic) BOOL enableFeedback;
@property (nonatomic) BOOL accentFlashOnClick;
@property (nonatomic, strong) NSColor *restTintColor;
- (void)flashConfirm;
- (void)syncFeedbackStyle;
@end
static void applyButtonTint(NSButton *btn, NSColor *tint) {
    if ([btn isKindOfClass:PacerButton.class]) {
        PacerButton *pb = (PacerButton *)btn;
        pb.restTintColor = tint;
        if (pb.enableFeedback) {
            [pb syncFeedbackStyle];
            return;
        }
    }
    btn.contentTintColor = tint;
}
static void styleSymbol(NSButton *btn, NSString *symbolName, CGFloat pt, NSFontWeight weight, NSColor *tint) {
    if (@available(macOS 11.0, *)) {
        NSImage *img = [NSImage imageWithSystemSymbolName:symbolName accessibilityDescription:btn.accessibilityLabel];
        if (img) {
            NSImageSymbolConfiguration *cfg = [NSImageSymbolConfiguration configurationWithPointSize:pt weight:weight];
            btn.image = [img imageWithSymbolConfiguration:cfg];
            btn.imagePosition = NSImageOnly;
            applyButtonTint(btn, tint);
            return;
        }
    }
    btn.image = nil;
    btn.imagePosition = NSNoImage;
    applyButtonTint(btn, tint);
}
static NSString *stamp(long long n) {
    if (n <= 0) return langId == 1 ? @"Unavailable" : @"暂不可用";
    NSDateFormatter *df = [NSDateFormatter new];
    df.locale = [NSLocale localeWithLocaleIdentifier:(langId == 1 ? @"en_US" : @"zh_CN")];
    df.dateStyle = NSDateFormatterShortStyle;
    df.timeStyle = NSDateFormatterShortStyle;
    return [df stringFromDate:[NSDate dateWithTimeIntervalSince1970:n]];
}
static NSString *resetCountdown(long long reset, long long now) {
    if (langId == 1) {
        if (reset <= 0) return @"unavailable";
        if (reset <= now) return @"pending";
        long long seconds = reset - now;
        if (seconds < 60) return @"<1m";
        long long days = seconds / 86400, hours = seconds / 3600 % 24, minutes = seconds / 60 % 60;
        NSMutableString *text = [NSMutableString string];
        if (days) [text appendFormat:@"%lldd", days];
        if (hours) [text appendFormat:@"%@%lldh", text.length ? @" " : @"", hours];
        if (!days && minutes) [text appendFormat:@"%@%lldm", text.length ? @" " : @"", minutes];
        return text;
    }
    if (reset <= 0) return @"暂不可用";
    if (reset <= now) return @"待刷新";
    long long seconds = reset - now;
    if (seconds < 60) return @"1分钟内重置";
    long long days = seconds / 86400, hours = seconds / 3600 % 24, minutes = seconds / 60 % 60;
    NSMutableString *text = [NSMutableString string];
    if (days) [text appendFormat:@"%lld天", days];
    if (hours) [text appendFormat:@"%lld小时", hours];
    if (!days && minutes) [text appendFormat:@"%lld分钟", minutes];
    [text appendString:@"后重置"];
    return text;
}
static long long detailUpdatedAt;
static void updateResetDetail(long long now) {
    detailUpdatedAt = now;
    if (data.stale) {
        detail.stringValue = [NSString stringWithFormat:langId ? @"Last updated %@ · Sending paused" : @"上次更新 %@ · 已暂停发送", stamp(data.updated)];
        return;
    }
    NSString *line = langId == 1
        ? [NSString stringWithFormat:@"5h resets in %@  ·  Weekly resets in %@",
           resetCountdown(data.freset, now), resetCountdown(data.wreset, now)]
        : [NSString stringWithFormat:@"5小时限额 %@  ·  每周限额 %@",
           resetCountdown(data.freset, now), resetCountdown(data.wreset, now)];
    if (![detail.stringValue isEqualToString:line]) detail.stringValue = line;
}
static NSString *percent(double n) {
    if(!isfinite(n)||n<0||n>100)return langId == 1 ? @"N/A" : @"暂不可用";
    return [NSString stringWithFormat:@"%.0f%%",used?100-n:n];
}
static NSString *level(double n) {
    if (langId == 1) return !isfinite(n)||n<0?@"Unknown":n==0?@"Empty":n<=10?@"Crit":n<=20?@"Low":n<=40?@"Fair":@"OK";
    return !isfinite(n)||n<0?@"未知":n==0?@"耗尽":n<=10?@"危险":n<=20?@"偏低":n<=40?@"中等":@"正常";
}
static void syncLocaleStrings(void) {
    if (capsuleMenu) {
        for (NSMenuItem *item in capsuleMenu.itemArray) {
            if (item.tag == 2) item.title = langId == 1 ? @"Capsule settings" : @"浮窗设置";
            else if (item.tag == 5) item.title = langId == 1 ? @"Schedule \"Continue\"…" : @"安排「继续」…";
            else if (item.tag == 3) item.title = langId == 1 ? @"Hide capsule" : @"隐藏浮窗";
            else if (item.tag == 4) item.title = langId == 1 ? @"Quit Pacer…" : @"退出 Pacer…";
        }
    }
    if (statusItem && statusItem.button) {
        statusItem.button.toolTip = langId == 1
            ? @"Codex Pacer · Left-click to show, right-click for options"
            : @"Codex Pacer · 左键唤回浮窗，右键打开菜单";
        statusItem.button.accessibilityLabel = langId == 1 ? @"Codex Pacer menu bar icon" : @"Codex Pacer 菜单栏图标";
    }
    if (knob) knob.toolTip = langId == 1 ? @"Drag capsule" : @"拖动浮窗";
    if (resizeGrip) resizeGrip.toolTip = langId == 1 ? @"Drag to resize" : @"拖动调整窗口大小";
}
static NSRect constrainFrame(NSRect f, NSRect b) {
    if (NSIsEmptyRect(b)) return f;
    f.origin.x=MAX(NSMinX(b),MIN(f.origin.x,NSMaxX(b)-f.size.width));
    f.origin.y=MAX(NSMinY(b),MIN(f.origin.y,NSMaxY(b)-f.size.height));
    return f;
}
static void constrain(void) {
    NSScreen *screen=panel.screen?:NSScreen.mainScreen;if(!screen)return;
    NSRect f = constrainFrame(panel.frame, screen.visibleFrame);
    if(!NSEqualRects(f,panel.frame))[panel setFrame:f display:NO];
}
static CGFloat themeTopPad(void) {
    return (themeId == 2 && !expanded) ? 14.0 : 0.0;
}
static BOOL shouldExpandUp(NSRect base, NSRect host, NSRect screen) {
    if (anchor.edge == 3) return YES;
    if (anchor.edge == 1) return NO;
    NSRect ref = NSIsEmptyRect(host) ? screen : host;
    return NSMidY(base) < NSMidY(ref);
}
static CGFloat currentBarHeight(void) {
    BOOL detailed = mode==2 && data.ready;
    return (detailed ? 64.0 : 40.0) + themeTopPad();
}
// Dock and persist the collapsed bar, even while the editor is open.
// The cat theme adds a cap above the bar only in its collapsed state.
static NSSize collapsedSize(void) {
    CGFloat body = mode == 2 && data.ready ? 64 : 40;
    return NSMakeSize(mode == 0 ? 296 : 416, body + (themeId == 2 ? 14 : 0));
}
static NSRect barAtDrop(NSRect window) {
    NSSize size = collapsedSize();
    CGFloat y = expandedUp ? NSMinY(window)
        : NSMaxY(window) + (themeId == 2 ? 14 : 0) - size.height;
    return NSMakeRect(NSMinX(window), y, size.width, size.height);
}
static void syncExpandedLayout(BOOL resizeEditor);
static NSRect visibleScreenForBar(NSRect bar) {
    NSRect visible=(panel.screen ?: NSScreen.mainScreen).visibleFrame;
    for(NSScreen *candidate in NSScreen.screens)
        if(NSPointInRect(NSMakePoint(NSMidX(bar),NSMidY(bar)),candidate.frame)) return candidate.visibleFrame;
    return visible;
}
static NSRect miniFrameForBar(NSRect bar, NSRect screen) {
    NSRect circle = NSMakeRect(NSMinX(bar), idleMiniUp ? NSMinY(bar) : NSMaxY(bar)-idleDiameter,
                               idleDiameter, idleDiameter);
    return constrainFrame(circle, screen);
}
// Keep one level across the Pacer -> Codex handoff, including manual folds.
// The window server can raise Codex before the activation notification arrives.
static BOOL dockForeground;
static BOOL isDockApp(NSString *bundle) {
    return [bundle isEqualToString:@"com.openai.codex"] ||
           [bundle isEqualToString:NSBundle.mainBundle.bundleIdentifier];
}
static void syncCollectionBehavior(void) {
    if (!panel) return;
    BOOL hostOnScreen = fixtureMode || !NSIsEmptyRect(usableHost(targetFrame));
    NSWindowCollectionBehavior behavior = NSWindowCollectionBehaviorFullScreenAuxiliary;
    if (top) {
        behavior |= NSWindowCollectionBehaviorCanJoinAllSpaces;
    } else if (expanded && !hostOnScreen && (NSApp.active || presenting) && !testing && !fixtureMode) {
        behavior |= NSWindowCollectionBehaviorMoveToActiveSpace;
    }
    if (panel.collectionBehavior != behavior) {
        panel.collectionBehavior = behavior;
    }
}
static void syncPanelLevel(void) {
    syncCollectionBehavior();
    NSWindowLevel level = NSFloatingWindowLevel;
    if (fixtureMode || !NSIsEmptyRect(targetFrame))
        level = dockForeground ? NSNormalWindowLevel + 1 : NSNormalWindowLevel;
    if (panel.level != level) {
        panel.level = level;
        targetNeedsOrdering = YES;
    }
}
static void syncPanelOrder(void) {
    if (!targetNeedsOrdering || panel.level != NSNormalWindowLevel || targetWindowNumber <= 0 ||
        !panel.visible || isFadingOut || panel.miniaturized || NSApp.hidden || !sessionActive || !screensAwake ||
        hidden || !data.ready || dragging || liveResizing) return;
    // Stay below foreground windows. Never activate Pacer to repair stacking.
    [panel orderWindow:NSWindowAbove relativeTo:targetWindowNumber];
    targetNeedsOrdering = NO;
}
static BOOL almostSameRect(NSRect a, NSRect b, CGFloat tol) {
    return fabs(NSMinX(a) - NSMinX(b)) <= tol && fabs(NSMinY(a) - NSMinY(b)) <= tol &&
           fabs(NSWidth(a) - NSWidth(b)) <= tol && fabs(NSHeight(a) - NSHeight(b)) <= tol;
}
static BOOL shouldAnimateVisibility(void) {
    return NSApp.isRunning && !testing &&
        !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
}
static void orderPanelInForShow(void) {
    if (panel.level == NSNormalWindowLevel && targetWindowNumber > 0 && !dockForeground) {
        [panel orderWindow:NSWindowAbove relativeTo:targetWindowNumber];
        targetNeedsOrdering = NO;
    } else {
        [panel orderFront:nil];
        targetNeedsOrdering = YES;
    }
}
static void hidePanelSmoothly(void) {
    if (!panel) return;
    if (!shouldAnimateVisibility() || !panel.visible || (!testing && !fixtureMode && !panel.onActiveSpace)) {
        visibilitySeq++;
        isFadingOut = NO;
        isFadingIn = NO;
        if (panel.contentView.layer) panel.contentView.layer.transform = CATransform3DIdentity;
        panel.alphaValue = 1.0;
        [panel orderOut:nil];
        return;
    }
    if (isFadingOut) return;
    isFadingOut = YES;
    isFadingIn = NO;
    NSUInteger seq = ++visibilitySeq;
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.16;
        ctx.timingFunction = [CAMediaTimingFunction functionWithControlPoints:0.35f :0.0f :0.75f :1.0f];
        panel.animator.alphaValue = 0.0;
    } completionHandler:^{
        if (seq != visibilitySeq) return;
        isFadingOut = NO;
        [panel orderOut:nil];
        panel.alphaValue = 1.0;
    }];
}
static void showPanelSmoothly(NSRect finalFrame) {
    if (!panel || panel.miniaturized || NSApp.hidden) return;
    if (!panel.visible && !isFadingOut) {
        if (!NSEqualRects(panel.frame, finalFrame)) {
            applyingFrame = YES;
            [panel setFrame:finalFrame display:NO];
            applyingFrame = NO;
        }
        if (!shouldAnimateVisibility()) {
            visibilitySeq++;
            isFadingOut = NO;
            isFadingIn = NO;
            panel.alphaValue = 1.0;
            orderPanelInForShow();
            return;
        }
        visibilitySeq++;
        NSUInteger seq = visibilitySeq;
        isFadingOut = NO;
        isFadingIn = YES;
        fadeTargetFrame = finalFrame;
        panel.alphaValue = 0.0;
        orderPanelInForShow();
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.16;
            ctx.timingFunction = [CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut];
            panel.animator.alphaValue = 1.0;
        } completionHandler:^{
            if (seq != visibilitySeq) return;
            isFadingIn = NO;
            [panel invalidateShadow];
        }];
    } else if (isFadingOut) {
        visibilitySeq++;
        NSUInteger seq = visibilitySeq;
        isFadingOut = NO;
        isFadingIn = YES;
        fadeTargetFrame = finalFrame;
        if (!NSEqualRects(panel.frame, finalFrame)) {
            applyingFrame = YES;
            [panel setFrame:finalFrame display:YES];
            applyingFrame = NO;
        }
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.16;
            ctx.timingFunction = [CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut];
            panel.animator.alphaValue = 1.0;
        } completionHandler:^{
            if (seq != visibilitySeq) return;
            isFadingIn = NO;
            [panel invalidateShadow];
        }];
    }
}
static void renderCurrent(void) {
    if(!panel)return;
    syncStatusItemIcon();
    BOOL hostVisible = fixtureMode || !NSIsEmptyRect(targetFrame);
    // Detaching changes the position only. Visibility still follows Codex.
    BOOL barVisible = data.ready && !hidden && (top || hostVisible);
    // A deliberate Dock open must still expose settings without a host.
    BOOL standalonePanel = expanded && (NSApp.active || presenting || testing || fixtureMode);
    BOOL show = (barVisible || standalonePanel) && sessionActive && screensAwake;
    // Loss of visibility, account, or the option resets the idle presentation.
    // Restore the actual full frame before normal visibility/layout handling.
    if ((idleMinimized || idleMorphing) && ((!idleMiniEnabled && idleMinimized) || !show || expanded || !data.ready || hidden || panel.miniaturized || NSApp.hidden)) {
        stopIdleMorph();
        idleMinimized = NO;
        idleBlend = 0;
        idleHoverGrace = NSZeroRect;
        miniView.hidden = YES;
        panel.minSize = NSMakeSize(1,1);
        panel.maxSize = NSMakeSize(10000,10000);
        applyingFrame = YES;
        [panel setFrame:restingFrame display:NO];
        applyingFrame = NO;
    }
    if (!show) hidePanelSmoothly();
    syncPanelLevel();
    syncLocaleStrings();
    if(!data.ready){summary.title=langId==1?@"Unavailable":@"暂不可用";summary.toolTip=summary.accessibilityHelp=nil;summary.accessibilityLabel=summary.title;detail.stringValue=@"";if(!expanded)return;}
    if (!show && isFadingOut) return;
    double min=MIN(data.five,data.week);
    NSString *fiveStr = percent(data.five);
    NSString *weekStr = percent(data.week);
    NSString *modeWord = langId == 1 ? (used ? @"used" : @"left") : (used ? @"已用" : @"剩余");
    NSString *guardWord = langId == 1 ? @" · Guarded" : @" · 已保护";
    NSString *attnWord = langId == 1 ? @" · Check" : @" · 需核对";
    NSString *status=[NSString stringWithFormat:@"%@%@%@",level(min),data.guard?guardWord:@"",data.attention?attnWord:@""];
    if (data.stale) status = langId ? @"Stale" : @"已过期";
    NSMutableString *text=langId == 1
        ? [NSMutableString stringWithFormat:@"5h %@  ·  Wk %@  %@",fiveStr,weekStr,modeWord]
        : [NSMutableString stringWithFormat:@"5h %@  ·  周 %@  %@",fiveStr,weekStr,modeWord];
    if(mode>0 && !data.stale){
        if (langId == 1) [text appendFormat:@"  │  %d queued",data.wait];
        else [text appendFormat:@"  │  待发 %d",data.wait];
    }
    [text appendFormat:@"  %@",status];

    NSMutableAttributedString *attr = [[NSMutableAttributedString alloc] initWithString:text attributes:@{
        NSFontAttributeName: [NSFont monospacedDigitSystemFontOfSize:12.5 weight:NSFontWeightMedium],
        NSForegroundColorAttributeName: themeMuted(),
    }];
    NSRange fiveRange = [text rangeOfString:fiveStr options:0 range:NSMakeRange(3, text.length - 3)];
    if (fiveRange.location != NSNotFound) {
        [attr addAttributes:@{
            NSFontAttributeName: [NSFont monospacedDigitSystemFontOfSize:13.0 weight:NSFontWeightSemibold],
            NSForegroundColorAttributeName: pctColor(data.five),
        } range:fiveRange];
    }
    NSUInteger weekSearchStart = fiveRange.location != NSNotFound ? NSMaxRange(fiveRange) : 0;
    NSRange weekRange = [text rangeOfString:weekStr options:0 range:NSMakeRange(weekSearchStart, text.length - weekSearchStart)];
    if (weekRange.location != NSNotFound) {
        [attr addAttributes:@{
            NSFontAttributeName: [NSFont monospacedDigitSystemFontOfSize:13.0 weight:NSFontWeightSemibold],
            NSForegroundColorAttributeName: pctColor(data.week),
        } range:weekRange];
    }
    if (mode > 0) {
        NSString *waitNum = [NSString stringWithFormat:@"%d", data.wait];
        NSRange waitPrefix = [text rangeOfString:(langId == 1 ? @"│  " : @"待发 ")];
        if (waitPrefix.location != NSNotFound) {
            NSRange numRange = NSMakeRange(NSMaxRange(waitPrefix), waitNum.length);
            if (NSMaxRange(numRange) <= text.length) {
                [attr addAttributes:@{
                    NSFontAttributeName: [NSFont monospacedDigitSystemFontOfSize:12.5 weight:NSFontWeightSemibold],
                    NSForegroundColorAttributeName: data.wait > 0 ? themeInk() : themeMuted(),
                } range:numRange];
            }
        }
    }
    NSRange statusRange = [text rangeOfString:status options:NSBackwardsSearch];
    if (statusRange.location != NSNotFound) {
        [attr addAttributes:@{
            NSFontAttributeName: [NSFont systemFontOfSize:11.5 weight:NSFontWeightSemibold],
            NSForegroundColorAttributeName: statusColor(min, data.guard != 0, data.stale || data.attention),
        } range:statusRange];
    }

    summary.title=text;
    summary.attributedTitle=attr;
    summary.accessibilityLabel=text;
    NSString *tip=langId == 1
        ? [NSString stringWithFormat:@"5h resets %@; Weekly resets %@. Next %@. %@. Updated %@.",stamp(data.freset),stamp(data.wreset),data.next?stamp(data.next):@"none",status,stamp(data.updated)]
        : [NSString stringWithFormat:@"5h 重置 %@；周重置 %@。下一项 %@。%@。最后更新 %@。",stamp(data.freset),stamp(data.wreset),data.next?stamp(data.next):@"无",status,stamp(data.updated)];
    if (data.stale) tip = [NSString stringWithFormat:langId ? @"Stale quota. Last updated %@. Sending paused. Open for details." : @"额度已过期。上次更新 %@。已暂停发送，展开查看原因。", stamp(data.updated)];
    summary.toolTip=tip;summary.accessibilityHelp=tip;panel.title=langId == 1 ? @"Codex Pacer · Quota" : @"Codex Pacer · 额度";
    if (!data.ready) {
        summary.title = @"Codex Pacer";
        summary.accessibilityLabel = summary.title;
        summary.toolTip = summary.accessibilityHelp = nil;
    }
    BOOL detailed = mode==2 && data.ready;
    detail.hidden = !detailed;
    detail.textColor = themeMuted();
    detail.alignment = NSTextAlignmentCenter;
    BOOL plusBlocked = data.stale || (editingCompose && expanded);
    plus.hidden = (mode==0 && !expanded) || !data.ready;
    plus.enabled = !plusBlocked;
    plus.toolTip = langId == 1
        ? (plusBlocked ? @"Editing scheduled message" : @"New scheduled message")
        : (plusBlocked ? @"正在编辑定时消息" : @"新建定时任务");
    if (data.stale) plus.toolTip = tip;
    plus.accessibilityLabel = langId == 1 ? @"New task" : @"新建任务";
    plus.alphaValue = plusBlocked ? 0.34 : 1.0;
    summary.hidden = NO;

    CGFloat topPad = themeTopPad();
    CGFloat barBodyHeight = detailed ? 64 : 40;
    CGFloat barHeight = barBodyHeight + topPad;
    CGFloat restingW = mode==0 && !expanded ? 296 : 416;
    CGFloat restingH = barHeight;
    NSRect base = (expanded || idleMinimized || idleMorphing) ? restingFrame : panel.frame;
    NSRect host = data.ready ? usableHost(targetFrame) : NSZeroRect;
    BOOL rebased = NO;
    if (anchor.edge && !NSIsEmptyRect(host) && !dragging && !liveResizing && !dragSettling) {
        if (pendingDockRebase) {
            // The user moved us while the host was hidden. Follow its future
            // movement from this visible drop, never jump to an old offset.
            anchor = anchorForBar(host, base, anchor.edge);
            pendingDockRebase = NO;
            rebased = YES;
        }
        base = docked(host, collapsedSize(), anchor);
    }
    NSRect screen = visibleScreenForBar(base);
    BOOL upNow = expanded ? expandedUp : shouldExpandUp(base, host, screen);
    if (expanded) expandedUp = upNow;

    NSString *foldSym = upNow
        ? (expanded ? @"chevron.down" : @"chevron.up")
        : (expanded ? @"chevron.up" : @"chevron.down");
    foldButton.title = expanded ? (upNow ? @"⌄" : @"⌃") : (upNow ? @"⌃" : @"⌄");
    foldButton.toolTip = langId == 1 ? (expanded ? @"Collapse panel" : @"Expand panel") : (expanded ? @"收起面板" : @"展开面板");
    foldButton.accessibilityLabel = foldButton.toolTip;
    styleSymbol(plus, @"plus", 13.0, NSFontWeightMedium, (editingCompose && expanded) ? themeMuted() : themeInk());
    styleSymbol(foldButton, foldSym, 11.5, NSFontWeightSemibold, themeMuted());
    followItem.title = langId == 1
        ? (anchor.edge ? @"Detach" : @"Resume following (in place)")
        : (anchor.edge ? @"解除吸附" : @"恢复吸附（原位）");
    foldItem.title = foldButton.toolTip;
    if (detailed) updateResetDetail((long long)NSDate.date.timeIntervalSince1970);

    CGFloat editorW = customWidth > 0 ? MAX(360, MIN(NSWidth(screen), customWidth)) : restingW;
    CGFloat editorH = MAX(340, MIN(NSHeight(screen) - barHeight, customEditorHeight > 0 ? customEditorHeight : 548));
    CGFloat width = expanded ? editorW : restingW;
    CGFloat height = expanded ? MIN(NSHeight(screen), barHeight + editorH) : restingH;
    NSRect frame;
    if (expanded && upNow) {
        frame = NSMakeRect(NSMinX(base), NSMinY(base), width, height);
    } else {
        CGFloat anchorTop = NSMaxY(base) - ((themeId == 2 && expanded) ? 14.0 : 0.0);
        frame = NSMakeRect(NSMinX(base), anchorTop - height, width, height);
    }
    // Clamp the intended frame before applying it, so enlarging a bar near
    // the screen edge never briefly moves it outside the visible work area.
    frame = constrainFrame(frame, screen);
    if (idleMinimized || idleMorphing) restingFrame = frame;
    if (idleMinimized) {
        frame = miniFrameForBar(frame, screen);
        width = NSWidth(frame);
        height = NSHeight(frame);
    }
    CGFloat bw = themeId == 3 ? 1.5 : 1.0;
    CGFloat radius = expanded
        ? (themeId == 0 || themeId == 4 ? 10.0 : themeId == 3 ? 8.0 : 12.0)
        : (detailed ? (themeId == 3 ? 8.0 : 12.0) : (themeId == 0 || themeId == 4 ? 8.0 : themeId == 3 ? 6.0 : 20.0));
    if (cardView && cardView.layer) {
        cardView.layer.backgroundColor = themeBg().CGColor;
        cardView.layer.borderColor = themeBorder().CGColor;
        cardView.layer.borderWidth = bw;
        if (!idleMorphing) cardView.layer.cornerRadius = radius;
    }
    applyWebViewTheme(editor, themeBg());
    if (idleMorphing && !expanded) {
        if (idleAnimate && show && panel.visible && !testing && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion) {
            // Keep the canonical bar and retarget the animation without jumping
            // to its endpoint during host, gauge or preference refreshes.
            animateIdleTo(frame);
        } else {
            stopIdleMorph();
            idleBlend=idleMinimized?1:0;
            panel.minSize=NSMakeSize(1,1);panel.maxSize=NSMakeSize(10000,10000);
            applyingFrame=YES;
            [panel setFrame:frame display:NO];
            applyingFrame=NO;
        }
    } else if (!dragging && !liveResizing && !dragSettling && !NSEqualRects(panel.frame,frame) &&
        !(isFadingIn && almostSameRect(frame, fadeTargetFrame, 1.0))) {
        if (isFadingIn) {
            visibilitySeq++;
            isFadingIn = NO;
        }
        BOOL transition = (NSHeight(panel.frame) > barHeight + 20) != expanded;
        BOOL animate = transition && show && panel.visible && !testing &&
            !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
        CGFloat targetOffset = MAX(0, height - barHeight);
        if (expanded && transition) {
            animTargetEditorW = MAX(1.0, width - bw * 2.0);
            animTargetEditorH = targetOffset;
            editor.autoresizingMask = NSViewNotSizable;
            if (editorClip) {
                CGFloat curW = NSWidth(panel.frame);
                editorClip.frame = upNow ? NSMakeRect(0, barBodyHeight, curW, 0) : NSMakeRect(0, 0, curW, 0);
                editorClip.hidden = NO;
            }
            editor.frame = NSMakeRect(bw, upNow ? 0 : (bw - animTargetEditorH), animTargetEditorW, MAX(1.0, animTargetEditorH - bw));
            editor.wantsLayer = YES;
            editor.layer.cornerRadius = MAX(0.0, radius - bw);
            editor.layer.maskedCorners = upNow
                ? (kCALayerMinXMaxYCorner | kCALayerMaxXMaxYCorner)
                : (kCALayerMinXMinYCorner | kCALayerMaxXMinYCorner);
            editor.layer.masksToBounds = YES;
            editor.hidden = NO;
        } else if (!expanded && transition) {
            animTargetEditorW = MAX(1.0, NSWidth(panel.frame) - bw * 2.0);
            animTargetEditorH = MAX(0, NSHeight(panel.frame) - barHeight);
            editor.autoresizingMask = NSViewNotSizable;
        }
        applyingFrame = YES;
        transitioning = transition;
        panel.minSize = NSMakeSize(1, 1);
        panel.maxSize = NSMakeSize(10000, 10000);
        [panel setFrame:frame display:YES animate:animate];
        transitioning = NO;
        applyingFrame = NO;
    }
    if (idleMorphing) {
        panel.minSize=NSMakeSize(1,1);panel.maxSize=NSMakeSize(10000,10000);
    } else if (expanded) {
        panel.minSize = NSMakeSize(360, barHeight + 340);
        panel.maxSize = NSMakeSize(MIN(960, NSWidth(screen)), NSHeight(screen));
    } else {
        panel.minSize = NSMakeSize(width, height);
        panel.maxSize = NSMakeSize(width, height);
    }
    if (!expanded && !dragging && !idleMorphing) constrain();
    // The host can move while the editor is expanded. Keep the fallback bar
    // in sync with the actual displayed frame, not its pre-expansion position.
    if (expanded && anchor.edge && !NSIsEmptyRect(host) && !dragging && !liveResizing && !dragSettling)
        restingFrame = barAtDrop(panel.frame);
    syncExpandedLayout(expanded);
    if (mascotView) {
        mascotView.hidden = (idleMinimized && !idleMorphing) || !data.ready;
        [mascotView setNeedsDisplay:YES];
    }
    if (resizeGrip) {
        resizeGrip.hidden = !expanded;
        [resizeGrip setNeedsDisplay:YES];
    }
    [knob setNeedsDisplay:YES];
    if (show && (!testing || expanded)) {
        if (panel.visible && !panel.onActiveSpace && !top && !testing && !fixtureMode) {
            [panel orderOut:nil];
        }
        showPanelSmoothly(panel.frame);
    }
    if (show) syncPanelOrder();
    if (rebased) save();
}
// The same native window and a single continuous surface are animated from
// their current visible geometry. No completion block can outlive a reversal.
static CGFloat softStep(CGFloat p) { p=unit(p); return p*p*(3-2*p); }
static void stopIdleMorph(void) {
    [idleMorphTimer invalidate]; idleMorphTimer=nil;
    idleMorphing=NO; idleAnimate=NO;
}
static NSRect mixRect(NSRect a, NSRect b, CGFloat t) {
    return NSMakeRect(NSMinX(a)+(NSMinX(b)-NSMinX(a))*t, NSMinY(a)+(NSMinY(b)-NSMinY(a))*t,
        NSWidth(a)+(NSWidth(b)-NSWidth(a))*t, NSHeight(a)+(NSHeight(b)-NSHeight(a))*t);
}
static void advanceIdleMorph(CFTimeInterval now) {
    if (!idleMorphing || !idleMorphTimer) return;
    CGFloat fraction=unit((now-idleMorphStart)/idleMorphDuration);
    CGFloat eased=softStep(fraction);
    NSRect frame=fraction>=1 ? idleToFrame : mixRect(idleFromFrame,idleToFrame,eased);
    idleBlend=fraction>=1 ? idleToBlend : idleFromBlend+(idleToBlend-idleFromBlend)*eased;
    [CATransaction begin]; [CATransaction setDisableActions:YES];
    applyingFrame=YES;
    [panel setFrame:frame display:NO];
    applyingFrame=NO;
    if (fraction>=1) {
        stopIdleMorph();
        panel.minSize=frame.size;panel.maxSize=frame.size;
    }
    syncExpandedLayout(YES);
    [panel.contentView displayIfNeeded];
    [CATransaction commit];
    if (fraction>=1) {
        [panel invalidateShadow];
        scheduleIdleCheck();
    }
}
static void animateIdleTo(NSRect target) {
    CGFloat destination=idleMinimized?1:0;
    CFTimeInterval now=CACurrentMediaTime();
    if (idleMorphTimer && idleToBlend==destination) {
        if (NSEqualRects(target,idleToFrame)) return;
        if (NSEqualSizes(target.size,idleToFrame.size)) {
            // The host translated during the morph: translate both endpoints
            // by its delta without restarting the size/content transition.
            CGFloat dx=NSMinX(target)-NSMinX(idleToFrame),dy=NSMinY(target)-NSMinY(idleToFrame);
            idleFromFrame=NSOffsetRect(idleFromFrame,dx,dy);idleToFrame=target;
            advanceIdleMorph(now);return;
        }
    }
    [idleMorphTimer invalidate];idleMorphTimer=nil;
    idleFromFrame=panel.frame; idleToFrame=target;
    idleFromBlend=idleBlend; idleToBlend=destination;
    idleMorphStart=now;
    CGFloat travel=MAX(fabs(idleToBlend-idleFromBlend),MIN(1.0,fabs(NSWidth(target)-NSWidth(panel.frame))/300.0));
    if(travel<.0001&&NSEqualRects(target,panel.frame)){
        idleBlend=destination;stopIdleMorph();syncExpandedLayout(YES);return;
    }
    idleMorphDuration=MAX(.075,idleMorphSeconds*travel);
    panel.minSize=NSMakeSize(1,1);panel.maxSize=NSMakeSize(10000,10000);
    idleMorphTimer=[NSTimer timerWithTimeInterval:1.0/60 repeats:YES block:^(NSTimer *t){
        if(t==idleMorphTimer)advanceIdleMorph(CACurrentMediaTime());
    }];
    [NSRunLoop.mainRunLoop addTimer:idleMorphTimer forMode:NSRunLoopCommonModes];
    // Keep the first interpolated frame identical to the already visible
    // frame; the timer performs the remaining eased frames.
    advanceIdleMorph(now);
}
static void setIdleMinimized(BOOL mini, BOOL animate) {
    if (!panel || (idleMinimized == mini && (!idleMorphing || animate))) return;
    if (mini && !idleMorphing) {
        restingFrame = panel.frame;
        idleMiniUp = anchor.edge == 3 || (!anchor.edge && shouldExpandUp(restingFrame, usableHost(targetFrame), visibleScreenForBar(restingFrame)));
    }
    // Retain only the actual ring region as hover hysteresis. The ring is
    // taller than a standard bar, so its former lower arc may not be in the bar.
    idleHoverGrace = mini ? NSZeroRect : miniFrameForBar(restingFrame,visibleScreenForBar(restingFrame));
    idleMinimized = mini;
    idleMorphing = YES;
    idleAnimate = animate;
    renderCurrent();
    if (!idleMorphing) [panel invalidateShadow];
}
static BOOL idleEligible(void) {
    return idleMiniEnabled && panel && panel.visible && !panel.miniaturized && !NSApp.hidden &&
        data.ready && !hidden && (top || fixtureMode || !NSIsEmptyRect(targetFrame)) &&
        sessionActive && screensAwake && !expanded && !presenting && !dragging && !liveResizing &&
        !dragSettling && !transitioning && !idleMenuDepth && !isFadingIn && !isFadingOut;
}
// Presentation changes immediately on a verified pointer transition. The
// arguments are injectable so the native fixture needs no actual mouse.
static void idleTick(BOOL eligible, BOOL hover, BOOL busy) {
    if (!idleMiniEnabled || !eligible || busy) return;
    setIdleMinimized(!hover, YES);
}
static BOOL capsuleHoverAt(NSPoint p, NSInteger frontWindow) {
    if (NSPointInRect(p,panel.frame)) return frontWindow == panel.windowNumber;
    // A ring is taller than the standard bar. If a pointer restored the
    // bar from its lower arc, do not oscillate while it stays in that area.
    if (NSIntersectsRect(idleHoverGrace,panel.frame) && NSPointInRect(p,idleHoverGrace)) return YES;
    idleHoverGrace=NSZeroRect;
    return NO;
}
static BOOL pointerOverCapsule(void) {
    NSPoint point=NSEvent.mouseLocation;
    NSInteger front=NSPointInRect(point,panel.frame) ? [NSWindow windowNumberAtPoint:point belowWindowWithWindowNumber:0] : 0;
    return capsuleHoverAt(point,front);
}
static void checkIdlePointer(void) {
    if (!idleTimer || testing) return;
    BOOL eligible = idleEligible();
    idleTick(eligible, eligible && pointerOverCapsule(), NSEvent.pressedMouseButtons != 0);
}
// Coalesce native tracking events after the current mouse/menu/resize event.
// This is a single main-queue turn, not an idle delay or pending timer.
static void scheduleIdleCheck(void) {
    if (!idleTimer || testing || idleCheckQueued) return;
    idleCheckQueued = YES;
    dispatch_async(dispatch_get_main_queue(), ^{
        idleCheckQueued = NO;
        checkIdlePointer();
    });
}
static void configureIdleTimer(void) {
    if (!idleMiniEnabled || testing) {
        [idleTimer invalidate]; idleTimer=nil;
        return;
    }
    if (!idleTimer) {
        // Fallback for windows moved/covered under a stationary pointer,
        // or release of a mouse button outside our window. Tracking normally
        // handles enter/exit immediately; this is not a countdown.
        idleTimer = [NSTimer timerWithTimeInterval:0.08 repeats:YES block:^(NSTimer *t){(void)t;checkIdlePointer();}];
        idleTimer.tolerance=.01;
        [NSRunLoop.mainRunLoop addTimer:idleTimer forMode:NSRunLoopCommonModes];
    }
    scheduleIdleCheck();
}
static void trackFrame(NSRect frame) {
    BOOL restore = !NSIsEmptyRect(frame) && (!panel.visible || isFadingOut) && !panel.miniaturized && !NSApp.hidden &&
        data.ready && !hidden && sessionActive && screensAwake && !testing;
    if (!NSEqualRects(frame, targetFrame) || restore) {
        targetFrame = frame;
        idleHoverGrace = NSZeroRect;
        renderCurrent();
        scheduleIdleCheck();
    } else {
        syncPanelLevel();
        syncPanelOrder();
    }
}
static void processPolledHost(NSRect raw, NSInteger wid) {
    if (NSIsEmptyRect(raw)) {
        pendingMorphWid = 0;
        pendingMorphFrame = NSZeroRect;
        morphTicks = 0;
        hostMinimizing = NO;
        hostSpaceSliding = NO;
        trackFrame(NSZeroRect);
        return;
    }
    // While Codex plays its Genie/Scale minimize warp, ignore transient bounding boxes
    // until it either vanishes or settles back on screen.
    if (hostMinimizing || hostSpaceSliding) {
        BOOL returnedToLast = (wid == lastStableHostWid && almostSameRect(raw, lastStableHostFrame, 2.0));
        BOOL settledNew = (wid == pendingMorphWid && almostSameRect(raw, pendingMorphFrame, 2.0));
        if (returnedToLast || settledNew) {
            hostMinimizing = NO;
            hostSpaceSliding = NO;
            pendingMorphWid = 0;
            pendingMorphFrame = NSZeroRect;
            lastStableHostWid = wid;
            lastStableHostFrame = raw;
            trackFrame(raw);
        } else {
            pendingMorphWid = wid;
            pendingMorphFrame = raw;
        }
        return;
    }
    // Restoring from minimized/hidden: wait until deminiaturize Genie settles before showing.
    if (NSIsEmptyRect(targetFrame)) {
        BOOL matchedLast = (!NSIsEmptyRect(lastStableHostFrame) && wid == lastStableHostWid &&
                            almostSameRect(raw, lastStableHostFrame, 2.0));
        BOOL settled = (wid == pendingMorphWid && almostSameRect(raw, pendingMorphFrame, 2.0));
        if (matchedLast || settled) {
            morphTicks = 0;
            pendingMorphWid = 0;
            pendingMorphFrame = NSZeroRect;
            lastStableHostWid = wid;
            lastStableHostFrame = raw;
            trackFrame(raw);
        } else {
            pendingMorphWid = wid;
            pendingMorphFrame = raw;
        }
        return;
    }
    // Visible host: detect Genie minimize warp or cross-screen Space slide with mouse up.
    if (wid == lastStableHostWid) {
        BOOL sizeChanged = fabs(NSWidth(raw) - NSWidth(lastStableHostFrame)) > 2.0 ||
                           fabs(NSHeight(raw) - NSHeight(lastStableHostFrame)) > 2.0;
        NSRect screenPrev = screenForHost(lastStableHostFrame);
        NSRect screenNow = screenForHost(raw);
        BOOL screenChanged = !NSIsEmptyRect(screenPrev) && !NSIsEmptyRect(screenNow) && !NSEqualRects(screenNow, screenPrev);
        BOOL offScreenSlide = !NSIsEmptyRect(screenPrev) &&
            (NSIsEmptyRect(screenNow) || NSWidth(NSIntersectionRect(raw, screenPrev)) < NSWidth(raw) * 0.5);
        if ((sizeChanged || screenChanged || offScreenSlide) && NSEvent.pressedMouseButtons == 0) {
            if (morphTicks == 0) {
                pendingMorphWid = wid;
                pendingMorphFrame = raw;
                morphTicks = 1;
                return;
            }
            if (almostSameRect(raw, pendingMorphFrame, 2.0)) {
                morphTicks = 0;
                pendingMorphWid = 0;
                pendingMorphFrame = NSZeroRect;
                lastStableHostFrame = raw;
                trackFrame(raw);
                return;
            }
            morphTicks = 0;
            pendingMorphWid = wid;
            pendingMorphFrame = raw;
            if (sizeChanged) {
                hostMinimizing = YES;
                trackFrame(NSZeroRect);
            } else {
                // Keep the Space-bound capsule anchored to Codex's Space while Space A slides off.
                hostSpaceSliding = YES;
            }
            return;
        }
    }
    morphTicks = 0;
    pendingMorphWid = 0;
    pendingMorphFrame = NSZeroRect;
    lastStableHostWid = wid;
    lastStableHostFrame = raw;
    trackFrame(raw);
}
static void readHostFrame(void) {
    if (!fixtureMode && !testing && data.ready && !dragging) {
        if (hostSpaceSliding) return;
        if (hostMinimizing) {
            targetFrame = NSZeroRect;
            return;
        }
        NSRect raw = codexFrame(panel.windowNumber);
        if (!panel.visible && NSIsEmptyRect(targetFrame) && !NSIsEmptyRect(raw) &&
            !NSIsEmptyRect(lastStableHostFrame) && !almostSameRect(raw, lastStableHostFrame, 2.0)) {
            return;
        }
        targetFrame = raw;
    }
}
static void render(void) {
    readHostFrame();
    renderCurrent();
}
static PacerAnchor anchorFromPreferences(NSDictionary *p) {
    NSInteger e = [p[@"edge"] integerValue];
    CGFloat ratio = [p[@"ratio"] doubleValue];
    CGFloat dx = [p[@"offsetX"] doubleValue], dy = [p[@"offsetY"] doubleValue];
    // Legacy preferences only stored the drag's vertical edge offset.
    return (PacerAnchor){(e==1||e==3)?e:(e==2||e==4)?1:0,
        isfinite(ratio) ? unit(ratio) : .5,
        isfinite(dy) ? (p[@"offsetX"] ? dy : MAX(-edgeRange,MIN(edgeRange,dy))) : 0,
        isfinite(dx) ? dx : 0};
}
static NSDictionary *capsulePreferences(void) {
    NSRect bar = (expanded || idleMinimized || idleMorphing) ? restingFrame : panel.frame;
    return @{@"idleMini":@(idleMiniEnabled),@"pendingDockRebase":@(pendingDockRebase),@"mode":@(mode),@"used":@(used),@"top":@(top),@"hidden":@(hidden),@"edge":@(anchor.edge),@"ratio":@(anchor.ratio),@"offsetY":@(anchor.offsetY),@"offsetX":@(anchor.offsetX),@"topLeft":NSStringFromPoint(NSMakePoint(NSMinX(bar), NSMaxY(bar))),@"customWidth":@(customWidth),@"customHeight":@(customEditorHeight),@"theme":@(themeId),@"lang":@(langId)};
}
static void save(void) {
    if (!ephemeral) [NSUserDefaults.standardUserDefaults setObject:capsulePreferences() forKey:domain];
}
// Change only the relation to an observable host, never the current screen
// position. A missing host defers the relation until it is observed again.
static void rebaseFollowAnchor(NSRect bar) {
    if (!anchor.edge) return;
    NSRect host = data.ready ? usableHost(targetFrame) : NSZeroRect;
    pendingDockRebase = NSIsEmptyRect(host);
    if (!pendingDockRebase) anchor = anchorForBar(host, bar, anchor.edge);
}
// A preference change is anchored to the window the user is looking at.
// Preserve the left edge and the bar's top (bottom for an upward-expanding
// panel), in BOTH directions of the attachment switch. Only screen fitting
// may move that anchor. A followed panel retains the newly saved offset.
static void renderPreferences(NSRect before, BOOL preservePosition) {
    readHostFrame();
    if (preservePosition && !dragging && !liveResizing) {
        NSSize size = collapsedSize();
        NSRect bar = expanded ? barAtDrop(before) : NSMakeRect(NSMinX(before),
            (anchor.edge == 3 || ((idleMinimized || idleMorphing) && idleMiniUp)) ? NSMinY(before) : NSMaxY(before) - size.height, size.width, size.height);
        if (expanded || idleMinimized || idleMorphing) restingFrame = bar;
        rebaseFollowAnchor(bar);
    }
    renderCurrent();
    if (preservePosition && !dragging && !liveResizing) {
        NSRect bar = expanded ? barAtDrop(panel.frame) : (idleMinimized || idleMorphing) ? restingFrame : panel.frame;
        if (expanded || idleMinimized || idleMorphing) restingFrame = bar;
        rebaseFollowAnchor(bar);
    }
    save();
}
@implementation PacerButton {
    BOOL _hovered;
    BOOL _pressed;
    BOOL _flashing;
    NSUInteger _flashSeq;
    CALayer *_pillLayer;
    NSTrackingArea *_trackArea;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)event { (void)event; return YES; }
- (void)ensurePillLayer {
    if (!self.enableFeedback) return;
    if (!self.wantsLayer) self.wantsLayer = YES;
    if (!_pillLayer) {
        _pillLayer = [CALayer layer];
        [self.layer insertSublayer:_pillLayer atIndex:0];
    }
    _pillLayer.frame = NSInsetRect(self.bounds, 4.0, 6.0);
    _pillLayer.cornerRadius = (themeId == 0 || themeId == 4) ? 6.0 : (themeId == 3 ? 4.0 : 8.0);
}
- (void)layout {
    [super layout];
    if (self.enableFeedback) [self syncFeedbackStyle];
}
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (_trackArea) {
        [self removeTrackingArea:_trackArea];
        _trackArea = nil;
    }
    if (!self.enableFeedback) return;
    _trackArea = [[NSTrackingArea alloc] initWithRect:NSZeroRect
                                              options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                                owner:self
                                             userInfo:nil];
    [self addTrackingArea:_trackArea];
}
- (void)mouseEntered:(NSEvent *)event {
    [super mouseEntered:event];
    if (!self.enableFeedback || !self.enabled) return;
    _hovered = YES;
    [self syncFeedbackStyle];
}
- (void)mouseExited:(NSEvent *)event {
    [super mouseExited:event];
    if (!self.enableFeedback) return;
    _hovered = NO;
    [self syncFeedbackStyle];
}
- (void)mouseDown:(NSEvent *)event {
    if (!self.enableFeedback || !self.enabled) {
        [super mouseDown:event];
        return;
    }
    _pressed = YES;
    [self syncFeedbackStyle];
    [super mouseDown:event];
    _pressed = NO;
    [self syncFeedbackStyle];
}
- (void)flashConfirm {
    if (!self.enableFeedback || !self.accentFlashOnClick) return;
    NSUInteger seq = ++_flashSeq;
    _flashing = YES;
    [self syncFeedbackStyle];
    if (testing || !NSApp.isRunning) {
        _flashing = NO;
        [self syncFeedbackStyle];
        return;
    }
    __weak PacerButton *weakSelf = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.24 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        PacerButton *strongSelf = weakSelf;
        if (!strongSelf || strongSelf->_flashSeq != seq) return;
        strongSelf->_flashing = NO;
        [strongSelf syncFeedbackStyle];
    });
}
- (void)syncFeedbackStyle {
    if (!self.enableFeedback) return;
    [self ensurePillLayer];
    if (!self.enabled) {
        _hovered = NO;
        _pressed = NO;
        _flashing = NO;
    }
    BOOL light = (themeId == 1 || themeId == 2 || themeId == 3);
    NSColor *bg = NSColor.clearColor;
    NSColor *border = NSColor.clearColor;
    CGFloat bw = 0.0;
    NSColor *tint = self.restTintColor ?: themeInk();
    if (_flashing) {
        bg = [themeAccent() colorWithAlphaComponent:(light ? 0.22 : 0.28)];
        border = [themeAccent() colorWithAlphaComponent:(themeId == 3 ? 0.90 : 0.45)];
        bw = 1.0;
        tint = themeAccent();
    } else if (_pressed) {
        bg = [themeInk() colorWithAlphaComponent:(light ? 0.14 : 0.18)];
        border = (themeId == 3) ? [themeInk() colorWithAlphaComponent:0.45] : NSColor.clearColor;
        bw = (themeId == 3) ? 1.0 : 0.0;
        tint = self.accentFlashOnClick ? themeAccent() : themeInk();
    } else if (_hovered) {
        bg = [themeInk() colorWithAlphaComponent:(light ? 0.06 : 0.09)];
        border = (themeId == 3) ? [themeInk() colorWithAlphaComponent:0.25] : NSColor.clearColor;
        bw = (themeId == 3) ? 1.0 : 0.0;
    }
    BOOL animate = shouldAnimateVisibility();
    [CATransaction begin];
    [CATransaction setDisableActions:!animate];
    [CATransaction setAnimationDuration:(_pressed ? 0.08 : 0.18)];
    [CATransaction setAnimationTimingFunction:[CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut]];
    _pillLayer.backgroundColor = bg.CGColor;
    _pillLayer.borderColor = border.CGColor;
    _pillLayer.borderWidth = bw;
    if (self.layer) {
        if (_pressed && animate) {
            CGFloat w = NSWidth(self.bounds), h = NSHeight(self.bounds);
            CATransform3D t = CATransform3DMakeTranslation(w * 0.5, h * 0.5, 0.0);
            t = CATransform3DScale(t, 0.88, 0.88, 1.0);
            self.layer.transform = CATransform3DTranslate(t, -w * 0.5, -h * 0.5, 0.0);
        } else {
            self.layer.transform = CATransform3DIdentity;
        }
    }
    [CATransaction commit];
    self.contentTintColor = tint;
}
@end
// Track in screen coordinates so moving the panel does not move the reference
// point. Include the final mouse-up even if AppKit coalesced the drag events.
static NSPoint startMouse, startOrigin;
static BOOL moved;
static NSInteger dragSnapEdge;
static CFTimeInterval dragSnapStartTime, dragSnapDuration;
static CGFloat dragSnapStartY, dragSnapTargetY;
static NSTimer *dragSnapTimer;
static const CGFloat innerSnapRange = 18.0;
static const CGFloat innerUnsnapRange = 20.0;
static const CFTimeInterval innerSnapDuration = 0.26;
static const CFTimeInterval innerUnsnapDuration = 0.12;
static void stopDragSnapTimer(void) {
    dragSettling = NO;
    dragSnapStartTime = 0.0;
    if (dragSnapTimer) {
        [dragSnapTimer invalidate];
        dragSnapTimer = nil;
    }
}
static NSInteger innerEdgeSnap(NSRect host, NSRect rawBar, NSPoint *deltaY, NSInteger currentSnapEdge) {
    if (deltaY) *deltaY = NSZeroPoint;
    if (NSIsEmptyRect(host) || NSMinX(rawBar) < NSMinX(host) || NSMaxX(rawBar) > NSMaxX(host)) return 0;
    CGFloat topLimit = (currentSnapEdge == 1) ? innerUnsnapRange : innerSnapRange;
    CGFloat topGap = NSMaxY(host) - NSMaxY(rawBar);
    if (topGap >= 0.0 && topGap <= topLimit) {
        if (deltaY) *deltaY = NSMakePoint(0.0, topGap);
        return 1;
    }
    CGFloat bottomLimit = (currentSnapEdge == 3) ? innerUnsnapRange : innerSnapRange;
    CGFloat bottomGap = NSMinY(rawBar) - NSMinY(host);
    if (bottomGap >= 0.0 && bottomGap <= bottomLimit) {
        if (deltaY) *deltaY = NSMakePoint(0.0, -bottomGap);
        return 3;
    }
    return 0;
}
static void updateDragSnapVisual(NSInteger snapEdge, NSInteger prevSnapEdge) {
    if (!cardView || !cardView.layer) return;
    CGFloat bw = themeId == 3 ? 1.5 : 1.0;
    [CATransaction begin];
    [CATransaction setDisableActions:!shouldAnimateVisibility()];
    [CATransaction setAnimationDuration:0.22];
    [CATransaction setAnimationTimingFunction:[CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut]];
    if (snapEdge != 0) {
        cardView.layer.borderColor = themeAccent().CGColor;
        cardView.layer.borderWidth = bw + 0.5;
    } else {
        cardView.layer.borderColor = themeBorder().CGColor;
        cardView.layer.borderWidth = bw;
    }
    [CATransaction commit];
    if (snapEdge != 0 && snapEdge != prevSnapEdge && !testing && NSApp.isRunning) {
        [NSHapticFeedbackManager.defaultPerformer performFeedbackPattern:NSHapticFeedbackPatternAlignment
                                                         performanceTime:NSHapticFeedbackPerformanceTimeNow];
    }
}
static void ensureDragSnapTimer(void) {
    if (dragSnapTimer || !shouldAnimateVisibility()) return;
    dragSnapTimer = [NSTimer timerWithTimeInterval:(1.0 / 60.0) repeats:YES block:^(NSTimer *t) {
        if ((!dragging && !dragSettling) || dragSnapStartTime <= 0.0 || dragSnapDuration <= 0.0) {
            dragSettling = NO;
            dragSnapStartTime = 0.0;
            [t invalidate];
            if (dragSnapTimer == t) dragSnapTimer = nil;
            return;
        }
        double p = (CACurrentMediaTime() - dragSnapStartTime) / dragSnapDuration;
        if (p >= 1.0) {
            [panel setFrameOrigin:NSMakePoint(NSMinX(panel.frame), dragSnapTargetY)];
            dragSettling = NO;
            dragSnapStartTime = 0.0;
            [t invalidate];
            if (dragSnapTimer == t) dragSnapTimer = nil;
            return;
        }
        double eased = 1.0 - pow(1.0 - p, 3.0);
        CGFloat y = dragSnapStartY + (dragSnapTargetY - dragSnapStartY) * eased;
        [panel setFrameOrigin:NSMakePoint(NSMinX(panel.frame), y)];
    }];
    [NSRunLoop.mainRunLoop addTimer:dragSnapTimer forMode:NSRunLoopCommonModes];
}
static void beginDrag(NSEvent *event) {
    NSPoint down=[panel convertPointToScreen:event.locationInWindow];
    if(idleMinimized||idleMorphing)setIdleMinimized(NO,NO);
    idleHoverGrace=NSZeroRect;
    stopDragSnapTimer();
    dragging = YES;
    moved = NO;
    dragSnapDuration = innerSnapDuration;
    NSRect startBar = expanded ? barAtDrop(panel.frame) : panel.frame;
    dragSnapEdge = anchor.edge && data.ready ? innerEdgeSnap(usableHost(targetFrame), startBar, NULL, 0) : 0;
    startMouse = down;
    startOrigin = panel.frame.origin;
}
static void applyDrag(NSEvent *event, BOOL allowSnapAnim) {
    if (!dragging) return;
    NSPoint now = [panel convertPointToScreen:event.locationInWindow];
    CGFloat dx = now.x - startMouse.x, dy = now.y - startMouse.y;
    if (!moved && hypot(dx, dy) < 3) return;
    moved = YES;
    NSPoint targetOrigin = NSMakePoint(startOrigin.x + dx, startOrigin.y + dy);
    NSRect rawPanel = NSMakeRect(targetOrigin.x, targetOrigin.y, NSWidth(panel.frame), NSHeight(panel.frame));
    NSRect rawBar = expanded ? barAtDrop(rawPanel) : rawPanel;
    NSPoint snapOffset = NSZeroPoint;
    NSInteger nextSnapEdge = anchor.edge && data.ready ? innerEdgeSnap(usableHost(targetFrame), rawBar, &snapOffset, dragSnapEdge) : 0;
    targetOrigin.y += snapOffset.y;
    NSInteger prevSnapEdge = dragSnapEdge;
    dragSnapEdge = nextSnapEdge;
    updateDragSnapVisual(nextSnapEdge, prevSnapEdge);
    if (allowSnapAnim && nextSnapEdge != prevSnapEdge && shouldAnimateVisibility()) {
        dragSnapDuration = (nextSnapEdge != 0) ? innerSnapDuration : innerUnsnapDuration;
        dragSnapStartY = NSMinY(panel.frame);
        dragSnapTargetY = targetOrigin.y;
        dragSnapStartTime = CACurrentMediaTime();
        ensureDragSnapTimer();
    } else if (!allowSnapAnim) {
        stopDragSnapTimer();
    }
    if (allowSnapAnim && dragSnapStartTime > 0.0 && dragSnapDuration > 0.0 && shouldAnimateVisibility()) {
        dragSnapTargetY = targetOrigin.y;
        double p = (CACurrentMediaTime() - dragSnapStartTime) / dragSnapDuration;
        if (p < 1.0) {
            double eased = 1.0 - pow(1.0 - p, 3.0);
            targetOrigin.y = dragSnapStartY + (dragSnapTargetY - dragSnapStartY) * eased;
        } else {
            stopDragSnapTimer();
        }
    }
    [panel setFrameOrigin:targetOrigin];
}
static void moveDrag(NSEvent *event) {
    applyDrag(event, YES);
}
static BOOL endDrag(NSEvent *event) {
    if (!dragging) return NO;
    CGFloat preReleaseY = NSMinY(panel.frame);
    applyDrag(event, NO);
    dragging = NO;
    NSInteger finalSnapEdge = dragSnapEdge;
    dragSnapEdge = 0;
    if (!moved) { scheduleIdleCheck(); return YES; }
    constrain();
    NSRect dropped = expanded ? barAtDrop(panel.frame) : panel.frame;
    if (expanded) restingFrame = dropped;
    // Tracking pauses while dragging. Use one fresh host sample for both
    // the anchor and the first layout, even if the host moved meanwhile.
    readHostFrame();
    // Drag changes coordinates, not the user's follow preference. A freely
    // fixed bar never magnetically attaches, even at a Codex edge. A followed
    // bar can be moved far away, continuing to follow with its new offset.
    if (anchor.edge) {
        NSRect host = data.ready ? usableHost(targetFrame) : NSZeroRect;
        pendingDockRebase = NSIsEmptyRect(host);
        if (!pendingDockRebase) {
            PacerAnchor near = nearestEdge(host, dropped);
            anchor = anchorForBar(host, dropped, near.edge ? near.edge : anchor.edge);
        }
    }
    renderCurrent();
    CGFloat settledY = NSMinY(panel.frame);
    if (finalSnapEdge != 0 && shouldAnimateVisibility() && fabs(preReleaseY - settledY) > 0.5) {
        dragSettling = YES;
        dragSnapStartY = preReleaseY;
        dragSnapTargetY = settledY;
        dragSnapDuration = MAX(0.14, MIN(innerSnapDuration, innerSnapDuration * fabs(settledY - preReleaseY) / innerSnapRange));
        dragSnapStartTime = CACurrentMediaTime();
        [panel setFrameOrigin:NSMakePoint(NSMinX(panel.frame), preReleaseY)];
        ensureDragSnapTimer();
    }
    save();
    navigate(9);
    scheduleIdleCheck();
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
- (BOOL)mouseDownCanMoveWindow { return NO; }
- (void)mouseDown:(NSEvent *)event { beginDrag(event); }
- (void)mouseDragged:(NSEvent *)event { moveDrag(event); }
- (void)mouseUp:(NSEvent *)event { endDrag(event); }
- (void)resetCursorRects { [self addCursorRect:self.bounds cursor:NSCursor.openHandCursor]; }
- (void)drawRect:(NSRect)rect {
    (void)rect;
    [[themeMuted() colorWithAlphaComponent:0.55] setFill];
    for (int j = -1; j <= 1; j++)
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(8, NSMidY(self.bounds)-1.25+j*4.5, 2.5, 2.5)] fill];
}
@end
@interface PacerPassthroughLabel : NSTextField @end
@implementation PacerPassthroughLabel
- (NSView *)hitTest:(NSPoint)point { (void)point; return nil; }
@end
// The outer ring is the 5h window; the inner ring is the weekly window.
// Invalid and stale samples use a dashed track, never a zero percentage.
static double miniFraction(double value) {
    if (!isfinite(value) || value < 0 || value > 100 || data.stale) return -1;
    return (used ? 100-value : value)/100.0;
}
static NSString *miniCount(void) {
    return data.stale ? @"–" : [NSString stringWithFormat:@"%d",MAX(0,data.wait)];
}
static BOOL miniThemeIsDark(void) {
    return themeId == 0 || themeId == 4 || themeId == 5;
}
static NSColor *miniBaseColor(BOOL outer) {
    if (miniThemeIsDark()) return hex(outer ? 0x4FD1A5 : 0x7FA8E8, 1.0);
    return hex(outer ? 0x2D7D6B : 0x557BA3, 1.0);
}
static NSColor *miniQuotaColor(double quota, BOOL outer) {
    BOOL dark = miniThemeIsDark();
    if (quota <= 10) return hex(dark ? 0xF07171 : 0xC44545, 1.0);
    if (quota <= 20) return hex(dark ? 0xF5B041 : 0xC97B18, 1.0);
    return miniBaseColor(outer);
}
static void drawMiniRing(NSPoint center, CGFloat radius, CGFloat line, double quota, BOOL outer) {
    double fraction=miniFraction(quota);
    NSRect box=NSMakeRect(center.x-radius,center.y-radius,radius*2,radius*2);
    NSBezierPath *track=[NSBezierPath bezierPathWithOvalInRect:box];
    track.lineWidth=line;
    if (fraction < 0) {
        CGFloat dash[]={2.2,2.4}; [track setLineDash:dash count:2 phase:0];
        [[themeMuted() colorWithAlphaComponent:.72] setStroke]; [track stroke]; return;
    }
    CGFloat trackAlpha = miniThemeIsDark() ? 0.16 : 0.14;
    [[miniBaseColor(outer) colorWithAlphaComponent:trackAlpha] setStroke]; [track stroke];
    if (fraction==0) return;
    NSBezierPath *fill;
    if(fraction>=1) fill=[NSBezierPath bezierPathWithOvalInRect:box];
    else {
        fill=[NSBezierPath bezierPath];
        [fill appendBezierPathWithArcWithCenter:center radius:radius startAngle:90 endAngle:90-360*fraction clockwise:YES];
    }
    fill.lineWidth=line;
    fill.lineCapStyle=themeId==3 ? NSLineCapStyleButt : NSLineCapStyleRound;
    [miniQuotaColor(quota, outer) setStroke];[fill stroke];
    if (themeId != 3 && line > 0.6) {
        CGFloat dotR = line * 0.24;
        NSPoint top = NSMakePoint(center.x, center.y + radius);
        NSBezierPath *dot = [NSBezierPath bezierPathWithOvalInRect:NSMakeRect(top.x - dotR, top.y - dotR, dotR * 2, dotR * 2)];
        [[themeBg() colorWithAlphaComponent:0.92] setFill];
        [dot fill];
    }
}
@interface PacerMiniView : NSView @end
@implementation PacerMiniView {
    NSTrackingArea *_tracking;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)event {(void)event;return YES;}
- (BOOL)acceptsFirstResponder {return YES;}
- (void)updateTrackingAreas {
    if (_tracking) [self removeTrackingArea:_tracking];
    _tracking=[[NSTrackingArea alloc] initWithRect:NSZeroRect options:NSTrackingMouseEnteredAndExited|NSTrackingActiveAlways|NSTrackingInVisibleRect owner:self userInfo:nil];
    [self addTrackingArea:_tracking];[super updateTrackingAreas];
}
- (void)mouseEntered:(NSEvent *)e {(void)e;scheduleIdleCheck();}
- (void)mouseDown:(NSEvent *)e {(void)e; if(idleMinimized)setIdleMinimized(NO, YES);}
- (BOOL)isAccessibilityElement {return idleMinimized;}
- (NSString *)accessibilityRole {return NSAccessibilityButtonRole;}
- (NSString *)accessibilityLabel {
    NSString *five=data.stale ? (langId?@"stale":@"已过期") : percent(data.five);
    NSString *week=data.stale ? (langId?@"stale":@"已过期") : percent(data.week);
    return [NSString stringWithFormat:langId?@"5 hour %@, weekly %@, queued %@. Restore capsule":@"5 小时 %@，每周 %@，待发 %@。恢复额度条",five,week,miniCount()];
}
- (BOOL)accessibilityPerformPress {if(idleMinimized)setIdleMinimized(NO, YES);return YES;}
- (void)keyDown:(NSEvent *)event {
    if(event.keyCode==49 || event.keyCode==36) {[self accessibilityPerformPress];return;}
    [super keyDown:event];
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    // One card surface supplies background, border and shadows in BOTH
    // states. Draw only the ring content, scaled by the current shell height.
    CGFloat scale=MIN(NSWidth(self.bounds),NSHeight(self.bounds))/idleDiameter;
    NSPoint c=NSMakePoint(NSMidX(self.bounds),NSMidY(self.bounds));
    drawMiniRing(c,21.2*scale,2.9*scale,data.five,YES);
    drawMiniRing(c,15.8*scale,2.4*scale,data.week,NO);
    NSString *count=miniCount();
    CGFloat pt=12.5*scale;
    NSDictionary *attrs; NSSize text;
    do {
        attrs=@{NSFontAttributeName:[NSFont monospacedDigitSystemFontOfSize:pt weight:NSFontWeightSemibold],NSForegroundColorAttributeName:themeInk()};
        text=[count sizeWithAttributes:attrs];
        pt-=.5;
    } while(text.width>24*scale && pt>=4);
    [count drawAtPoint:NSMakePoint(c.x-text.width/2,c.y-text.height/2) withAttributes:attrs];
}
@end
// Track the whole shell, including its native child controls. No global event
// monitor and no inactivity timer are required for pointer exit/entry.
@interface PacerCapsuleRoot : NSView @end
@implementation PacerCapsuleRoot {
    NSTrackingArea *_pointerTracking;
}
- (void)updateTrackingAreas {
    if (_pointerTracking) [self removeTrackingArea:_pointerTracking];
    _pointerTracking=[[NSTrackingArea alloc] initWithRect:NSZeroRect options:NSTrackingMouseEnteredAndExited|NSTrackingActiveAlways|NSTrackingInVisibleRect owner:self userInfo:nil];
    [self addTrackingArea:_pointerTracking];
    [super updateTrackingAreas];
}
- (void)mouseEntered:(NSEvent *)e {(void)e;scheduleIdleCheck();}
- (void)mouseExited:(NSEvent *)e {(void)e;scheduleIdleCheck();}
@end
@interface PacerCardView : NSView @end
@implementation PacerCardView
- (BOOL)acceptsFirstMouse:(NSEvent *)event { (void)event; return YES; }
- (BOOL)mouseDownCanMoveWindow { return NO; }
- (NSView *)hitTest:(NSPoint)point {
    NSPoint local = [self convertPoint:point fromView:self.superview];
    if (!NSPointInRect(local, self.bounds)) return nil;
    CGFloat barH = (mode == 2 && data.ready) ? 64.0 : 40.0;
    BOOL inBar = (expanded && expandedUp)
        ? (local.y <= barH)
        : (local.y >= NSHeight(self.bounds) - barH);
    return inBar ? self : nil;
}
- (void)mouseDown:(NSEvent *)event { beginDrag(event); }
- (void)mouseDragged:(NSEvent *)event { moveDrag(event); }
- (void)mouseUp:(NSEvent *)event {
    if (endDrag(event)) {
        if (expanded) PacerCollapse();
        else navigate(0);
    }
}
@end
static int currentKaomojiMood(void) {
    if (!data.ready) return 0;
    double minRem = MIN(data.five, data.week);
    double maxUsed = isfinite(minRem) && minRem >= 0 ? (100.0 - minRem) : 0.0;
    return maxUsed >= 90.0 ? 2 : maxUsed >= 70.0 ? 1 : 0;
}
static void drawMascotInRect(NSRect bounds, int th, BOOL menuBar, BOOL darkBar) {
    if (th == 0) {
        static const uint16_t rows[8] = {
            0x0104, 0x0088, 0x01FC, 0x036E, 0x07FF, 0x05FD, 0x0505, 0x00D8
        };
        CGFloat px = menuBar ? 1.45 : 1.4;
        CGFloat ox = round(NSMidX(bounds) - (11 * px) / 2.0), oy = round(NSMidY(bounds) - (8 * px) / 2.0);
        [hex(0xE06C47, 1.0) setFill];
        for (int r = 0; r < 8; r++) {
            for (int c = 0; c < 11; c++) {
                if ((rows[r] >> (10 - c)) & 1) {
                    NSRectFill(NSMakeRect(ox + c * px, oy + (7 - r) * px, px, px));
                }
            }
        }
        [NSColor.whiteColor setFill];
        NSRectFill(NSMakeRect(ox + 3 * px, oy + 4 * px, px, px));
        NSRectFill(NSMakeRect(ox + 7 * px, oy + 4 * px, px, px));
    } else if (th == 1) {
        CGFloat ox = round(NSMidX(bounds) - 9.0), oy = round(NSMidY(bounds) - 9.0);
        NSColor *ink = hex(0x1F1F1F, 1.0);
        [ink setStroke];
        [ink setFill];
        NSBezierPath *ant = [NSBezierPath bezierPath];
        ant.lineWidth = 1.4;
        [ant moveToPoint:NSMakePoint(ox + 9, oy + 13.5)];
        [ant lineToPoint:NSMakePoint(ox + 9, oy + 16.5)];
        [ant stroke];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(ox + 7.9, oy + 16.2, 2.2, 2.2)] fill];
        [hex(0xFAF8F5, 1.0) setFill];
        NSBezierPath *head = [NSBezierPath bezierPathWithRoundedRect:NSMakeRect(ox + 2.5, oy + 2.5, 13, 11) xRadius:3.2 yRadius:3.2];
        head.lineWidth = 1.5;
        [head fill];
        [head stroke];
        [ink setFill];
        [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(ox + 4.5, oy + 4.7, 9, 6.2) xRadius:1.5 yRadius:1.5] fill];
        [hex(0xFAF8F5, 1.0) setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(ox + 6.5, oy + 7.5, 1.6, 1.6)] fill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(ox + 9.9, oy + 7.5, 1.6, 1.6)] fill];
    } else if (th == 2) {
        CGContextRef cg = NSGraphicsContext.currentContext.CGContext;
        CGContextSaveGState(cg);
        if (menuBar) {
            CGFloat sc = 0.56;
            CGContextTranslateCTM(cg, round(NSMidX(bounds) - 22.0 * sc), round(NSMidY(bounds) - 12.0 * sc));
            CGContextScaleCTM(cg, sc, sc);
        } else {
            CGContextTranslateCTM(cg, round(NSMidX(bounds) - 22.0), 2.5);
        }
        NSBezierPath *cat = [NSBezierPath bezierPath];
        [cat moveToPoint:NSMakePoint(11.0, 7.5)];
        [cat lineToPoint:NSMakePoint(11.0, 13.8)];
        [cat curveToPoint:NSMakePoint(14.0, 22.3) controlPoint1:NSMakePoint(10.2, 19.2) controlPoint2:NSMakePoint(11.2, 23.5)];
        [cat lineToPoint:NSMakePoint(17.4, 19.4)];
        [cat curveToPoint:NSMakePoint(26.6, 19.4) controlPoint1:NSMakePoint(20.2, 20.5) controlPoint2:NSMakePoint(23.8, 20.5)];
        [cat lineToPoint:NSMakePoint(30.0, 22.3)];
        [cat curveToPoint:NSMakePoint(33.0, 13.8) controlPoint1:NSMakePoint(32.8, 23.5) controlPoint2:NSMakePoint(33.8, 19.2)];
        [cat lineToPoint:NSMakePoint(33.0, 7.5)];
        [cat closePath];
        if (menuBar && darkBar) {
            [hex(0xFFFFFF, 0.55) setStroke];
            cat.lineWidth = 1.6;
            [cat stroke];
        }
        [hex(0x111111, 1.0) setFill];
        [cat fill];

        [NSColor.whiteColor setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(14.5, 9.5, 5.4, 5.4)] fill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(24.1, 9.5, 5.4, 5.4)] fill];
        [hex(0x111111, 1.0) setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(15.8, 10.2, 3.3, 3.3)] fill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(24.9, 10.2, 3.3, 3.3)] fill];
        [NSColor.whiteColor setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(16.2, 12.2, 1.2, 1.2)] fill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(25.3, 12.2, 1.2, 1.2)] fill];

        [hex(0x111111, 1.0) setFill];
        for (int side = 0; side < 2; side++) {
            CGFloat px = side == 0 ? 4.8 : 30.4;
            [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(px, 5.6, 8.8, 3.9) xRadius:3.5 yRadius:2.2] fill];
            [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(px + 0.3, 4.4, 2.7, 2.5)] fill];
            [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(px + 3.05, 4.1, 2.7, 2.6)] fill];
            [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(px + 5.8, 4.4, 2.7, 2.5)] fill];
        }
        CGContextRestoreGState(cg);
    } else if (th == 3) {
        static const uint16_t duck[12] = {
            0x03C0, 0x0420, 0x0850, 0x081E, 0x0810, 0x0430,
            0x1808, 0x2008, 0x27C8, 0x2008, 0x1FF0, 0x0440
        };
        CGFloat px = 1.25, ox = round(NSMidX(bounds) - (14 * px) / 2.0), oy = round(NSMidY(bounds) - (12 * px) / 2.0);
        [(menuBar ? NSColor.blackColor : hex(0x1C1C1C, 1.0)) setFill];
        for (int r = 0; r < 12; r++) {
            for (int c = 0; c < 14; c++) {
                if ((duck[r] >> (13 - c)) & 1) {
                    NSRectFill(NSMakeRect(ox + c * px, oy + (11 - r) * px, px, px));
                }
            }
        }
    } else if (th == 4) {
        int mood = currentKaomojiMood();
        NSString *face = mood == 2 ? @"(×_×)" : mood == 1 ? @"(•_•)" : @"(•‿•)";
        NSColor *fg = mood == 2 ? hex(0xF87171, 1.0) : mood == 1 ? hex(0xFBBF24, 1.0) : hex(0x34D399, 1.0);
        NSColor *bg = mood == 2 ? hex(0x291C1E, 1.0) : mood == 1 ? hex(0x272219, 1.0) : hex(0x1E2421, 1.0);
        NSColor *bd = mood == 2 ? hex(0x4B282B, 1.0) : mood == 1 ? hex(0x463A21, 1.0) : hex(0x2E3B34, 1.0);
        CGFloat bw = menuBar ? 30.0 : 35.0, bh = menuBar ? 15.0 : 20.0;
        NSRect box = NSMakeRect(menuBar ? 1.0 : 1.0, round(NSMidY(bounds) - bh / 2.0), bw, bh);
        NSBezierPath *p = [NSBezierPath bezierPathWithRoundedRect:box xRadius:(menuBar ? 4 : 5) yRadius:(menuBar ? 4 : 5)];
        [bg setFill]; [p fill];
        [bd setStroke]; p.lineWidth = 1.0; [p stroke];
        NSDictionary *attrs = @{
            NSFontAttributeName: [NSFont monospacedSystemFontOfSize:(menuBar ? 8.0 : 9.5) weight:NSFontWeightSemibold],
            NSForegroundColorAttributeName: fg,
        };
        NSSize sz = [face sizeWithAttributes:attrs];
        [face drawAtPoint:NSMakePoint(round(NSMidX(box) - sz.width / 2.0), round(NSMidY(box) - sz.height / 2.0)) withAttributes:attrs];
    } else {
        CGFloat ox = round(NSMidX(bounds) - 8.0), oy = round(NSMidY(bounds) - 9.0);
        [hex(0x3B6BFF, 1.0) setFill];
        NSBezierPath *g = [NSBezierPath bezierPath];
        [g moveToPoint:NSMakePoint(ox + 1.5, oy + 2.5)];
        [g lineToPoint:NSMakePoint(ox + 1.5, oy + 10.5)];
        [g curveToPoint:NSMakePoint(ox + 14.5, oy + 10.5) controlPoint1:NSMakePoint(ox + 1.5, oy + 18.0) controlPoint2:NSMakePoint(ox + 14.5, oy + 18.0)];
        [g lineToPoint:NSMakePoint(ox + 14.5, oy + 2.5)];
        [g lineToPoint:NSMakePoint(ox + 11.8, oy + 4.5)];
        [g lineToPoint:NSMakePoint(ox + 9.5, oy + 2.2)];
        [g lineToPoint:NSMakePoint(ox + 6.5, oy + 2.2)];
        [g lineToPoint:NSMakePoint(ox + 4.2, oy + 4.5)];
        [g closePath];
        [g fill];
        [hex(0xF8FAFC, 1.0) setFill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(ox + 4.7, oy + 9.4, 2.2, 2.2)] fill];
        [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(ox + 9.1, oy + 9.4, 2.2, 2.2)] fill];
    }
}
static NSImage *statusBarIconImage(int th, BOOL darkBar) {
    NSSize sz = (th == 4) ? NSMakeSize(32, 18) : (th == 2) ? NSMakeSize(22, 18) : NSMakeSize(18, 18);
    NSImage *img = [NSImage imageWithSize:sz flipped:NO drawingHandler:^BOOL(NSRect dst) {
        drawMascotInRect(dst, th, YES, darkBar);
        return YES;
    }];
    img.template = (th == 3);
    return img;
}
static void syncStatusItemIcon(void) {
    if (!statusItem || !statusItem.button) return;
    NSAppearanceName best = [statusItem.button.effectiveAppearance bestMatchFromAppearancesWithNames:@[
        NSAppearanceNameAqua, NSAppearanceNameDarkAqua
    ]];
    BOOL darkBar = [best isEqualToString:NSAppearanceNameDarkAqua];
    int mood = (themeId == 4) ? currentKaomojiMood() : 0;
    if (statusItem.button.image && lastStatusTheme == themeId &&
        lastStatusMood == mood && lastStatusDark == darkBar) {
        return;
    }
    lastStatusTheme = themeId;
    lastStatusMood = mood;
    lastStatusDark = darkBar;
    statusItem.button.image = statusBarIconImage(themeId, darkBar);
    statusItem.button.imagePosition = NSImageOnly;
}
@interface PacerMascotView : NSView @end
@implementation PacerMascotView
- (NSView *)hitTest:(NSPoint)point { (void)point; return nil; }
- (void)drawRect:(NSRect)rect {
    (void)rect;
    drawMascotInRect(self.bounds, themeId, NO, NO);
}
@end
static NSPoint resizeMouse;
static NSRect resizeStartFrame;
static void syncExpandedLayout(BOOL resizeEditor) {
    if (!panel) return;
    CGFloat actualW=NSWidth(panel.frame),actualH=NSHeight(panel.frame);
    BOOL morph=idleMorphing && !expanded;
    panel.contentView.layer.masksToBounds=morph;
    if (idleMinimized && !morph) {
        for(NSView *control in @[editorClip,knob,mascotView,summary,plus,foldButton,detail,resizeGrip]) control.hidden=YES;
        cardView.hidden=NO; cardView.frame=panel.contentView.bounds;
        cardView.layer.cornerRadius=MIN(actualW,actualH)/2;
        actionDivider.hidden=YES;
        miniView.frame=NSMakeRect(0,0,idleDiameter,idleDiameter);
        miniView.alphaValue=1;miniView.hidden=NO;
        [miniView setNeedsDisplay:YES];
        return;
    }
    miniView.hidden=!morph;
    cardView.hidden=NO;
    knob.hidden=NO;
    foldButton.hidden=NO;
    summary.hidden=NO;
    plus.hidden=(mode==0&&!expanded)||!data.ready;
    detail.hidden=!(mode==2&&data.ready);
    BOOL detailed = mode==2 && data.ready;
    CGFloat topPad = themeTopPad();
    CGFloat barBodyH = detailed ? 64.0 : 40.0;
    CGFloat barH = barBodyH + topPad;
    // Lay out the bar at its true full width, then clip/fade it. Never
    // squeeze quota labels while the native surface is shrinking.
    CGFloat w = morph ? NSWidth(restingFrame) : actualW, h = morph ? NSHeight(restingFrame) : actualH;
    CGFloat yShift = morph && !idleMiniUp ? actualH-h : 0;
    CGFloat cardH = MAX(0, actualH - topPad*(morph?1-idleBlend:1));
    CGFloat bw = themeId == 3 ? 1.5 : 1.0;
    CGFloat radius = expanded
        ? (themeId == 0 || themeId == 4 ? 10.0 : themeId == 3 ? 8.0 : 12.0)
        : (detailed ? (themeId == 3 ? 8.0 : 12.0) : (themeId == 0 || themeId == 4 ? 8.0 : themeId == 3 ? 6.0 : 20.0));
    if (cardView) {
        cardView.frame = NSMakeRect(0, 0, actualW, cardH);
        CGFloat circularRadius=MIN(actualW,cardH)/2;
        cardView.layer.cornerRadius = morph ? MIN(radius,circularRadius)*(1-idleBlend)+circularRadius*idleBlend : radius;
    }

    CGFloat offset = MAX(0, h - barH);
    CGFloat barBaseY = (((expanded || transitioning) && expandedUp) ? 0.0 : offset) + yShift;
    CGFloat barTopY = barBaseY + barBodyH;
    knob.frame = NSMakeRect(0, barBaseY, 18, barBodyH);
    CGFloat mascotW = themeId == 4 ? 38.0 : themeId == 2 ? 42.0 : 24.0;
    if (mascotView) {
        mascotView.frame = (themeId == 2 && !expanded)
            ? NSMakeRect(16, h - 25.0 + yShift, 44.0, 25.0)
            : NSMakeRect(18, barTopY - 32.0, mascotW, 24.0);
    }
    CGFloat sumX = (themeId == 2) ? 62.0 : (18.0 + mascotW + 2.0);
    CGFloat sumW = MAX(80.0, w - sumX - (plus.hidden ? 36.0 : 72.0));
    summary.frame = NSMakeRect(sumX, barTopY - 40.0, sumW, 40.0);
    plus.frame = plus.hidden ? NSZeroRect : NSMakeRect(w - 70.0, barTopY - 40.0, 36.0, 40.0);
    // The buttons occupy only the first row. Give both countdowns room on
    // the second row, keeping their center aligned with the summary.
    CGFloat detailWidth = MIN(w - 20.0, 340.0);
    CGFloat detailX = MAX(10.0, NSMidX(summary.frame) - detailWidth / 2.0);
    detail.frame = NSMakeRect(detailX, barBaseY + 6.0, detailWidth, 17.0);
    foldButton.frame = NSMakeRect(w - 34.0, barTopY - 40.0, 34.0, 40.0);
    if (actionDivider) {
        actionDivider.hidden = !data.ready;
        actionDivider.backgroundColor = [themeBorder() colorWithAlphaComponent:0.85].CGColor;
        CGFloat divX = plus.hidden ? (w - 35.0) : (w - 71.0);
        actionDivider.frame = CGRectMake(divX, barTopY - 30.0, 1.0, 20.0);
    }
    // Overlapping, restrained content dissolves. The long bar fades before
    // it would clip, while the ring gradually appears within the same surface.
    CGFloat barAlpha=morph ? 1-softStep(idleBlend/.58) : 1;
    CGFloat leadingAlpha=morph ? 1-softStep(idleBlend/.30) : 1;
    CGFloat ringAlpha=morph ? softStep((idleBlend-.18)/.55) : 0;
    // The mascot and grip share the ring's location: dissolve those first so
    // the centered queue number never overlays a half-visible mascot.
    knob.alphaValue=mascotView.alphaValue=leadingAlpha;
    for(NSView *control in @[summary,foldButton,detail])control.alphaValue=barAlpha;
    plus.alphaValue=barAlpha*(plus.enabled?1:.34);
    actionDivider.opacity=barAlpha;
    mascotView.hidden=!data.ready;
    if(morph){
        CGFloat d=MIN(idleDiameter,MIN(actualW,actualH));
        miniView.frame=NSMakeRect(0,idleMiniUp?0:actualH-d,d,d);
        miniView.alphaValue=ringAlpha;miniView.hidden=ringAlpha<=0;
        [miniView setNeedsDisplay:YES];
    }else{miniView.alphaValue=0;miniView.hidden=YES;}
    if (editorClip && (expanded || transitioning)) {
        // Losing the gauge can leave the old 64pt bar or full frame in place.
        // Visibility follows expansion even when the frame needs no animation.
        if (expanded) editor.hidden = NO;
        CGFloat edW = resizeEditor ? MAX(1.0, w - bw * 2.0) : MAX(1.0, animTargetEditorW);
        CGFloat edH = resizeEditor ? MAX(1.0, offset - bw) : MAX(1.0, animTargetEditorH - bw);
        CGFloat edY = expandedUp ? 0.0 : (resizeEditor ? bw : (offset - animTargetEditorH + bw));
        editorClip.frame = expandedUp ? NSMakeRect(0, barBodyH, w, offset) : NSMakeRect(0, 0, w, offset);
        editorClip.hidden = NO;
        editor.frame = NSMakeRect(bw, edY, edW, edH);
        editor.wantsLayer = YES;
        editor.layer.cornerRadius = MAX(0.0, radius - bw);
        editor.layer.maskedCorners = expandedUp
            ? (kCALayerMinXMaxYCorner | kCALayerMaxXMaxYCorner)
            : (kCALayerMinXMinYCorner | kCALayerMaxXMinYCorner);
        editor.layer.masksToBounds = YES;
    }
    if (resizeGrip) resizeGrip.frame = expandedUp ? NSMakeRect(w - 16, h - 16, 16, 16) : NSMakeRect(w - 16, 0, 16, 16);
}
@interface PacerResizeGrip : NSView @end
@implementation PacerResizeGrip
- (BOOL)acceptsFirstMouse:(NSEvent *)event { (void)event; return YES; }
- (void)resetCursorRects { [self addCursorRect:self.bounds cursor:NSCursor.crosshairCursor]; }
- (void)mouseDown:(NSEvent *)event {
    if (!expanded) return;
    liveResizing = YES;
    resizeMouse = [panel convertPointToScreen:event.locationInWindow];
    resizeStartFrame = panel.frame;
}
- (void)mouseDragged:(NSEvent *)event {
    if (!liveResizing || !expanded) return;
    NSPoint now = [panel convertPointToScreen:event.locationInWindow];
    CGFloat dx = now.x - resizeMouse.x, dy = now.y - resizeMouse.y;
    NSRect screen = (panel.screen ?: NSScreen.mainScreen).visibleFrame;
    CGFloat barH = currentBarHeight();
    CGFloat w, h, x, y;
    if (expandedUp) {
        CGFloat maxW = MIN(960.0, NSMaxX(screen) - NSMinX(resizeStartFrame));
        CGFloat maxH = NSMaxY(screen) - NSMinY(resizeStartFrame);
        w = round(MAX(360.0, MIN(maxW, NSWidth(resizeStartFrame) + dx)));
        h = round(MAX(barH + 340.0, MIN(maxH, NSHeight(resizeStartFrame) + dy)));
        x = NSMinX(resizeStartFrame);
        y = NSMinY(resizeStartFrame);
    } else {
        CGFloat maxW = MIN(960.0, NSMaxX(screen) - NSMinX(resizeStartFrame));
        CGFloat maxH = NSMaxY(resizeStartFrame) - NSMinY(screen);
        w = round(MAX(360.0, MIN(maxW, NSWidth(resizeStartFrame) + dx)));
        h = round(MAX(barH + 340.0, MIN(maxH, NSHeight(resizeStartFrame) - dy)));
        x = NSMinX(resizeStartFrame);
        y = NSMaxY(resizeStartFrame) - h;
    }
    NSRect next = NSMakeRect(x, y, w, h);
    applyingFrame = YES;
    [panel setFrame:next display:YES];
    applyingFrame = NO;
    customWidth = w;
    customEditorHeight = h - barH;
    syncExpandedLayout(YES);
}
- (void)mouseUp:(NSEvent *)event {
    (void)event;
    if (!liveResizing) return;
    liveResizing = NO;
    if (expanded) {
        customWidth = round(NSWidth(panel.frame));
        customEditorHeight = round(NSHeight(panel.frame) - currentBarHeight());
        save();
    }
}
- (void)drawRect:(NSRect)rect {
    (void)rect;
    [[NSColor.tertiaryLabelColor colorWithAlphaComponent:0.55] setStroke];
    NSBezierPath *p = [NSBezierPath bezierPath];
    p.lineWidth = 1.25;
    p.lineCapStyle = NSLineCapStyleRound;
    [p moveToPoint:NSMakePoint(6, 3.5)];
    [p lineToPoint:NSMakePoint(12.5, 10)];
    [p moveToPoint:NSMakePoint(10, 3.5)];
    [p lineToPoint:NSMakePoint(12.5, 6)];
    [p stroke];
}
@end
static void statusBarLeftClick(void) {
    BOOL wasHidden = hidden;
    if (hidden) {
        hidden = NO;
        save();
        navigate(9);
    }
    if (panel.miniaturized) [panel deminiaturize:nil];
    if (NSApp.hidden) [NSApp unhide:nil];
    readHostFrame();
    BOOL codexVisibleInFront = data.ready && (top || fixtureMode || (!NSIsEmptyRect(targetFrame) && dockForeground));
    if (wasHidden && codexVisibleInFront && !expanded) {
        renderCurrent();
        if (!panel.visible) PacerPresentMain();
    } else {
        PacerPresentMain();
    }
}
int PacerCapsulePrefs(void);
void PacerCapsuleSet(int v);
void PacerCapsuleSetTheme(int t);
void PacerCapsuleSetLang(int l);
@interface PacerCapsuleActions:NSObject
-(NSMenu *)statusMenu;
@end
static PacerCapsuleActions *capsuleActions;
@implementation PacerCapsuleActions
-(void)open:(id)sender{(void)sender;if(expanded){PacerCollapse();return;}navigate(0);}
-(void)add:(id)sender{
    (void)sender;
    if ([plus isKindOfClass:PacerButton.class]) [(PacerButton *)plus flashConfirm];
    navigate(1);
}
-(void)fold:(id)sender{(void)sender;if(expanded){PacerCollapse();return;}navigate(0);}
-(void)menu:(NSMenuItem*)sender{if(sender.tag==8){[self fold:sender];}else if(sender.tag==7){PacerCapsuleSet(PacerCapsulePrefs() ^ 64);navigate(9);}else if(sender.tag==3){hidden=YES;save();PacerCollapse();navigate(9);}else navigate((int)sender.tag);}
-(void)selectLanguage:(NSMenuItem *)sender {
    PacerCapsuleSetLang((int)sender.tag);
    navigate(9);
}
-(void)selectTheme:(NSMenuItem *)sender {
    PacerCapsuleSetTheme((int)sender.tag);
    navigate(9);
}
-(NSMenu *)choices:(NSArray<NSString *> *)names selected:(NSInteger)selected action:(SEL)action {
    NSMenu *menu = [NSMenu new];
    for (NSString *name in names) {
        NSInteger index = menu.numberOfItems;
        NSMenuItem *item = [menu addItemWithTitle:name action:action keyEquivalent:@""];
        item.target = self;
        item.tag = index;
        item.state = index == selected ? NSControlStateValueOn : NSControlStateValueOff;
    }
    return menu;
}
// Build on right-click so labels and checkmarks always reflect the current panel preferences.
-(NSMenu *)statusMenu {
    NSMenu *menu = [NSMenu new];
    NSMenuItem *language = [menu addItemWithTitle:langId ? @"Language" : @"语言" action:NULL keyEquivalent:@""];
    language.submenu = [self choices:@[@"中文", @"English"] selected:langId action:@selector(selectLanguage:)];
    NSMenuItem *theme = [menu addItemWithTitle:langId ? @"Theme" : @"主题" action:NULL keyEquivalent:@""];
    NSArray *names = langId
        ? @[@"Pixel Monster", @"Paper Bot", @"Sage Cat", @"1-Bit Duck", @"Kaomoji CLI", @"Cobalt Ghost"]
        : @[@"像素小怪兽", @"暖白小机器人", @"探头黑猫", @"1-Bit 像素鸭", @"终端颜文字", @"深空小幽灵"];
    theme.submenu = [self choices:names selected:themeId action:@selector(selectTheme:)];
    [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *quit = [menu addItemWithTitle:langId ? @"Quit" : @"退出" action:@selector(menu:) keyEquivalent:@""];
    quit.tag = 4;
    quit.target = self;
    return menu;
}
-(void)statusBarAction:(id)sender {
    (void)sender;
    NSEvent *ev = NSApp.currentEvent;
    BOOL rightClick = ev && (ev.type == NSEventTypeRightMouseDown || ev.type == NSEventTypeRightMouseUp ||
                             (ev.modifierFlags & NSEventModifierFlagControl));
    if (rightClick && statusItem && statusItem.button) {
        statusItem.menu = [self statusMenu];
        [statusItem.button performClick:nil];
        statusItem.menu = nil;
        return;
    }
    statusBarLeftClick();
}
@end
static void ensureStatusItem(void) {
    if (statusItem || !capsuleActions) return;
    statusItem = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    statusItem.visible = YES;
    statusItem.button.target = capsuleActions;
    statusItem.button.action = @selector(statusBarAction:);
    [statusItem.button sendActionOn:NSEventMaskLeftMouseUp | NSEventMaskRightMouseDown];
    syncStatusItemIcon();
    syncLocaleStrings();
}
static void applicationActivated(NSString *bundle) {
    dockForeground = isDockApp(bundle);
    if (dockForeground) syncPanelLevel();
    // A click on the host must leave an already folded bar alone. Only
    // actual host movement or visibility changes need a layout pass.
    if (!expanded && data.ready && !hidden) {
        if (!dragging) {
            if (fixtureMode || testing) trackFrame(targetFrame);
            else {
                NSRect raw = codexFrame(panel.windowNumber);
                processPolledHost(raw, targetWindowNumber);
            }
        }
        return;
    }
    // Preserve the guarded collapse path for an open editor.
    if (expanded && anchor.edge && !testing && !dragging && !liveResizing &&
        [bundle isEqualToString:@"com.openai.codex"]) {
        navigate(6);
        return;
    }
    render();
}
static void observeWorkspace(NSNotificationCenter *w){
 [w addObserverForName:NSWorkspaceDidActivateApplicationNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
     NSRunningApplication *app = n.userInfo[NSWorkspaceApplicationKey];
     applicationActivated(app.bundleIdentifier);
 }];
 for (NSString *hostEvt in @[NSWorkspaceDidDeactivateApplicationNotification, NSWorkspaceDidHideApplicationNotification, NSWorkspaceDidUnhideApplicationNotification]) {
     [w addObserverForName:hostEvt object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
         NSRunningApplication *app = n.userInfo[NSWorkspaceApplicationKey];
         if (!dragging && !liveResizing && data.ready && !hidden &&
             [app.bundleIdentifier isEqualToString:@"com.openai.codex"]) {
             if (!expanded || [hostEvt isEqual:NSWorkspaceDidUnhideApplicationNotification]) {
                 if (fixtureMode || testing) trackFrame(targetFrame);
                 else {
                     NSRect raw = codexFrame(panel.windowNumber);
                     processPolledHost(raw, targetWindowNumber);
                 }
             }
         }
     }];
 }
 for(NSString *name in @[NSWorkspaceActiveSpaceDidChangeNotification,NSWorkspaceSessionDidResignActiveNotification,NSWorkspaceSessionDidBecomeActiveNotification,NSWorkspaceScreensDidSleepNotification,NSWorkspaceScreensDidWakeNotification]){
  [w addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
      if([n.name isEqual:NSWorkspaceActiveSpaceDidChangeNotification]){
          hostSpaceSliding=NO;morphTicks=0;pendingMorphWid=0;pendingMorphFrame=NSZeroRect;
      }
      if([n.name isEqual:NSWorkspaceSessionDidResignActiveNotification])sessionActive=NO;
      if([n.name isEqual:NSWorkspaceSessionDidBecomeActiveNotification])sessionActive=YES;
      if([n.name isEqual:NSWorkspaceScreensDidSleepNotification])screensAwake=NO;
      if([n.name isEqual:NSWorkspaceScreensDidWakeNotification])screensAwake=YES;
      render();
  }];
 }
}
void PacerStartCapsule(void *window,int fixture,int persist,int test,void (*action)(int)){
 NSCAssert(NSThread.isMainThread,@"main thread");fixtureMode=fixture;ephemeral=!persist;testing=test;domain=fixture?@"FixtureCapsule":@"QuotaCapsule";navigate=action;
 NSDictionary *p=persist?[NSUserDefaults.standardUserDefaults dictionaryForKey:domain]:nil;
 if(p){idleMiniEnabled=[p[@"idleMini"] boolValue];mode=MAX(0,MIN(2,[p[@"mode"] intValue]));used=[p[@"used"] boolValue];top=[p[@"top"] boolValue];hidden=[p[@"hidden"] boolValue];
 if(p[@"edge"]) anchor = anchorFromPreferences(p);
 pendingDockRebase = anchor.edge && [p[@"pendingDockRebase"] boolValue];
 if(p[@"customWidth"]){customWidth=[p[@"customWidth"] doubleValue];}
 if(p[@"customHeight"] && [p[@"customHeight"] doubleValue] >= 340){customEditorHeight=[p[@"customHeight"] doubleValue];}
 if(p[@"theme"]){themeId=MAX(0,MIN(5,[p[@"theme"] intValue]));}
 if(p[@"lang"]){langId=[p[@"lang"] intValue]==1?1:0;}}
 NSRect b=NSScreen.mainScreen.visibleFrame;
 NSSize initial = NSMakeSize(mode==0 ? 296 : 416, (mode==2 ? 64 : 40) + (themeId==2 ? 14 : 0));
 NSRect initialFrame = NSMakeRect(NSMidX(b)-initial.width/2,NSMaxY(b)-initial.height-12,initial.width,initial.height);
 NSCAssert(window, @"missing desktop window");
    // Reuse Tauri's sole NSWindow. Wry keeps its original parent and WKWebView.
    panel = (__bridge NSWindow *)window;
    editor = panel.contentView;
    editor.hidden = YES;
    editor.autoresizingMask = NSViewNotSizable;
    panel.styleMask = NSWindowStyleMaskBorderless | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable;
    panel.minSize = NSMakeSize(1,1);
    panel.contentMinSize = NSMakeSize(1,1);
    [panel setFrame:initialFrame display:NO];
 panel.collectionBehavior=NSWindowCollectionBehaviorFullScreenAuxiliary;panel.releasedWhenClosed=NO;panel.hidesOnDeactivate=NO;panel.hasShadow=YES;panel.opaque=NO;panel.backgroundColor=NSColor.clearColor;
 if(persist){
    // The saved actual bar is also the fallback until a docked host appears.
    if(p[@"topLeft"]) [panel setFrameTopLeftPoint:NSPointFromString(p[@"topLeft"])];
    else if(!anchor.edge) [panel setFrameUsingName:domain];
 }
 constrain();
 NSView *v=[[PacerCapsuleRoot alloc] initWithFrame:NSMakeRect(0,0,initial.width,initial.height)];
 v.wantsLayer=YES;
 v.layer.masksToBounds=NO;
 panel.contentView=v;
 cardView=[[PacerCardView alloc] initWithFrame:v.bounds];
 cardView.wantsLayer=YES;
 cardView.layer.masksToBounds=YES;
 [v addSubview:cardView];
 editorClip=[[NSView alloc] initWithFrame:NSMakeRect(0,0,416,548)];
 editorClip.wantsLayer=YES;
 editorClip.layer.masksToBounds=YES;
 editorClip.hidden=YES;
 [v addSubview:editorClip];
 [editorClip addSubview:editor];
 editor.frame = NSMakeRect(0,0,416,548);
 capsuleActions = [PacerCapsuleActions new];
 PacerCapsuleActions *a = capsuleActions;
 summary=[PacerSummary buttonWithTitle:@"暂不可用" target:a action:@selector(open:)];summary.bordered=NO;summary.font=[NSFont monospacedDigitSystemFontOfSize:12.5 weight:NSFontWeightMedium];[v addSubview:summary];
 mascotView=[[PacerMascotView alloc] initWithFrame:NSMakeRect(18,8,24,24)];[v addSubview:mascotView];
 plus=[PacerButton buttonWithTitle:@"＋" target:a action:@selector(add:)];plus.bordered=NO;plus.toolTip=@"新建定时任务";plus.accessibilityLabel=@"新建任务";((PacerButton *)plus).enableFeedback=YES;((PacerButton *)plus).accentFlashOnClick=YES;[v addSubview:plus];detail=[PacerPassthroughLabel labelWithString:@""];detail.font=[NSFont monospacedDigitSystemFontOfSize:11 weight:NSFontWeightRegular];detail.textColor=themeMuted();[v addSubview:detail];
 foldButton=[PacerButton buttonWithTitle:@"⌃" target:a action:@selector(fold:)];foldButton.bordered=NO;foldButton.font=[NSFont systemFontOfSize:17 weight:NSFontWeightSemibold];((PacerButton *)foldButton).enableFeedback=YES;[v addSubview:foldButton];
 actionDivider = [CALayer layer];
 [cardView.layer addSublayer:actionDivider];
 knob=[[PacerKnob alloc] initWithFrame:NSMakeRect(0,0,18,40)];knob.toolTip=@"拖动浮窗";[v addSubview:knob];
 resizeGrip=[[PacerResizeGrip alloc] initWithFrame:NSMakeRect(400,0,16,16)];resizeGrip.toolTip=@"拖动调整窗口大小";resizeGrip.hidden=YES;[v addSubview:resizeGrip];
 miniView=[[PacerMiniView alloc] initWithFrame:NSMakeRect(0,0,idleDiameter,idleDiameter)];miniView.hidden=YES;miniView.wantsLayer=YES;[v addSubview:miniView];
 for(NSView *control in @[knob,mascotView,summary,plus,foldButton,detail])
     control.autoresizingMask = NSViewMinYMargin;
 NSMenu *menu=[NSMenu new]; int tags[]={2,5,7,8,3,4}; int idx=0;for(NSString *title in @[@"浮窗设置",@"安排「继续」…",@"解除吸附",@"展开面板",@"隐藏浮窗",@"退出 Pacer…"]){NSMenuItem *item=[[NSMenuItem alloc] initWithTitle:title action:@selector(menu:) keyEquivalent:@""];item.tag=tags[idx++];item.target=a;if(item.tag==7)followItem=item;if(item.tag==8)foldItem=item;[menu addItem:item];}capsuleMenu=menu;syncLocaleStrings();v.menu=menu;cardView.menu=menu;summary.menu=menu;plus.menu=menu;foldButton.menu=menu;knob.menu=menu;miniView.menu=menu;
 if (!testing && NSApp.isRunning) {
     ensureStatusItem();
     [NSDistributedNotificationCenter.defaultCenter addObserverForName:@"AppleInterfaceThemeChangedNotification" object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
         (void)n;
         syncStatusItemIcon();
     }];
 }
 if(!testing&&!fixtureMode){
    NSTimer *timer=[NSTimer scheduledTimerWithTimeInterval:0.04 repeats:YES block:^(NSTimer *t){
        // A quota read can still be in progress when a reset is due.
        if (mode == 2 && data.ready && panel.visible && sessionActive && screensAwake) {
            long long now = (long long)NSDate.date.timeIntervalSince1970;
            if (now != detailUpdatedAt) updateResetDetail(now);
        }
        if(!data.ready||hidden||dragging||liveResizing||!sessionActive||!screensAwake){t.fireDate=[NSDate dateWithTimeIntervalSinceNow:1];return;}
        NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
        if (front) dockForeground = isDockApp(front.bundleIdentifier);
        NSRect raw = codexFrame(panel.windowNumber);
        processPolledHost(raw, targetWindowNumber);
        if (!panel.visible && !dockForeground && NSIsEmptyRect(targetFrame) && !hostMinimizing && NSIsEmptyRect(pendingMorphFrame)) {
            t.fireDate = [NSDate dateWithTimeIntervalSinceNow:0.25];
        }
    }];
    timer.tolerance=.01;
 }
 dockForeground = !fixtureMode && !testing && (NSApp.active || isDockApp(NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier));
 observeWorkspace(NSWorkspace.sharedWorkspace.notificationCenter);
 // A native context menu is an active interaction even after mouse-up.
 [NSNotificationCenter.defaultCenter addObserverForName:NSMenuDidBeginTrackingNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;idleMenuDepth++;if(idleMorphing&&idleMinimized)setIdleMinimized(NO,YES);}];
 [NSNotificationCenter.defaultCenter addObserverForName:NSMenuDidEndTrackingNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;if(idleMenuDepth)idleMenuDepth--;scheduleIdleCheck();}];
 [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidBecomeActiveNotification object:NSApp queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
     (void)n;
     dockForeground = YES;
     syncPanelLevel();
     if (expanded) renderCurrent();
 }];
 [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidResignActiveNotification object:NSApp queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
     (void)n;
     if (!testing && (!anchor.edge || hidden || !data.ready)) navigate(6);
     // Wait for the incoming application identity before changing levels.
 }];
 [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){
     (void)n;constrain();
     if (expanded && !anchor.edge) restingFrame = barAtDrop(panel.frame);
     render();
 }];
 [NSNotificationCenter.defaultCenter addObserverForName:NSWindowWillStartLiveResizeNotification object:panel queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;if(expanded)liveResizing=YES;}];
 [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidResizeNotification object:panel queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;if(transitioning||(idleMorphing&&!applyingFrame)){syncExpandedLayout(NO);}else if(expanded && !applyingFrame){if(liveResizing){customWidth=round(NSWidth(panel.frame));customEditorHeight=round(NSHeight(panel.frame)-currentBarHeight());}syncExpandedLayout(YES);}}];
 [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidEndLiveResizeNotification object:panel queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n){(void)n;if(liveResizing){liveResizing=NO;if(expanded){customWidth=round(NSWidth(panel.frame));customEditorHeight=round(NSHeight(panel.frame)-currentBarHeight());save();}}}];
 render();
 configureIdleTimer();
}
// All Objective-C window/preference accesses run on the main queue.
void PacerShowGauge(PacerGauge g) {
    dispatch_async(dispatch_get_main_queue(), ^{
        BOOL lost = data.ready && !g.ready;
        data = g;
        if (lost) PacerCollapse();
        else render();
    });
}
int PacerCapsulePrefs(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerCapsulePrefs();});return n;}return mode|((int)used<<2)|((int)top<<3)|((int)hidden<<4)|((int)(!anchor.edge)<<6)|((int)idleMiniEnabled<<7);}
void PacerCapsuleSet(int v) {
    if(!NSThread.isMainThread){dispatch_sync(dispatch_get_main_queue(),^{PacerCapsuleSet(v);});return;}
    BOOL nextIdle = (v & 128) != 0;
    if (!nextIdle && idleMinimized) setIdleMinimized(NO, YES);
    if (idleMiniEnabled != nextIdle) {idleMiniEnabled=nextIdle;idleHoverGrace=NSZeroRect;configureIdleTimer();}
    NSRect before = (idleMinimized || idleMorphing) ? restingFrame : panel.frame;
    BOOL detach = (v & 64) != 0, reattach = !detach && !anchor.edge;
    BOOL preserve = (detach && anchor.edge) || reattach || (mode != (v & 3)) || dragSettling;
    if (preserve) stopDragSnapTimer();
    mode=v&3;used=(v&4)!=0;top=(v&8)!=0;hidden=(v&16)!=0;
    if(detach) { anchor=(PacerAnchor){0,.5,0,0}; pendingDockRebase=NO; }
    else if(reattach) {
        // Select a vertical reference, not a new screen destination. The
        // existing frame (including a freeform horizontal/vertical offset)
        // determines its own attachment; an absent host is rebased later.
        NSRect host = data.ready ? usableHost(targetFrame) : NSZeroRect;
        NSRect screen = (panel.screen ?: NSScreen.mainScreen).visibleFrame;
        BOOL up = expanded ? expandedUp : (idleMinimized||idleMorphing) ? idleMiniUp : shouldExpandUp(before, host, screen);
        anchor=(PacerAnchor){up?3:1,.5,0,0};
        pendingDockRebase=YES;
    }
    renderPreferences(before, preserve);
    scheduleIdleCheck();
}
int PacerCapsuleTheme(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerCapsuleTheme();});return n;}return themeId;}
void PacerCapsuleSetTheme(int t){if(!NSThread.isMainThread){dispatch_sync(dispatch_get_main_queue(),^{PacerCapsuleSetTheme(t);});return;}
    NSRect before = (idleMinimized || idleMorphing) ? restingFrame : panel.frame;
    int next = MAX(0,MIN(5,t));
    BOOL preserve = themeId != next || dragSettling;
    if (preserve) stopDragSnapTimer();
    themeId=next;
    renderPreferences(before, preserve);
}
int PacerCapsuleLang(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerCapsuleLang();});return n;}return langId;}
void PacerCapsuleSetLang(int l){if(!NSThread.isMainThread){dispatch_sync(dispatch_get_main_queue(),^{PacerCapsuleSetLang(l);});return;}langId=l==1?1:0;syncLocaleStrings();render();save();}
int PacerGaugeTest(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerGaugeTest();});return n;}if(!testing||!data.ready)return 0;return [summary.title containsString:@"5h"]&&[summary.title containsString:@"周"]&&summary.toolTip.length>0;}
void PacerSetEditing(int editing){if(!NSThread.isMainThread){dispatch_async(dispatch_get_main_queue(),^{PacerSetEditing(editing);});return;}BOOL next=editing!=0;if(editingCompose==next)return;editingCompose=next;renderCurrent();}
int PacerAddEnabled(void){if(!NSThread.isMainThread){__block int n;dispatch_sync(dispatch_get_main_queue(),^{n=PacerAddEnabled();});return n;}return plus && !plus.hidden && plus.enabled ? 1 : 0;}

// Integration test only. Exercise the actual button and responder chain.
int PacerCheckClickAdd(void) {
    if(!NSThread.isMainThread || !testing || !data.ready || !plus.enabled)return 0;
    if (mode != 1 || hidden) PacerCapsuleSet(1);
    NSView *hit=[panel.contentView hitTest:NSMakePoint(NSMidX(plus.frame),NSMidY(plus.frame))];
    if(hit!=plus) return 0;
    [plus performClick:nil];
    return 1;
}

// Expanding never creates, orders or focuses a second window.
void PacerPresentMain(void) {
    NSCAssert(NSThread.isMainThread, @"main thread");
    if (!editor) return;
    if(idleMinimized||idleMorphing)setIdleMinimized(NO, NO);
    idleHoverGrace=NSZeroRect;
    stopDragSnapTimer();
    if (!expanded) {
        restingFrame = panel.frame;
        NSRect screen = (panel.screen ?: NSScreen.mainScreen).visibleFrame;
        NSRect host = usableHost(targetFrame);
        NSRect base = (anchor.edge && !pendingDockRebase && data.ready && !NSIsEmptyRect(host)) ? docked(host, restingFrame.size, anchor) : restingFrame;
        expandedUp = shouldExpandUp(base, host, screen);
    }
    expanded = YES;
    if (panel.miniaturized) [panel deminiaturize:nil];
    if (NSApp.hidden) [NSApp unhide:nil];
    // Request activation during the click (including NSStatusItem clicks under macOS 14+), before the resize animation.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [NSApp activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
    presenting = YES;
    render();
    presenting = NO;
    [panel makeKeyAndOrderFront:nil];
    [panel makeFirstResponder:editor.subviews.firstObject ?: editor];
    // NSButton finishes tracking after its action. Restore the WebView if the
    // first click on an inactive window left the button as first responder.
    dispatch_async(dispatch_get_main_queue(), ^{
        if (expanded && panel.visible && !panel.miniaturized &&
            (panel.firstResponder == panel || panel.firstResponder == plus)) {
            [panel makeFirstResponder:editor.subviews.firstObject ?: editor];
        }
    });
}
void PacerCollapse(void) {
    NSCAssert(NSThread.isMainThread, @"main thread");
    stopDragSnapTimer();
    if (expanded) {
        expanded = NO;
        liveResizing = NO;
        if (resizeGrip) resizeGrip.hidden = YES;
        [panel makeFirstResponder:nil];
        if (!anchor.edge || NSIsEmptyRect(targetFrame)) {
            CGFloat bw = themeId == 3 ? 1.5 : 1.0;
            NSRect targetRect = restingFrame;
            if (!NSEqualSizes(targetRect.size, collapsedSize())) {
                targetRect = barAtDrop(panel.frame);
                restingFrame = targetRect;
            }
            animTargetEditorW = MAX(1.0, NSWidth(panel.frame) - bw * 2.0);
            animTargetEditorH = MAX(0, NSHeight(panel.frame) - NSHeight(targetRect));
            applyingFrame = YES;
            transitioning = YES;
            panel.minSize = NSMakeSize(1, 1);
            panel.maxSize = NSMakeSize(10000, 10000);
            BOOL animate = panel.visible && !testing &&
                !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
            [panel setFrame:targetRect display:YES animate:animate];
            transitioning = NO;
            applyingFrame = NO;
        }
    }
    render();
    // Keep the original WebView clipped to the shrinking window through the
    // final frame. Hiding it before render leaves a blank panel mid-animation.
    if (!expanded) {
        editor.hidden = YES;
        if (editorClip) editorClip.hidden = YES;
    }
    scheduleIdleCheck();
}
