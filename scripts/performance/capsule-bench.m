#import <assert.h>
#import "capsule.m"
static void action(int n){(void)n;}
int main(void){@autoreleasepool{
    [NSApplication sharedApplication];
    NSWindow *shell=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,610,680) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    PacerStartCapsule((__bridge void *)shell,1,0,1,action);
    NSRect host=NSInsetRect(NSScreen.mainScreen.visibleFrame,100,100);
    data=(PacerGauge){.ready=1,.wait=12,.five=70,.week=40};trackFrame(host);renderCurrent();
    PacerCapsuleSet(PacerCapsulePrefs()|128);
    for(int theme=0;theme<6;theme++){PacerCapsuleSetTheme(theme);for(int i=0;i<50;i++){@autoreleasepool{
        CFTimeInterval t=CACurrentMediaTime(); idleTick(YES,NO,NO); CFTimeInterval t2=CACurrentMediaTime();assert(idleMinimized);
        NSView *v=panel.contentView; NSBitmapImageRep *image=[v bitmapImageRepForCachingDisplayInRect:v.bounds];[v cacheDisplayInRect:v.bounds toBitmapImageRep:image];CFTimeInterval t3=CACurrentMediaTime();assert(image);
        idleTick(YES,YES,NO);CFTimeInterval t4=CACurrentMediaTime();assert(!idleMinimized);
        printf("%d,%d,%.6f,%.6f,%.6f\n",theme,i,(t2-t)*1000,(t3-t2)*1000,(t4-t3)*1000);
    }}}
    assert(!panel.visible);return 0;
}}
