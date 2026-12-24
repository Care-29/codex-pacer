#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
static void tick(void) { [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.03]]; }
static id js(WKWebView *wv, NSString *code) {
    __block id value=nil; __block NSError *error=nil; __block BOOL done=NO;
    [wv evaluateJavaScript:code completionHandler:^(id x,NSError *e){value=x;error=e;done=YES;}];
    NSDate *end=[NSDate dateWithTimeIntervalSinceNow:8];
    while(!done&&end.timeIntervalSinceNow>0)tick();
    if(!done||error){fprintf(stderr,"JS failure: %s\n",error.userInfo.description.UTF8String?:"timeout");exit(2);}
    return value;
}
int main(int argc,char **argv) {@autoreleasepool {
    if(argc!=2)return 2;
    NSString *html=[NSString stringWithContentsOfFile:[NSString stringWithUTF8String:argv[1]] encoding:NSUTF8StringEncoding error:NULL];
    if(!html)return 2;
    [NSApplication sharedApplication];[NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    for(NSNumber *width in @[@360,@610]){
        WKWebViewConfiguration *conf=[WKWebViewConfiguration new];conf.websiteDataStore=[WKWebsiteDataStore nonPersistentDataStore];
        if(@available(macOS 14,*))conf.preferences.inactiveSchedulingPolicy=WKInactiveSchedulingPolicyNone;
        NSRect rect=NSMakeRect(-10000,-10000,width.doubleValue,722);
        NSWindow *window=[[NSWindow alloc]initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        WKWebView *wv=[[WKWebView alloc]initWithFrame:NSMakeRect(0,0,width.doubleValue,722) configuration:conf];window.contentView=wv;
        [wv loadHTMLString:html baseURL:[NSURL URLWithString:@"https://pacer-history-fixture.invalid/"]];
        BOOL ready=NO; for(int i=0;i<200&&!ready;i++){tick();ready=[js(wv,@"typeof runHistoryFixture==='function' && !!document.querySelector('.history-entry')") boolValue];}
        if(!ready){fprintf(stderr,"Fixture did not mount.\n");return 3;}
        NSString *test=[NSString stringWithFormat:@"window.fixtureResult='running';runHistoryFixture(%@,%@).then(r=>window.fixtureResult='OK '+r,e=>window.fixtureResult='FAIL '+e.message);true",width,width.integerValue==360?@"true":@"false"];
        js(wv,test);
        NSString *status=@"running"; NSDate *deadline=[NSDate dateWithTimeIntervalSinceNow:30];
        while([status isEqualToString:@"running"]&&deadline.timeIntervalSinceNow>0){tick();status=js(wv,@"fixtureResult");}
        printf("%spx %s\n",width.stringValue.UTF8String,status.UTF8String);
        if(![status hasPrefix:@"OK "])return 2;
        [wv stopLoading];
    }
    return 0;
}}
