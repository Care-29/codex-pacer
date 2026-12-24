# Release status / 发布说明

[中文首页](../README.md) · [English home](../README.en.md)

## 0.1.0 source release / 0.1.0 源码首发

Codex Pacer's initial release is **source only**, licensed under [MIT](../LICENSE) for project-owned code. The source repository contains code, tests, documentation, fully synthetic UI samples and reviewed third-party attribution materials. No DMG, application binary, Apple SDK or SDK-derived third-party library source is distributed here. Framework dependencies are retrieved independently through the locked build tools. A formally signed/notarized binary release is pending.

本次仅发布源码，项目自有代码采用 MIT 许可证。仓库含源码、测试、文档、完整合成演示及第三方声明资料，不分发 DMG、应用二进制、Apple SDK 或相关第三方 SDK 衍生库源码。使用锁文件由构建工具获取依赖。正式签名/公证的二进制发行仍待完成。

## Build locally / 在本地构建

On Apple Silicon macOS with Xcode Command Line Tools, Rust/Cargo, Node.js and Python 3.11+ installed:

```sh
npm ci
./scripts/build-local.sh
```

The command prints your local app path. The optimized candidate recipe is `./scripts/build-release.sh`; it checks consistent version 0.1.0/build 1, builds the frontend and Rust executable, strips/remaps developer paths, includes available third-party attribution and corresponding source where indicated, creates an ad-hoc-signed `.app`, then produces a compressed DMG with an Applications link and SHA256SUMS. The script does not install or publish anything. A first dependency install may need network. The binary candidate remains local and is not a signed distribution.

本地 DMG 仅用于测试；不要降低系统安全保护。正式签名并公证的未来版本可通过双击 DMG、拖入 Applications、弹出镜像再打开的常规流程安装。当前无公开二进制下载。

## Validated environment and tests / 已验证环境

Apple Silicon macOS 26.6.2; Node.js 22.22.0, npm 10.9.4, Rust/Cargo 1.100.1, Python 3.14.3. A separate extracted source copy was installed from the local npm cache, built and tested with a fresh Cargo target offline. The 60 Python, 5 Node, 79 core Rust and 26 desktop Rust tests passed (170 total), and eight native AppKit fixtures passed. Ordinary and history offscreen WKWebView tests passed at 360, 453 and 610px. All account, usage, message and receipt inputs are synthetic. Real ordinary-mode delivery and clean-machine install/upgrade are not claimed as verified.

The standalone ordinary scheduler integration test `release_fixture_due_protection_queue_receipt_and_reopen` uses a temporary SQLite database and injected RPC; it verifies due checks, quota guard, one exact synthetic queue request, receipt and body persistence, no replay on reopen and account isolation. See [development and tests](DEVELOPMENT.md).

A locally built candidate was verified by mounting its DMG read-only, checking checksums/app signature, copying to an isolated temporary directory and running its in-memory UI and background smoke modes. Ad-hoc signatures verified integrity; Gatekeeper rejected the candidate. The local candidate was not distributed or notarized.

## Binary release gates / 二进制发行门槛

- **Licensing:** the [dependency inventory](../third-party/release-notices/inventory.md) classifies 349 entries, 154 conservative runtime/UI/CSS candidates. All 154 have collected notices or upstream policy, but ten objc2-family runtime candidates have explicit incomplete copyright/Apple SDK derivative review and 71 missing full notice texts are non-bundled build/optional entries. This repository does not vendor the objc2 SDK-binding implementation, Apple SDK or executable dependencies. The [provenance and limitations](../third-party/release-notices/README.md) explain the distinction between policy and complete attribution, and include the verified unmodified corresponding source archive for the MPL-2.0 `option-ext` dependency. Confirm redistribution obligations before binary publication; a dependency manifest does not certify actual linkage or legal compliance.
- **Signing and distribution:** a future public binary should be built with a valid Developer ID Application identity, verified hardened runtime/entitlements and successful notarization, with a stapled ticket and clean-device Gatekeeper test. See [Apple's Developer ID certificate guidance](https://developer.apple.com/help/account/certificates/create-developer-id-certificates) and [notarization workflow](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). Do not disable Gatekeeper or weaken system security.
- **Architecture:** ARM64 is locally verified. Intel/universal builds, target support on older macOS versions and different Codex versions are unverified. Apple Silicon is the first target; do not infer supported versions from the Mach-O deployment metadata. A matching x86_64 Rust toolchain and actual Intel Mac testing are required before claiming Intel support.
- **Real account acceptance:** normal operation relies on installed Codex desktop interfaces, current identity and fresh quota. Queue acceptance is not model execution/completion. A true account test requires a separately approved isolated conversation and supported environment.

正式二进制发行前仍需核实 SDK/依赖版权与分发义务、Developer ID 签名及公证、正式安装/升级、真实隔离账号，以及欲支持的系统/架构。项目源码 MIT 不改变第三方许可条件。本次源码首发不等于上述二进制发行条件已经满足。
