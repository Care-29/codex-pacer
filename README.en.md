# Codex Pacer

[简体中文](README.md) · [User guide](docs/USER_GUIDE.en.md) · [How it works](docs/HOW_IT_WORKS.en.md)

**Keep Codex limits in view and schedule your next message in advance.**

Codex Pacer is an independent floating utility for Codex desktop users on macOS. Check your five-hour and weekly limits without repeatedly opening usage settings and schedule a message to a specific Codex conversation, for example a reminder to continue a task in 30 minutes. Pacer neither increases your limits nor replaces Codex.

## Features

- **Usage at a glance:** remaining or used percentages, estimated resets and refresh state; expanded panel, compact bar and dual-ring minimization.
- **Scheduled messages:** explicitly select a verifiable conversation for the current account and choose a local time or delay. Edit, pause, resume or cancel before queuing.
- **Limit protection:** independent remaining thresholds pause Pacer's own pending sends when either is reached; recheck before resuming on recovery.
- **Message history:** account-scoped text, independent delivery/execution states, versions and attempt timeline. Queue acceptance is not completion.
- **Floating controls:** drag, follow Codex, stay on top, choose themes and switch Chinese or English; restore a hidden window via the menu bar.

## Interface preview

<p align="center"><img src="docs/public-media/01-full-overview.png" width="370" alt="Complete expanded Codex Pacer window with synthetic limits and empty task list"></p>

> Actual AppKit and WebView UI rendered offscreen with synthetic demo data. No real Codex connection or message submission. Usage, reset times and the displayed connected state are simulated.

| Collapsed bar | Minimized ring |
| --- | --- |
| <img src="docs/public-media/07-collapsed-window.png" width="310" alt="Complete collapsed bar with synthetic data"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="Complete dual ring with synthetic data"> |

[Full UI walkthrough GIF (no message sent)](docs/public-media/06-window-walkthrough.gif) · [Settings, forms and complete screenshots](docs/MEDIA.md)

## Get started

**0.1.0 source release · MIT License.** The source is available; no formally signed or notarized DMG is distributed at this time.

Verified environment: Apple Silicon Mac, macOS 26.6.2; Codex desktop running and signed in from the standard Applications location. Pacer must verify current identity and both usage windows. Other macOS versions, Intel, Windows, Linux and compatibility with all Codex versions remain unverified.

1. Build locally on Apple Silicon macOS using the steps below. See [release preparation](docs/RELEASE.md) for the distinction between local builds and binary distribution.
2. Open Codex, sign in and wait for Pacer to verify usage.
3. Expand the window, choose **New scheduled message**, select a conversation, time and text; acknowledge the native queue explanation on first submission.
4. Keep the Mac awake and both apps running; follow the pending list and history.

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
