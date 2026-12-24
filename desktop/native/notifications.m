#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>
typedef void (*PacerPermission)(int);
// 0 = not requested, 1 = allowed, 2 = denied, 3 = unavailable. Bundle-only;
// no account, task body, target name or other user contents are included.
void PacerNotificationAccess(int request, PacerPermission result) {
    @autoreleasepool {
        if (![NSBundle.mainBundle.bundleURL.pathExtension isEqualToString:@"app"]) {result(3);return;}
        UNUserNotificationCenter *center = UNUserNotificationCenter.currentNotificationCenter;
        if (request) {
            [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                                 completionHandler:^(BOOL granted, NSError *error) {
                result(error ? 3 : (granted ? 1 : 2));
            }];
        } else {
            [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *s) {
                switch(s.authorizationStatus) {
                    case UNAuthorizationStatusAuthorized:
                    case UNAuthorizationStatusProvisional: result(1);break;
                    case UNAuthorizationStatusDenied: result(2);break;
                    case UNAuthorizationStatusNotDetermined: result(0);break;
                    default: result(3);break;
                }
            }];
        }
    }
}
void PacerPostGuardNotice(PacerPermission result) {
    @autoreleasepool {
        UNMutableNotificationContent *content=[UNMutableNotificationContent new];
        content.title=@"Codex Pacer · 模拟额度保护";
        content.body=@"保护条件已触发。打开 Pacer 查看适用规则。";
        UNNotificationRequest *req=[UNNotificationRequest requestWithIdentifier:NSUUID.UUID.UUIDString content:content trigger:nil];
        [UNUserNotificationCenter.currentNotificationCenter addNotificationRequest:req withCompletionHandler:^(NSError *error){if(error) result(3);}];
    }
}
