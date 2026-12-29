# Codex Pacer user guide

[简体中文](USER_GUIDE.zh-CN.md) · [Home](../README.md) · [How it works](HOW_IT_WORKS.en.md)

## Install and connect

### Windows x64

[Windows x64 EXE](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS) · [Release notes](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1)

The installer is unsigned and requires WebView2. Open the Microsoft Store version of Codex and sign in first. In the download folder, run the command below in PowerShell. Compare the result with the Windows checksum before opening the installer.

```powershell
Get-FileHash .\Codex-Pacer-0.1.0-windows-x64-setup.exe -Algorithm SHA256
```

### macOS · Apple Silicon

Version 0.1.0 is an early preview for Apple Silicon macOS, built and locally validated on macOS 26.6.2. Intel and other operating system versions are not promised. Download the [DMG](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg) and [SHA256SUMS](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS) into the same directory and run:

```sh
shasum -a 256 -c SHA256SUMS
```

After verification, open the DMG, drag Codex Pacer to Applications, eject the disk image, and try opening the app.

**Security notice:** This preview is ad-hoc signed only, without Developer ID signing or Apple notarization. Gatekeeper may block it. SHA-256 checks content integrity, not malware or developer identity. If macOS only reports an unidentified developer or that Apple cannot check for malicious software, consider the per-app **Open Anyway** option in System Settings → Privacy & Security only if you trust this repository, have verified the file and accept the risk; follow [Apple’s official guidance](https://support.apple.com/en-us/102445), if permitted by your system. If the checksum fails, macOS reports damage or malicious content, or the source is uncertain, do not run it. Do not disable global Gatekeeper protections. Formal signing and notarization remain pending; see [release preparation](RELEASE.md).

Codex desktop must run as a unique eligible instance from the standard Applications location and be signed in. Pacer does not launch Codex or sign you in, or trust a separately installed CLI as desktop identity. Ordinary launch requires no `--demo`; demo mode is simulation. Bring back the window from the menu bar, and use its context menu for themes, languages and quit.

## Recommended workflow: hit the five-hour limit? Plan the next task

You don't have to wait for the reset before planning what to do next. Even with 0% of your five-hour allowance remaining, you can save a scheduled message if the current account and usage can still be verified.

1. Check the displayed estimated five-hour reset, for example 9:00 PM (example), and choose **New scheduled message** or the plus in the usage bar.
2. Explicitly select a verifiable existing project/conversation; disambiguate matching titles. Cloud or older conversations without required local identity evidence cannot be used.
3. Write the next task, e.g. “Continue checking the remaining failing tests and summarize your findings first.” Select a local date/time after the estimated reset (e.g. 9:05 PM) or choose a relative delay. On first submission, acknowledge the native queue explanation; saving creates a pending plan.
4. Optionally enable limit protection and set remaining thresholds for five-hour and weekly usage. If usage is still insufficient or either window is at or below its threshold at the scheduled time, the message waits. After recovery, Pacer rechecks account, target, both limits, protection and previous attempts; it queues only when eligible. Codex may need the target conversation opened. Queued does not mean replied or completed.

This is not a genuine reset-event trigger. Estimated reset times can change, so choose an appropriate scheduled time. Waiting for limit recovery or protection during normal online checks does not consume the missed-send allowance. If exit, sleep or unavailable connections/verification prevents Pacer from checking for more than one hour in total after the deadline, reschedule.

Relative delays begin at save, with 15/30/60-minute presets and custom duration. Before native queue submission you may edit, pause, resume or cancel. Closing/collapsing the panel keeps the background process running; keep the Mac awake and Pacer and Codex running. The on-demand idle-sleep assertion cannot guarantee operation through lid closure, explicit sleep or power loss.

## View and adjust the window

The top shows five-hour and weekly usage and estimated resets. Displaying used rather than remaining percentages does not change protection thresholds. Unknown usage is not zero; stale usage is marked and sending pauses. Retry refreshes without overriding checks.

Collapse the full window into a compact bar; choose minimal, standard or detailed display modes. Drag to move it, and use detach to choose whether it follows Codex; dragging does not automatically change the switch. Keep-on-top is independent. **Minimize floating window** folds into a dual ring on pointer exit and restores on hover: outer ring five-hour, inner weekly, center pending count. Active interaction is not interrupted. Hiding is separate; use the menu bar to restore.

## Limit protection and history

Choose the current account's five-hour and weekly **remaining** thresholds in settings. If either falls at or below its threshold, Pacer pauses its own not-yet-queued messages. On recovery, other safety conditions are still rechecked. Already queued and native running work are unaffected; Pacer does not block other Codex usage.

Message history shows about 90 days of current-account records, with filters and details for text, versions and attempts. Delivery and execution are independent: queued means verified native acceptance; a definite sending error is not proof of model execution failure; ambiguity requires checking the original conversation and using the manual resolution flow. No automatic replay. Unknown execution is not completion or cancellation. Older unsaved history is not reconstructed.

## FAQ

| Situation | What to do |
| --- | --- |
| Usage times out or is stale | Check that Codex is running, signed in and connected; retry refresh. Last-known values are display only. |
| Missing conversation | It must have a verifiable local desktop index under the current account. Do not substitute a matching name. |
| Due but not sent | If limits or protection still block sending, keep both apps running and wait for recovery; otherwise review account, pause, target or ambiguous receipt explanations. Reschedule if checks were unavailable for more than one hour in total after the deadline. |
| Queued but no reply | Open the original target to check its native queue. Pacer does not guarantee execution or replies. |
| Trigger on reset, create threads, stop Codex? | Real reset triggers, automatic thread creation and native interruption are not available in ordinary mode. Demo features are not ordinary capabilities. |
| Uninstall? | Quit and remove the app. Tasks, history and preferences remain in its dedicated local Application Support directory. Check unresolved items and backups before independently deleting data. |

Pacer stores pending/history text and settings in permission-restricted, account-partitioned local SQLite, without claiming additional encryption. Pacer does not store sign-in credentials in its own database, dump raw interface responses or operate a separate cloud relay; submitted messages are processed by Codex services. Do not share real usage, resets, conversation details, databases or diagnostic output. See [how it works](HOW_IT_WORKS.en.md).
