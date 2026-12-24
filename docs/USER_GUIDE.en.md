# Codex Pacer user guide

[简体中文](USER_GUIDE.zh-CN.md) · [Home](../README.en.md) · [How it works](HOW_IT_WORKS.en.md)

## Install and connect

The 0.1.0 source release targets Apple Silicon macOS, built and verified locally on macOS 26.6.2. There is no public DMG download at present. Formal signing, notarization, clean-system and other platform validation are pending; see [release preparation](RELEASE.md). For a future distribution-ready DMG, open it and drag the application to Applications, then launch. Gatekeeper may reject the current candidate; do not weaken system security.

Codex desktop must run as a unique eligible instance from the standard Applications location and be signed in. Pacer does not launch Codex or sign you in, or trust a separately installed CLI as desktop identity. Ordinary launch requires no `--demo`; demo mode is simulation. Bring back the window from the menu bar, and use its context menu for themes, languages and quit.

## View and adjust the window

The top shows five-hour and weekly usage and estimated resets. Displaying used rather than remaining percentages does not change protection thresholds. Unknown usage is not zero; stale usage is marked and sending pauses. Retry refreshes without overriding checks.

Collapse the full window into a compact bar; choose minimal, standard or detailed display modes. Drag to move it, and use detach to choose whether it follows Codex; dragging does not automatically change the switch. Keep-on-top is independent. **Minimize floating window** folds into a dual ring on pointer exit and restores on hover: outer ring five-hour, inner weekly, center pending count. Active interaction is not interrupted. Hiding is separate; use the menu bar to restore.

## Schedule your first message

1. Choose **New scheduled message** or the plus in the usage bar.
2. Explicitly select a verifiable project/conversation; disambiguate matching titles. Cloud or older conversations without required local identity evidence cannot be used.
3. Enter text, e.g. “Continue checking the remaining failing tests and summarize your findings first.” Choose local date/time or a delay. Use available 15/30/60-minute presets or a custom duration; delay begins at save.
4. On first submission, explicitly accept the native queue explanation. Successful save creates a pending plan, not an immediate delivery.
5. At the due time Pacer rechecks account, target, usage, protection and previous attempts before queueing. Codex may need the target conversation opened. Queued does not mean replied or completed.

Before native queue submission you may edit, pause, resume or cancel. Closing/collapsing the panel does not quit background operation. Quitting stops it and warns about unfinished items. Scheduling during Mac sleep is not guaranteed; the on-demand idle-sleep assertion cannot guarantee operation through lid closure, explicit sleep or power loss. A missed deadline beyond an hour requires rescheduling.

## Limit protection and history

Choose the current account's five-hour and weekly **remaining** thresholds in settings. If either falls at or below its threshold, Pacer pauses its own not-yet-queued messages. On recovery, other safety conditions are still rechecked. Already queued and native running work are unaffected; Pacer does not block other Codex usage.

Message history shows about 90 days of current-account records, with filters and details for text, versions and attempts. Delivery and execution are independent: queued means verified native acceptance; a definite sending error is not proof of model execution failure; ambiguity requires checking the original conversation and using the manual resolution flow. No automatic replay. Unknown execution is not completion or cancellation. Older unsaved history is not reconstructed.

## FAQ

| Situation | What to do |
| --- | --- |
| Usage times out or is stale | Check that Codex is running, signed in and connected; retry refresh. Last-known values are display only. |
| Missing conversation | It must have a verifiable local desktop index under the current account. Do not substitute a matching name. |
| Due but not sent | Review protection, usage, account, pause, target and ambiguous receipt explanations. Pacer does not force sends after exit, sleep or beyond catch-up limits. |
| Queued but no reply | Open the original target to check its native queue. Pacer does not guarantee execution or replies. |
| Trigger on reset, create threads, stop Codex? | Real reset triggers, automatic thread creation and native interruption are not available in ordinary mode. Demo features are not ordinary capabilities. |
| Uninstall? | Quit and remove the app. Tasks, history and preferences remain in its dedicated local Application Support directory. Check unresolved items and backups before independently deleting data. |

Pacer stores pending/history text in local account-partitioned SQLite. Do not share real usage, resets, conversation details, databases or diagnostic output. See [how it works](HOW_IT_WORKS.en.md).
