<p align="center">
  <img src="desktop/icons/128x128@2x.png" alt="Codex Pacer application icon" width="104">
</p>
<h1 align="center">Codex Pacer</h1>
<p align="center"><strong>Hit your five-hour Codex limit? Line up your next task before it resets.</strong></p>
<p align="center">Write the next task for an existing conversation and schedule it for after the estimated reset. Pacer rechecks eligibility before queueing.</p>
<p align="center">
  <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg"><strong>⬇ Download DMG · Apple Silicon</strong></a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0">Release page</a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS">SHA-256</a><br>
  <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe"><strong>⬇ Download EXE · Windows x64</strong></a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1">Release page</a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS">SHA-256</a>
</p>
<p align="center"><code>v0.1.0</code> · Early preview · Apple Silicon macOS · Windows x64 · <a href="LICENSE">MIT</a></p>
<p align="center"><a href="https://care-29.github.io/codex-pacer/en/"><strong>Website / User guide</strong></a> · <a href="README.zh-CN.md">简体中文</a> · <a href="docs/USER_GUIDE.en.md">User guide</a> · <a href="docs/RELEASE.md">Versions &amp; installation</a> · <a href="docs/HOW_IT_WORKS.en.md">How it works</a></p>

> **Windows x64** · The installer is unsigned and requires WebView2. Open the Microsoft Store version of Codex and sign in first.
>
> **macOS** · This early preview is ad-hoc signed and not notarized by Apple. Gatekeeper may block launch; verify the downloaded SHA-256 and read the [installation precautions](docs/USER_GUIDE.en.md#install-and-connect) before use. Verified on Apple Silicon / macOS 26.6.2.

## Interface preview

| Usage and the next task | UI walkthrough (synthetic data, no message sent) |
| :---: | :---: |
| <img src="docs/public-media/01-full-overview.png" width="320" alt="Complete expanded window with example quota and pending messages"> | <img src="docs/public-media/06-window-walkthrough.gif" width="320" alt="Complete walkthrough with synthetic data, no real account connection or message submission"> |

| Collapsed usage bar | Minimized dual ring |
| :---: | :---: |
| <img src="docs/public-media/07-collapsed-window.png" width="300" alt="Complete collapsed bar, synthetic data"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="Complete dual ring, synthetic data"> |

[Settings, forms and complete screenshots](docs/MEDIA.md)

## Features

- **Line up your next task:** schedule a message to a verifiable conversation even when usage is exhausted. Choose a local time after the estimated reset or a delay; edit, pause, resume or cancel before queueing.
- **Usage at a glance:** five-hour and weekly remaining or used percentages, estimated resets and refresh state; expanded panel, compact bar and dual-ring minimization.
- **Limit protection:** independent remaining thresholds pause Pacer’s not-yet-queued messages when either is reached or crossed; recheck after recovery.
- **Message history:** account-scoped text, independent delivery/execution states, versions and attempt timeline. Queue acceptance is not completion.
- **Floating controls:** drag, follow Codex, stay on top, choose themes and switch Chinese or English; restore a hidden window via the menu bar.

## Get started: plan the next task for after usage recovers

### Windows x64

[Windows x64 EXE](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS) · [Release notes](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1)

In the download folder, run the command below in PowerShell. Compare the result with the Windows checksum before opening the installer.

```powershell
Get-FileHash .\Codex-Pacer-0.1.0-windows-x64-setup.exe -Algorithm SHA256
```

[Windows usage and build guide (Chinese)](docs/WINDOWS_BRIDGE.md)

### macOS · Apple Silicon

**0.1.0 early preview · MIT License.** Apple Silicon DMG available. Intel and universal builds remain unverified.

Verified environment: Apple Silicon Mac, macOS 26.6.2; Codex desktop running and signed in from the standard Applications location. Pacer must verify current identity and both usage windows. Other macOS versions, Intel, Linux and compatibility with all Codex versions remain unverified.

1. Download the DMG and SHA256SUMS above into the same directory, verify using `shasum -a 256 -c SHA256SUMS`, then open the DMG, drag Codex Pacer to Applications and launch. If macOS cannot verify the developer, read the [installation precautions](docs/USER_GUIDE.en.md#install-and-connect).
2. Suppose your five-hour allowance is exhausted and Pacer shows an estimated reset at 9:00 PM (example). Verify the current account and usage.
3. Choose **New scheduled message**, select an existing conversation and write the next task, such as “Continue the remaining tests.” Choose 9:05 PM as the scheduled local time, acknowledge the native queue explanation and save.
4. Optionally enable limit protection and set the two remaining thresholds. Keep the Mac awake and both apps running. If usage is still insufficient or protection is active at the scheduled time, the message waits; it is queued only after recovery and other checks pass.

This schedules a time after the estimated reset; it is not a true reset-event trigger. Waiting for limits or protection during normal online checks does not consume the missed-send allowance. If Pacer misses checks for more than one hour in total after the deadline, reschedule the message.

[Complete user guide and FAQ](docs/USER_GUIDE.en.md)

## How it works

The diagram describes the current `main` source. The published v0.1.0 DMG still uses the previous local-index-first conversation directory; the RPC-first change is available in the Windows preview.

<p align="center"><img src="docs/public-media/how-it-works.en.svg" width="780" alt="Codex Pacer connects to the bundled App Server using stdio, verifies scoped conversation metadata, then schedules and submits to the native Codex queue"></p>

- **Connect:** use the signed-in Codex desktop app's bundled CLI App Server subprocess over stdio JSON-RPC-style messages. Verify desktop, CLI and workspace identity; no separate API key.
- **Read:** query account and five-hour/weekly usage via App Server, and prefer `thread/list` for titles and update times, restricted to locally verified conversation IDs and working directories. Read-only SQLite remains necessary for ownership and project/sidebar compatibility: experimental `project/list` does not yet provide an authoritative mapping to the desktop projects. Ignore RPC message previews; never request full conversation history.
- **Submit:** when due and checks pass, verify the exact target via `thread/list` and submit text to the native Codex queue using experimental `thread/queue/add`. Confirm a matching receipt; no simulated clicks or direct model API calls.

## Important limitations

These local interfaces are not stable public APIs and may change with Codex updates. Submission is attempted only with verifiable identity, quota, target and prior attempt evidence. Queued messages may wait until their original conversation is opened. Queue acceptance does not guarantee model execution, replies, precise timing or unattended operation. Genuine reset-event triggers, native interruption and automatic conversation creation are not supported in ordinary mode. Pacer cannot send when exited, asleep, identity mismatches or usage is stale. Ambiguous delivery is not automatically replayed.

## Performance

On Apple M4 / macOS 26.6.2, published v0.1.0 used a median 96 MiB main-process RSS and 4.2% of one logical CPU core during synthetic UI operations. A 1,000-task synthetic scheduler tick took 6.35 ms median (8.86 ms p95). The unreleased RPC-first candidate completed the same smoke scenarios with similar observed timing. These are **not whole-app or long-idle totals**; see the [repeatable performance report](docs/PERFORMANCE.en.md) for versioned measurements, scope and limitations.

## Build from source

On Apple Silicon macOS, install Xcode Command Line Tools, Rust/Cargo, Node.js and Python 3.11+ (`tomllib` is required by the release script). Node 22 and Rust 1.100 were used locally; minimum versions and clean-machine setup remain unverified.

```sh
npm ci
./scripts/build-local.sh
```

The command prints the local application path. See [release preparation](docs/RELEASE.md) for DMG, and [development](docs/DEVELOPMENT.md) for tests and simulations. Synthetic tests do not verify real account delivery.

## Learn more

- [User guide](docs/USER_GUIDE.en.md) · [中文使用手册](docs/USER_GUIDE.zh-CN.md)
- [How it works](docs/HOW_IT_WORKS.en.md) · [中文工作原理](docs/HOW_IT_WORKS.zh-CN.md)
- [Release preparation and validation](docs/RELEASE.md)

## License

Codex Pacer’s own code is provided under the [MIT License](LICENSE). Third-party dependencies retain their own licenses; see [third-party notices](third-party/release-notices/README.md). Codex Pacer is not affiliated with OpenAI.
