#import <AppKit/AppKit.h>

// Event subscription is intentionally observation-only. No app URL/launch,
// identity, protocol or delivery capability is part of this API.
typedef void (^PacerPresenceChanged)(BOOL possibleDesktop);
id PacerObserveDesktop(NSNotificationCenter *center, NSString *target,
                       BOOL (^sample)(void), PacerPresenceChanged changed);
void PacerCancelObservation(id subscription);
void PacerStartDesktopObservation(void (*changed)(int));
int PacerExistingCodexPID(void);
