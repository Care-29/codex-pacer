# Development and local verification / 开发与本地验证

[中文首页](../README.zh-CN.md) · [English home](../README.md) · [Release preparation](RELEASE.md)

This guide describes the available implementation and isolated test paths. Historical experiments and internal design drafts are not required for building or testing the public source candidate. / 本指南以当前实现及隔离测试为准；旧实验记录和内部设计草案不是公共源码构建或测试的必需文件。

## Toolchain / 工具链

Verified on Apple Silicon macOS 26.6.2 with Node.js 22.22.0, npm 10.9.4, Rust/Cargo 1.100.1, Xcode Command Line Tools/macOS SDK 27.3 and Python 3.14 for release tooling. The release script requires Python 3.11+ (`tomllib`). Older OSes and clean-machine dependency bootstrap are unverified. / 已核实上述本机环境；其他 macOS 版本、架构及全新机器仍待验证。

```sh
npm ci
npm run build
./scripts/build-local.sh
```

The local debug app path is printed by the build script. The optimized candidate is prepared with `./scripts/build-release.sh`. Do not install or start a second ordinary instance on a live workspace. All development verification below uses synthetic fixtures; the optional read-only real-account script is not part of public acceptance.

## Automated checks / 自动化检查

Run from the repository root after installing dependencies:

```sh
python3 -B -m unittest discover -s spikes/m0 -q
python3 -B -m unittest discover -s tests/m1 -q
python3 -B -m unittest discover -s tests/live -q
node --experimental-strip-types --test tests/live/threadDirectory.test.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml --all-targets
cargo test --locked --manifest-path desktop/Cargo.toml
./scripts/test-lifecycle-fixture.sh
./scripts/test-panel-ui.sh
./scripts/test-history-ui.sh
```

- Python, Node and Rust tests cover protocol validation, storage, scheduling, quota protection, uncertainty/no replay, account isolation and history. All transport inputs are fixtures.
- AppKit native tests exercise lifecycle, power assertions (temporary), drag geometry, window level, preferences, idle-ring and animation. Native window origins may be quantized to whole points; synthetic generated origins use whole points while mathematical fractional-coordinate assertions remain exact.
- WKWebView tests exercise ordinary and history UI at 360/453/610 pixels using synthetic IPC and nonpersistent web data. No real accounts or messages are involved.

## Safe package verification / 安全打包验收

Set `APP` to an isolated copy of the candidate app produced by the build script:

```sh
"$APP/Contents/MacOS/codex-pacer-desktop" --ui-smoke
"$APP/Contents/MacOS/codex-pacer-desktop" --background-smoke
```

These modes use an in-memory fixture and avoid reading real account data; the background smoke verifies synthetic delivery after the window closes. The ordinary scheduler's `release_fixture_due_protection_queue_receipt_and_reopen` test uses a newly created temporary database, an injected synthetic RPC receipt and account-switch/reopen checks. It cannot call an actual Codex service. Normal mode is not exercised here. / 上述不代表真实投递；应在获得明确授权的隔离实际账号与测试对话中单独验收。

## Scope and safety / 范围与安全

- Ordinary mode schedules a specified date/time or relative delay, protects the two usage windows, and uses exact native queue receipts. An ambiguous result remains unresolved; never automatically repeat a submission.
- The UI is a view of account-scoped local state. Do not infer target identity from titles, screenshots or the currently visible project. Reject stale/changed identity and mismatched receipts.
- Treat diagnostic outputs, database files, account identifiers, message text and original captures as private. Do not upload them to a public issue. Use synthetic fixtures for reproduction.
- Keep the app and its dependency notices inside the DMG. See [release preparation](RELEASE.md) for installation, formal signing, notarization and legal gates. Building a local candidate is not permission to publish it.

Implementation overview: [English](HOW_IT_WORKS.en.md) / [中文](HOW_IT_WORKS.zh-CN.md).
