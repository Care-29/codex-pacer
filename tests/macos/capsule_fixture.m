#import <AppKit/AppKit.h>
#import <assert.h>
// Unit fixture compiles the actual AppKit window and invokes its own controls.
#import "../../desktop/native/capsule.m"
static int opened=-1;static void action(int n){opened=n;}
static void setAvailable(BOOL ready) {
 PacerShowGauge((PacerGauge){.ready=ready,.five=80,.week=90});
 __block BOOL finished=NO;
 dispatch_async(dispatch_get_main_queue(), ^{finished=YES;});
 while (!finished) [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
}
static void checkUnavailable(void) {
 customWidth=471; customEditorHeight=658;
 PacerCapsuleSetTheme(1);
 for (int m=2;m>=0;m--) for (int open=0;open<=1;open++) {
  PacerCapsuleSet(m);
  setAvailable(YES);
  if (open) PacerPresentMain();
  setAvailable(NO);
  assert(!expanded && editor.hidden && !panel.visible);
  statusBarLeftClick();
  assert(panel.visible && expanded && !editor.hidden && !editorClip.hidden);
  assert(![summary.title containsString:@"%"] && !summary.toolTip);
  setAvailable(YES);
  assert(expanded && !editor.hidden && !editorClip.hidden);
  data.stale=1; render();
  assert([summary.title containsString:@"已过期"] && !plus.enabled);
  assert(![summary.title containsString:@"正常"] && [summary.toolTip containsString:@"暂停发送"]);
  if (m==2) assert([detail.stringValue containsString:@"上次更新"]);
  PacerCapsuleSetLang(1);
  assert([summary.title containsString:@"Stale"] && [summary.toolTip containsString:@"Sending paused"]);
  PacerCapsuleSetLang(0);
  setAvailable(YES);
  assert(plus.enabled && ![summary.title containsString:@"已过期"]);
  PacerCollapse();
 }
}
int main(void){@autoreleasepool{[NSApplication sharedApplication];
 NSWindow *shell = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        PacerStartCapsule((__bridge void *)shell,1,0,1,action);assert(!panel.visible);assert([summary.title isEqual:@"暂不可用"]);
 data=(PacerGauge){1,3,1,1,14,0,10,20,30,40};render();
 assert([summary.title containsString:@"14%"] && [summary.title containsString:@"0%"] && [summary.title containsString:@"需核对"]);assert(!panel.visible);
 PacerCapsuleSet(2|4);assert([summary.title containsString:@"86%"]&&[summary.title containsString:@"100%"]&&!detail.hidden);
 // Both windows use the same clock, including the last minute and a delayed refresh.
 const long long now = 1700000000;
 data.freset = now + 88*60 + 17;
 data.wreset = now + (6*24+9)*3600 + 23*60;
 updateResetDetail(now);
 assert([detail.stringValue isEqualToString:@"5小时限额 1小时28分钟后重置  ·  每周限额 6天9小时后重置"]);
 updateResetDetail(now + 18);
 assert([detail.stringValue containsString:@"1小时27分钟后重置"]);
 assert([resetCountdown(now + 86400, now) isEqualToString:@"1天后重置"]);
 assert([resetCountdown(now + 86399, now) isEqualToString:@"23小时59分钟后重置"]);
 assert([resetCountdown(now + 3600, now) isEqualToString:@"1小时后重置"]);
 assert([resetCountdown(now + 60, now) isEqualToString:@"1分钟后重置"]);
 assert([resetCountdown(now + 59, now) isEqualToString:@"1分钟内重置"]);
 assert([resetCountdown(now, now) isEqualToString:@"待刷新"]);
 assert([resetCountdown(0, now) isEqualToString:@"暂不可用"]);
 data.freset = now + 5*3600 - 1;
 data.wreset = now + 86400 - 1;
 updateResetDetail(now);
 assert(detail.intrinsicContentSize.width <= NSWidth(detail.frame));
 assert(NSWidth(detail.frame) <= 360 - 20);
 [plus performClick:nil];assert(opened==1);
 assert([plus isKindOfClass:PacerButton.class] && ((PacerButton *)plus).enableFeedback && ((PacerButton *)plus).accentFlashOnClick);
 assert([panel.contentView hitTest:NSMakePoint(NSMidX(plus.frame), NSMidY(plus.frame))] == plus);
 expanded = YES; editingCompose = YES; renderCurrent();
 assert(PacerAddEnabled() == 0 && !plus.enabled && !plus.hidden);
 expanded = NO; renderCurrent();
 assert(PacerAddEnabled() == 1 && plus.enabled);
 expanded = YES; editingCompose = NO; renderCurrent();
 assert(PacerAddEnabled() == 1 && plus.enabled);
 expanded = NO; renderCurrent();
 [summary performClick:nil];assert(opened==0);
 PacerCapsuleSet(0);assert(plus.hidden&&detail.hidden);data.five=-1;render();assert([summary.title containsString:@"未知"]);
 NSDictionary *(^row)(CGFloat,CGFloat)=^NSDictionary *(CGFloat w,CGFloat h) {
   return @{(id)kCGWindowOwnerPID:@42,(id)kCGWindowLayer:@0,(id)kCGWindowNumber:@((int)w),
            (id)kCGWindowBounds:CFBridgingRelease(CGRectCreateDictionaryRepresentation(CGRectMake(0,0,w,h)))};
 };
 NSInteger number = -1;
 assert(NSIsEmptyRect(workspaceFrame(@[row(332,232)],42,&number)) && number == 0);
 assert(NSWidth(workspaceFrame(@[row(332,232),row(900,600),row(1100,800)],42,&number))==900 && number==900);
 assert(NSIsEmptyRect(workspaceFrame(@[row(900,600)],43,&number)));
 assert(NSWidth(workspaceFrame(@[row(634,692),row(1620,836)],42,&number))==1620 && number==1620);
 assert(NSWidth(workspaceFrame(@[row(692,512),row(1620,836)],42,&number))==1620 && number==1620);
 NSDictionary *barRow = row(416,64), *hostRow = row(900,600);
 NSMutableDictionary *other = [row(100,80) mutableCopy];
 assert(needsHostOrder(@[hostRow,barRow],900,416));
 assert(needsHostOrder(@[barRow,other,hostRow],900,416));
 assert(!needsHostOrder(@[other,barRow,hostRow],900,416));
 other[(id)kCGWindowAlpha] = @0;
 assert(!needsHostOrder(@[barRow,other,hostRow],900,416));
 other[(id)kCGWindowAlpha] = @1;
 other[(id)kCGWindowBounds] = CFBridgingRelease(CGRectCreateDictionaryRepresentation(CGRectMake(0,100,100,80)));
 assert(!needsHostOrder(@[barRow,other,hostRow],900,416));
 NSRect host=NSMakeRect(100,200,900,600);
 NSInteger sides[]={1,3};
 for(int idx=0;idx<2;idx++){
  NSInteger side=sides[idx];
  NSRect box=docked(host,NSMakeSize(400,40),(PacerAnchor){side,.35,0});
  PacerAnchor snap=nearestEdge(host,box);assert(snap.edge==side&&fabs(snap.ratio-.35)<.003);
  NSRect moved=docked(NSOffsetRect(host,300,60),box.size,snap);
  assert(NSEqualRects(moved,NSOffsetRect(box,300,60)));
 }
 assert(nearestEdge(host,NSMakeRect(100,480,400,40)).edge==0);
 assert(nearestEdge(host,NSMakeRect(600,480,400,40)).edge==0);
 assert(nearestEdge(host,NSMakeRect(150,500,400,40)).edge==0);
 // A near-edge attachment must round-trip the drop, never clamp across
 // the host or discard the signed vertical offset.
 NSRect edgeBar = NSMakeRect(130,760,400,40);
 for (int dy = -22; dy <= 22; dy++) {
    NSRect drop = NSOffsetRect(edgeBar,0,dy);
    PacerAnchor snap = nearestEdge(host,drop);
    assert(snap.edge == 1 && NSEqualRects(drop,docked(host,drop.size,snap)));
 }
 assert(innerEdgeSnap(host, NSOffsetRect(edgeBar, 0, 14), NULL, 0) == 0);
 assert(innerEdgeSnap(host, NSOffsetRect(edgeBar, 0, -10), NULL, 0) == 1);
 assert(innerEdgeSnap(host, NSOffsetRect(edgeBar, 0, -19), NULL, 0) == 0);
 assert(innerEdgeSnap(host, NSOffsetRect(edgeBar, 0, -19), NULL, 1) == 1);
 assert(innerEdgeSnap(host, NSOffsetRect(edgeBar, 0, -21), NULL, 1) == 0);
 assert(nearestEdge(host,NSOffsetRect(edgeBar,0,23)).edge == 0);
 assert(nearestEdge(host,NSOffsetRect(edgeBar,-45,0)).edge == 0);
 assert(nearestEdge(host,NSOffsetRect(edgeBar,490,0)).edge == 0);
 [foldButton performClick:nil];assert(opened==0&&!summary.hidden&&panel.frame.size.height==40);
 PacerCapsuleSet(65);assert(!anchor.edge); NSRect fixedBar=panel.frame; PacerCapsuleSet(1);assert(anchor.edge&&NSEqualRects(panel.frame,fixedBar));
 // Isolated delivery; do not post a real workspace or lock event.
 NSNotificationCenter *fixture=[NSNotificationCenter new];observeWorkspace(fixture);
 [fixture postNotificationName:NSWorkspaceSessionDidResignActiveNotification object:nil];
 [fixture postNotificationName:NSWorkspaceScreensDidWakeNotification object:nil];assert(!sessionActive&&screensAwake);
 [fixture postNotificationName:NSWorkspaceSessionDidBecomeActiveNotification object:nil];assert(sessionActive);
 [fixture postNotificationName:NSWorkspaceDidHideApplicationNotification object:nil];
 [fixture postNotificationName:NSWorkspaceDidUnhideApplicationNotification object:nil];
 // Genie minimize/restore warp filtering: ignore transient bounding boxes, reveal on settle.
 testing = 0; fixtureMode = NO;
 data = (PacerGauge){1,0,0,0,80,90,10,20,30,40};
 NSRect steady = NSMakeRect(300, 248, 700, 532);
 processPolledHost(steady, 105543);
 processPolledHost(steady, 105543);
 assert(NSEqualRects(targetFrame, steady) && panel.visible);
 // Dragging moves origin without size change -> tracks immediately.
 NSRect dragged = NSMakeRect(340, 248, 700, 532);
 processPolledHost(dragged, 105543);
 assert(NSEqualRects(targetFrame, dragged) && !hostMinimizing);
 // Genie minimize stretches width across consecutive samples -> hides immediately at frame 2.
 processPolledHost(NSMakeRect(340, 248, 796, 532), 105543);
 assert(NSEqualRects(targetFrame, dragged) && !hostMinimizing);
 processPolledHost(NSMakeRect(340, 248, 1024, 532), 105543);
 assert(hostMinimizing && NSIsEmptyRect(targetFrame) && !panel.visible);
 // Mid-Genie frames must not re-show capsule.
 processPolledHost(NSMakeRect(911, 400, 882, 467), 105543);
 assert(hostMinimizing && !panel.visible);
 processPolledHost(NSZeroRect, 0);
 assert(!hostMinimizing && !panel.visible);
 // Deminiaturize warp frames must wait until host settles back to window frame.
 processPolledHost(NSMakeRect(1196, 300, 597, 371), 105543);
 assert(!panel.visible && NSIsEmptyRect(targetFrame));
 processPolledHost(NSMakeRect(543, 280, 1247, 533), 105543);
 assert(!panel.visible && NSIsEmptyRect(targetFrame));
 processPolledHost(dragged, 105543);
 assert(NSEqualRects(targetFrame, dragged) && panel.visible);
 // Zoom/tile resize (2 consecutive identical samples) settles cleanly without hiding.
 NSRect zoomed = NSMakeRect(100, 100, 1200, 800);
 processPolledHost(zoomed, 105543);
 assert(NSEqualRects(targetFrame, dragged));
 processPolledHost(zoomed, 105543);
 assert(NSEqualRects(targetFrame, zoomed) && !hostMinimizing && panel.visible);
 // Space boundary & slide filtering: capsule stays Space-bound (not CanJoinAllSpaces unless top=1),
 // ignores transient off-screen/cross-screen Space swipe coordinates, hides when Space A leaves, and restores on return.
 assert((panel.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces) == 0);
 assert((panel.collectionBehavior & NSWindowCollectionBehaviorFullScreenAuxiliary) != 0);
 NSRect scr = screenForHost(zoomed);
 NSRect slide1 = NSMakeRect(NSMaxX(scr) - 120, 100, 1200, 800);
 NSRect slide2 = NSMakeRect(NSMaxX(scr) + 280, 100, 1200, 800);
 processPolledHost(slide1, 105543);
 assert(NSEqualRects(targetFrame, zoomed) && !hostSpaceSliding);
 processPolledHost(slide2, 105543);
 assert(hostSpaceSliding && NSEqualRects(targetFrame, zoomed) && panel.visible);
 processPolledHost(zoomed, 105543);
 assert(!hostSpaceSliding && NSEqualRects(targetFrame, zoomed) && panel.visible);
 processPolledHost(slide1, 105543);
 processPolledHost(slide2, 105543);
 processPolledHost(NSZeroRect, 0);
 assert(!hostSpaceSliding && NSIsEmptyRect(targetFrame) && !panel.visible);
 processPolledHost(zoomed, 105543);
 assert(NSEqualRects(targetFrame, zoomed) && panel.visible);
 PacerCapsuleSet(1 | 8);
 assert((panel.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces) != 0);
 PacerCapsuleSet(1);
 assert((panel.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces) == 0);
 testing = 1; fixtureMode = YES;
 if(NSScreen.mainScreen){[panel setFrameOrigin:NSMakePoint(-100000,-100000)];constrain();assert(NSContainsRect((panel.screen?:NSScreen.mainScreen).visibleFrame,panel.frame));}
 data.ready=0;render();assert([summary.title isEqual:@"暂不可用"]&&!summary.toolTip&&!panel.visible);
 // Menu bar status item: visible even when hidden, right-click preferences, theme sync, and left-click summon.
 ensureStatusItem();
 assert(statusItem && statusItem.button && statusItem.visible);
 NSMenu *menu = [capsuleActions statusMenu];
 assert(menu.numberOfItems == 4 && menu.itemArray[2].isSeparatorItem);
 assert([menu.itemArray[0].title isEqual:@"语言"] && menu.itemArray[0].submenu.numberOfItems == 2);
 assert([menu.itemArray[1].title isEqual:@"主题"] && menu.itemArray[1].submenu.numberOfItems == 6);
 assert([menu.itemArray.lastObject.title isEqual:@"退出"] && menu.itemArray.lastObject.tag == 4);
 assert(menu.itemArray[0].submenu.itemArray[0].state == NSControlStateValueOn);
 [menu.itemArray[0].submenu performActionForItemAtIndex:1];
 assert(opened == 9 && langId == 1 && !panel.visible);
 menu = [capsuleActions statusMenu];
 assert([menu.itemArray[0].title isEqual:@"Language"] && [menu.itemArray[1].title isEqual:@"Theme"]);
 assert(menu.itemArray[0].submenu.itemArray[1].state == NSControlStateValueOn);
 assert([menu.itemArray[1].submenu.itemArray[1].title isEqual:@"Paper Bot"]);
 for (int th = 0; th <= 5; th++) {
  opened = -1;
  [menu.itemArray[1].submenu performActionForItemAtIndex:th];
  assert(opened == 9 && themeId == th && lastStatusTheme == th && !panel.visible);
  menu = [capsuleActions statusMenu];
  for (NSMenuItem *option in menu.itemArray[1].submenu.itemArray)
   assert((option.state == NSControlStateValueOn) == (option.tag == th));
 }
 [menu.itemArray[0].submenu performActionForItemAtIndex:0];
 assert(langId == 0);
 for (int th = 0; th <= 5; th++) {
  PacerCapsuleSetTheme(th);
  assert(lastStatusTheme == th && statusItem.button.image != nil);
  assert([capsuleActions statusMenu].itemArray[1].submenu.itemArray[th].state == NSControlStateValueOn);
 }
 hidden = YES; render();
 assert(statusItem.visible && !panel.visible);
 data = (PacerGauge){1,0,0,0,80,90,10,20,30,40};
 lastStatusMood = -1; PacerCapsuleSetTheme(4);
 assert(lastStatusTheme == 4 && lastStatusMood == 0);
 data.five = 10; render();
 assert(lastStatusMood == 2);
 testing = 0; fixtureMode = YES;
 targetFrame = NSMakeRect(300, 248, 700, 532); dockForeground = YES; expanded = NO; hidden = YES; render();
 statusBarLeftClick();
 assert(!hidden && panel.visible && !expanded);
 anchor.edge = 1;
 statusBarLeftClick();
 assert(expanded && panel.visible);
 opened = -1;
 applicationActivated(@"com.openai.codex");
 assert(opened == 6);
 PacerCollapse();
 assert(!expanded);
 expanded = NO; hidden = YES; data.ready = 0; render();
 statusBarLeftClick();
 assert(!hidden && expanded && panel.visible);
 PacerCollapse();
 assert(!expanded);
 testing = 1;
 data = (PacerGauge){1,2,0,0,80,90,10,20,30,40}; mode = 1;
 PacerCapsuleSetLang(1);
 assert(PacerCapsuleLang() == 1);
 assert([summary.title containsString:@"Wk"] && [summary.title containsString:@"left"] && [summary.title containsString:@"queued"]);
 assert([[capsuleActions statusMenu].itemArray.lastObject.title isEqualToString:@"Quit"]);
 PacerCapsuleSetLang(0);
 assert(PacerCapsuleLang() == 0);
 assert([summary.title containsString:@"周"] && [summary.title containsString:@"剩余"] && [summary.title containsString:@"待发"]);
 assert([[capsuleActions statusMenu].itemArray.lastObject.title isEqualToString:@"退出"]);
 checkUnavailable();
 [NSStatusBar.systemStatusBar removeStatusItem:statusItem];
 statusItem = nil;
 NSLog(@"AppKit capsule OK: three modes, percentage convention, attention, navigation, hidden unbound and privacy.");
}return 0;}
