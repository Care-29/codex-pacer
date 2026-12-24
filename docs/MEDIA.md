# Interface preview / 界面演示

[中文首页](../README.zh-CN.md) · [English home](../README.md)

**All media below are actual production AppKit/WKWebView UI rendered in an isolated offscreen synthetic fixture. No real Codex account, private conversation, desktop capture or message submission is involved.** The usage values, reset timestamps, thresholds, pending count and connected banner are synthetic. The Chinese UI is shown; the product also supports English.

**以下全部为实际生产 AppKit/WKWebView 界面的离屏合成演示。** 未连接真实 Codex、未读取真实账号、会话或桌面、未发送消息；所有额度、重置、阈值、待发数及「已连接」均为示例状态。界面展示中文版本，产品支持英语。

## Complete expanded window / 完整展开浮窗

| Overview 主页 | Settings 设置 |
| --- | --- |
| <img src="public-media/01-full-overview.png" width="330" alt="Full overview synthetic quota"> | <img src="public-media/02-full-settings.png" width="330" alt="Full settings synthetic quota"> |
| Both usage windows and empty pending list. 双窗口用量与待发列表。 | Complete settings, protection and floating controls. 完整保护与浮窗设置。 |

| Empty form 空表单 | Example 30-minute form 示例 |
| --- | --- |
| <img src="public-media/03-full-empty-form.png" width="330" alt="Full empty scheduled message form"> | <img src="public-media/04-full-example-form.png" width="330" alt="Full form with anonymous example and 30 minute preset"> |
| Starting to schedule a message. 新建消息。 | Anonymous example and 30-minute delay selected, **not submitted or sent**. 匿名示例及 30 分钟，**未提交、未发送**。 |

## Compact states / 收起及最小化

<img src="public-media/07-collapsed-window.png" width="416" alt="Entire collapsed usage bar with synthetic data">

Complete quota bar / 完整条形额度浮窗。

<img src="public-media/08-minimized-ring.png" width="54" alt="Entire minimized dual-ring window with synthetic data">

Complete minimized ring: outer five-hour, inner weekly; center pending count / 完整最小化双环：外环 5 小时，内环每周，中心待发数。

## Walkthrough / 操作演示

<p align="center"><img src="public-media/06-window-walkthrough.gif" width="370" alt="Six synthetic UI steps: overview, empty form, example message, 30 minute delay, back and settings"></p>

This 14-second, six-frame step-by-step GIF uses actual UI snapshots: overview → empty form → anonymous example → 30-minute delay → return → settings. It is not a continuous screen recording or a delivery demonstration. No live account or model turn is used. / 14 秒、6 帧实际界面步骤快照，依次展示主页、新建、填写示例、选择 30 分钟、返回和设置。并非连续录屏、真实送达或回复演示。

The original capture of an earlier isolated real delivery is intentionally excluded. No public replacement is provided that implies verified real delivery. A new real delivery demonstration would require explicit approval of its isolated account, target, text and operation. Original captures stay private and unchanged. / 旧真实投递演示不公开，也不以模拟素材冒充真实发送。若需新增真实送达演示，须另行明确授权隔离账号、目标、正文和操作；原件保持私有、原样保留。

## Reproduce / 复现

Run the dedicated capture script on the verified macOS developer environment after building frontend assets:

```sh
./scripts/capture-public-media.sh
```

It uses actual UI code, a fixed synthetic demo date and quota, and an isolated offscreen fixture; save/submission IPC is rejected. It creates the approved images and GIF, not a screenshot of the user's desktop. Review output and metadata before adding any future media. / 独立生成当前产品界面，不截取用户桌面或接触真实账号；保存/提交 IPC 拒绝。新图仍需审阅画面与元数据。
