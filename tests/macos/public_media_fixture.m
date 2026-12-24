// Render only this fixture's native capsule and production WKWebView, never the desktop.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <ImageIO/ImageIO.h>
#import "../../desktop/native/capsule.m"

// Never put the synthetic window in the user's window stack or activate it.
@interface MediaWindow : NSWindow
@end
@implementation MediaWindow
- (void)orderFront:(id)sender {(void)sender;}
- (void)orderFrontRegardless {}
- (void)makeKeyAndOrderFront:(id)sender {(void)sender;}
@end

static void tick(void) { [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.03]]; }
static void pauseFor(double seconds) {NSDate *end=[NSDate dateWithTimeIntervalSinceNow:seconds];while(end.timeIntervalSinceNow>0)tick();}
static id runJS(WKWebView *wv, NSString *code){
    __block BOOL done=NO; __block id result=nil; __block NSError *error=nil;
    [wv evaluateJavaScript:code completionHandler:^(id r,NSError *e){result=r;error=e;done=YES;}];
    NSDate *end=[NSDate dateWithTimeIntervalSinceNow:10];
    while(!done&&end.timeIntervalSinceNow>0)tick();
    if(!done||error){fprintf(stderr,"Fixture JS failed: %s\n",error.localizedDescription.UTF8String?:"timeout");exit(2);}
    return result;
}
static void action(int n){(void)n;}
static NSData *capture(WKWebView *wv) {
    // AppKit caches all native controls in their exact production window
    // bounds; WKWebView snapshot uses its own compositor. Combine these
    // two genuine view renders at the actual editor frame, not a desktop crop.
    NSView *v=panel.contentView;
    [v displayIfNeeded];
    NSBitmapImageRep *native=[[NSBitmapImageRep alloc]initWithBitmapDataPlanes:NULL pixelsWide:lround(NSWidth(v.bounds)*2) pixelsHigh:lround(NSHeight(v.bounds)*2) bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    native.size=v.bounds.size;
    [v cacheDisplayInRect:v.bounds toBitmapImageRep:native];
    NSImage *nativeImage=[[NSImage alloc]initWithSize:v.bounds.size];[nativeImage addRepresentation:native];
    NSImage *web=nil;
    if(expanded){
        __block NSImage *snap=nil;__block BOOL complete=NO;__block NSError *error=nil;
        WKSnapshotConfiguration *configuration=[WKSnapshotConfiguration new];
        configuration.snapshotWidth=@(NSWidth(wv.bounds)*2);
        configuration.afterScreenUpdates=YES;
        [wv takeSnapshotWithConfiguration:configuration completionHandler:^(NSImage *im,NSError *e){snap=im;error=e;complete=YES;}];
        NSDate *end=[NSDate dateWithTimeIntervalSinceNow:12];while(!complete&&end.timeIntervalSinceNow>0)tick();
        if(!snap){fprintf(stderr,"WK snapshot failed: %s\n",error.localizedDescription.UTF8String?:"timeout");exit(3);}
        web=snap;
    }
    NSSize size=v.bounds.size;
    NSInteger width=lround(size.width*2),height=lround(size.height*2);
    NSBitmapImageRep *out=[[NSBitmapImageRep alloc]initWithBitmapDataPlanes:NULL pixelsWide:width pixelsHigh:height bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    out.size=size;
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:out];
    [[NSColor clearColor] setFill];NSRectFillUsingOperation(NSMakeRect(0,0,size.width,size.height),NSCompositingOperationCopy);
    [nativeImage drawInRect:NSMakeRect(0,0,size.width,size.height) fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1];
    if(web){
        NSRect frame=[wv convertRect:wv.bounds toView:v];
        // Preserve the actual rounded outer card. Only its already-rounded
        // transparent border is clipped, never any of the editor content.
        [NSGraphicsContext saveGraphicsState];
        [[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(v.bounds,1,1) xRadius:9 yRadius:9] addClip];
        [web drawInRect:frame fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1];
        [NSGraphicsContext restoreGraphicsState];
    }
    [NSGraphicsContext restoreGraphicsState];
    return [out representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
}
static void saveImage(WKWebView *wv,NSString *dir,NSString *name){
    NSData *png=capture(wv);
    if(!png||![png writeToFile:[dir stringByAppendingPathComponent:name] atomically:YES])exit(4);
    printf("%s %.0fx%.0f pt\n",name.UTF8String,NSWidth(panel.frame),NSHeight(panel.frame));
}
static void gif(NSString *dir,NSArray<NSString*> *names,NSArray<NSNumber*> *delays){
    NSURL *dest=[NSURL fileURLWithPath:[dir stringByAppendingPathComponent:@"06-window-walkthrough.gif"]];
    CGImageDestinationRef d=CGImageDestinationCreateWithURL((__bridge CFURLRef)dest,CFSTR("com.compuserve.gif"),names.count,NULL);
    if(!d)exit(6);
    CGImageDestinationSetProperties(d,(__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImagePropertyGIFDictionary:@{(__bridge NSString*)kCGImagePropertyGIFLoopCount:@0}});
    for(NSUInteger i=0;i<names.count;i++){
        NSURL *url=[NSURL fileURLWithPath:[dir stringByAppendingPathComponent:names[i]]];
        CGImageSourceRef source=CGImageSourceCreateWithURL((__bridge CFURLRef)url,NULL);
        if(!source)exit(6);
        CGImageRef im=CGImageSourceCreateImageAtIndex(source,0,NULL);if(!im)exit(6);
        CGImageDestinationAddImage(d,im,(__bridge CFDictionaryRef)@{(__bridge NSString*)kCGImagePropertyGIFDictionary:@{(__bridge NSString*)kCGImagePropertyGIFDelayTime:delays[i]}});
        CGImageRelease(im);CFRelease(source);
    }
    if(!CGImageDestinationFinalize(d))exit(6);CFRelease(d);
}
int main(int argc,char **argv){@autoreleasepool{
    if(argc!=3)return 2;
    NSString *html=[NSString stringWithContentsOfFile:[NSString stringWithUTF8String:argv[1]] encoding:NSUTF8StringEncoding error:NULL];
    NSString *dir=[NSString stringWithUTF8String:argv[2]];if(!html)return 2;
    [NSApplication sharedApplication];[NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    WKWebViewConfiguration *conf=[WKWebViewConfiguration new];
    conf.websiteDataStore=[WKWebsiteDataStore nonPersistentDataStore];
    if(@available(macOS 14,*))conf.preferences.inactiveSchedulingPolicy=WKInactiveSchedulingPolicyNone;
    MediaWindow *window=[[MediaWindow alloc]initWithContentRect:NSMakeRect(-10000,-10000,464,724) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    WKWebView *wv=[[WKWebView alloc]initWithFrame:NSMakeRect(0,0,464,660) configuration:conf];window.contentView=wv;
    PacerStartCapsule((__bridge void*)window,1,0,1,action);
    customWidth=464;customEditorHeight=660;mode=2;themeId=1;
    long long now=(long long)NSDate.date.timeIntervalSince1970;
    data=(PacerGauge){.ready=1,.five=72,.week=58,.wait=0,.updated=now,.freset=now+7200,.wreset=now+259200};
    trackFrame(NSInsetRect(NSScreen.mainScreen.visibleFrame,50,40));
    renderCurrent();
    restingFrame=panel.frame;expanded=YES;expandedUp=NO;renderCurrent();
    [wv loadHTMLString:html baseURL:[NSURL URLWithString:@"https://pacer-public-fixture.invalid/"]];
    BOOL ready=NO;for(int i=0;i<200&&!ready;i++){tick();ready=[runJS(wv,@"!!document.querySelector('.home-heading-actions > .primary')&&!document.querySelector('.home-heading-actions > .primary').disabled") boolValue];}
    if(!ready)return 5;
    pauseFor(.5);saveImage(wv,dir,@"01-full-overview.png");
    runJS(wv,@"document.querySelector('.home-heading-actions > .primary').click();true");pauseFor(.55);
    if(![runJS(wv,@"!!document.querySelector('.compose textarea')") boolValue])return 7;
    PacerSetEditing(1);saveImage(wv,dir,@"03-full-empty-form.png");
    runJS(wv,@"const field=document.querySelector('.compose textarea');Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set.call(field,'请检查示例项目的测试，并总结结果。');field.dispatchEvent(new Event('input',{bubbles:true}));true");pauseFor(.35);
    saveImage(wv,dir,@"04a-form-typed.png");
    runJS(wv,@"document.querySelectorAll('.compose .segments button')[1].click();document.activeElement.blur();true");pauseFor(1.0);
    if(![runJS(wv,@"document.querySelectorAll('.compose .segments button')[1].getAttribute('aria-pressed')==='true'&&document.querySelector('.compose textarea').value.length>5") boolValue])return 7;
    if(![runJS(wv,@"getComputedStyle(document.querySelectorAll('.compose .segments button')[1]).backgroundColor!=='rgba(0, 0, 0, 0)'") boolValue])return 7;
    saveImage(wv,dir,@"04-full-example-form.png");
    runJS(wv,@"document.querySelector('.compose-pane:not([aria-hidden=true]) .btn-back').click();true");pauseFor(.3);
    if([runJS(wv,@"!!document.querySelector('.discard-bar')") boolValue]){runJS(wv,@"document.querySelector('.discard-bar .btn-danger').click();true");pauseFor(.5);}
    PacerSetEditing(0);
    if(![runJS(wv,@"!document.querySelector('.compose textarea')&&fixture.tasks.length===0&&fixture.saves.length===0") boolValue])return 7;
    saveImage(wv,dir,@"01b-return-home.png");
    runJS(wv,@"document.querySelector('#capsule-settings').open=true;true");pauseFor(.2);
    runJS(wv,@"window.scrollTo(0,document.documentElement.scrollHeight);true");pauseFor(.3);
    saveImage(wv,dir,@"02-full-settings.png");
    gif(dir,@[@"01-full-overview.png",@"03-full-empty-form.png",@"04a-form-typed.png",@"04-full-example-form.png",@"01b-return-home.png",@"02-full-settings.png"],@[@2,@2,@2,@3,@2,@3]);
    [[NSFileManager defaultManager]removeItemAtPath:[dir stringByAppendingPathComponent:@"04a-form-typed.png"] error:NULL];
    [[NSFileManager defaultManager]removeItemAtPath:[dir stringByAppendingPathComponent:@"01b-return-home.png"] error:NULL];
    PacerCollapse();pauseFor(.15);
    saveImage(wv,dir,@"07-collapsed-window.png");
    PacerCapsuleSet(PacerCapsulePrefs()|128);
    setIdleMinimized(YES,NO);pauseFor(.15);
    if(!idleMinimized||!miniView||miniView.hidden)return 8;
    saveImage(wv,dir,@"08-minimized-ring.png");
    [wv stopLoading];[window orderOut:nil];
    return 0;
}}
