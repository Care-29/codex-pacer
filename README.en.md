# Codex Pacer

[简体中文](README.md) · [User guide](docs/USER_GUIDE.en.md) · [How it works](docs/HOW_IT_WORKS.en.md)

**Hit your five-hour Codex limit? Line up your next task before it resets.**

Codex Pacer is an independent floating companion for Codex desktop on macOS. Even when your five-hour allowance is exhausted, if your account and usage can be verified, choose a conversation, write the next task and schedule a message for after the displayed estimated reset. Pacer rechecks usage and protection at the scheduled time and queues only when eligible. It neither increases your limits nor replaces Codex.

## Features

- **Line up your next task:** schedule a message to a verifiable conversation even when usage is exhausted. Choose a local time after the estimated reset or a delay; edit, pause, resume or cancel before queueing.
- **Usage at a glance:** five-hour and weekly remaining or used percentages, estimated resets and refresh state; expanded panel, compact bar and dual-ring minimization.
- **Limit protection:** independent remaining thresholds pause Pacer’s not-yet-queued messages when either is reached or crossed; recheck after recovery.
- **Message history:** account-scoped text, independent delivery/execution states, versions and attempt timeline. Queue acceptance is not completion.
- **Floating controls:** drag, follow Codex, stay on top, choose themes and switch Chinese or English; restore a hidden window via the menu bar.

## Interface preview

<p align="center"><img src="docs/public-media/01-full-overview.png" width="370" alt="Complete expanded Codex Pacer window with synthetic limits and empty task list"></p>

> Actual AppKit and WebView UI rendered offscreen with synthetic demo data. No real Codex connection or message submission. Usage, reset times and the displayed connected state are simulated.

| Collapsed bar | Minimized ring |
| --- | --- |
| <img src="docs/public-media/07-collapsed-window.png" width="310" alt="Complete collapsed bar with synthetic data"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="Complete dual ring with synthetic data"> |

[Full UI walkthrough GIF (no message sent)](docs/public-media/06-window-walkthrough.gif) · [Settings, forms and complete screenshots](docs/MEDIA.md)

## Get started: plan the next task for after usage recovers

**0.1.0 source release · MIT License.** The source is available; no formally signed or notarized DMG is distributed at this time.

Verified environment: Apple Silicon Mac, macOS 26.6.2; Codex desktop running and signed in from the standard Applications location. Pacer must verify current identity and both usage windows. Other macOS versions, Intel, Windows, Linux and compatibility with all Codex versions remain unverified.

1. Build locally on Apple Silicon macOS using the steps below. See [release preparation](docs/RELEASE.md) for the distinction between local builds and binary distribution.
2. Suppose your five-hour allowance is exhausted and Pacer shows an estimated reset at 9:00 PM (example). Verify the current account and usage.
3. Choose **New scheduled message**, select an existing conversation and write the next task, such as “Continue the remaining tests.” Choose 9:05 PM as the scheduled local time, acknowledge the native queue explanation and save.
4. Optionally enable limit protection and set the two remaining thresholds. Keep the Mac awake and both apps running. If usage is still insufficient or protection is active at the scheduled time, the message waits; it is queued only after recovery and other checks pass.

This schedules a time after the estimated reset; it is not a true reset-event trigger. Waiting for limits or protection during normal online checks does not consume the missed-send allowance. If Pacer misses checks for more than one hour in total after the deadline, reschedule the message.

[Complete user guide and FAQ](docs/USER_GUIDE.en.md)

## Important limitations

Pacer verifies account, usage and target through local Codex desktop index and bundled CLI interfaces that may change with versions. Submission is attempted only with verifiable identity, quota, target and prior attempt evidence. Queued messages may wait until their original conversation is opened. Queue acceptance does not guarantee model execution, replies, precise timing or unattended operation. Genuine reset-event triggers, native interruption and automatic conversation creation are not supported in ordinary mode. Pacer cannot send when exited, asleep, identity mismatches or usage is stale. Ambiguous delivery is not automatically replayed.

## Build from source

On Apple Silicon macOS, install Xcode Command Line Tools, Rust/Cargo, Node.js and Python 3.11+ (`tomllib` is required by the release script). Node 22 and Rust 1.100 were used locally; minimum versions and clean-machine setup remain unverified.

```sh
npm ci
./scripts/build-local.sh
```

The command prints the local application path. See [release preparation](docs/RELEASE.md) for DMG, and [development](docs/DEVELOPMENT.md) for tests and simulations. Synthetic tests do not verify real account delivery.

## Learn more

- [User guide](docs/USER_GUIDE.en.md) · [中文使用手册](docs/USER_GUIDE.zh-CN.md)
- [How it works and privacy](docs/HOW_IT_WORKS.en.md) · [中文工作原理](docs/HOW_IT_WORKS.zh-CN.md)
- [Release preparation and validation](docs/RELEASE.md)

## License

Codex Pacer’s own code is provided under the [MIT License](LICENSE). Third-party dependencies retain their own licenses; see [third-party notices](third-party/release-notices/README.md). Codex Pacer is not affiliated with OpenAI.
