# Release status / 发布说明

[中文首页](../README.zh-CN.md) · [English home](../README.md) · [中文官网](https://care-29.github.io/codex-pacer/) · [English website](https://care-29.github.io/codex-pacer/en/)

## Windows x64 · Preview 1 / 预览版

[Windows x64 EXE](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS) · [Release notes](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1)

Unsigned per-user installer. Requires WebView2. [Installation](USER_GUIDE.en.md#windows-x64) · 未签名的当前用户安装包，需 WebView2。[安装说明](USER_GUIDE.zh-CN.md#windows-x64) · [验证范围](WINDOWS_BRIDGE.md)

## macOS · 0.1.0 early preview / 0.1.0 早期预览

**[GitHub pre-release v0.1.0](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0)** · [Apple Silicon macOS DMG](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg) · [SHA256SUMS](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS)

Project-owned code is licensed under [MIT](../LICENSE). The downloadable DMG contains the app with project MIT license and third-party notices, and the exact unmodified corresponding source for identified MPL-2.0 runtime dependency `option-ext`. The project does not distribute Apple SDKs, system frameworks or Codex. This is an ad-hoc-signed preview: no Apple Developer ID signing or notarization. Normal usage needs a separately installed, supported Codex desktop app.

项目自有代码采用 MIT；DMG 包含项目许可证、第三方声明与已识别运行时 MPL-2.0 依赖 `option-ext` 的未修改对应源码。不分发 Apple SDK、系统框架或 Codex 本体。预览版仅 ad-hoc 签名，未经 Developer ID 签名及 Apple 公证，使用须独立安装受支持的 Codex。

## Versions & platform support / 版本及平台支持

| Version / 版本 | Status / 状态 | Platform / 平台 | Downloads / 下载 |
| --- | --- | --- | --- |
| v0.1.0-windows.1 | Preview / 预览版 | Windows x64 | [Windows x64 EXE](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS) · [Release notes](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1) |
| v0.1.0 | Early preview / 早期预览 | macOS Apple Silicon (arm64) | [DMG](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS) · [Release notes](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0) |

| Platform | Verification / 验证状态 |
| --- | --- |
| Apple Silicon macOS 26.6.2 | Local build, mounting and isolated smoke tests passed / 本地构建、挂载与隔离 smoke 通过 |
| Other Apple Silicon macOS versions | Not yet verified / 尚未验证 |
| Intel Mac (x86_64), universal | No published build / 暂无可下载构建 |
| Windows x64 | Install, simulated UI and background checks, uninstall passed / 安装、界面与后台模拟测试及卸载通过 |
| Linux | Not supported by this release / 本版本不支持 |

**What's included / 本版功能：** Five-hour and weekly usage monitoring; plan the next task when usage runs out; scheduled messages by a chosen time or delay; dual threshold protection; account-scoped history; floating-window themes, compact/ring states and bilingual UI. / 双额度查看、额度耗尽时提前安排下一轮工作、指定时间或延时消息、双额度保护、消息历史、浮窗主题与收起/双环形态、中英文界面。This is scheduled-time planning around the displayed estimated reset, not a true reset-event trigger. / 这是按预计重置时间安排的定时计划，并非真实重置事件触发。

## macOS download and install / macOS 下载与安装

Download the DMG and checksum file from the links above, save both in the same directory and verify:

```sh
shasum -a 256 -c SHA256SUMS
```

Open the verified DMG, drag `Codex Pacer.app` into Applications, eject the image, and try opening the app. Gatekeeper may reject an ad-hoc candidate. If macOS reports only an unidentified developer or lack of notarization, consider its documented per-app **Open Anyway** option only if you trust this repository, have verified the checksum and accept the risk. Do not ignore damage/malware warnings or disable global protection. [Apple: Safely open apps on your Mac](https://support.apple.com/en-us/102445). A checksum confirms content integrity only, not a malware scan or trusted developer identity.

下载两个文件至同一目录，校验通过后双击 DMG、拖入应用程序、弹出磁盘镜像，再打开。若系统仅提示无法验证开发者或未公证，只有确认来源可信且已校验、愿意承担风险时，才考虑系统允许的单应用「仍要打开」选项；见 [Apple 官方说明](https://support.apple.com/zh-cn/102445)。校验失败、损坏/恶意内容警报或来源不明时请勿运行，不要关闭全局 Gatekeeper。SHA256 不代表恶意软件检查或身份认证。

## Build locally / 在本地构建

On Apple Silicon macOS with Xcode Command Line Tools, Rust/Cargo, Node.js and Python 3.11+ installed:

```sh
npm ci
./scripts/build-local.sh
./scripts/build-release.sh
```

The first build command produces a local app; the second builds an optimized local DMG, strips/remaps developer-specific paths, gathers project and third-party attribution, creates an ad-hoc-signed app, and generates SHA256SUMS. The recipe does not install or upload. Initial dependency installation may require network.

## Validated environment and tests / 已验证环境

Apple Silicon macOS 26.6.2; Node.js 22.22.0, npm 10.9.4, Rust/Cargo 1.100.1, Python 3.14.3. A separate extracted source copy was installed from the local npm cache, built and tested with a fresh Cargo target offline. The 60 Python, 5 Node, 79 core Rust and 26 desktop Rust tests passed (170 total), and eight native AppKit fixtures passed. Ordinary and history offscreen WKWebView tests passed at 360, 453 and 610px. Account, usage, message and receipt inputs are synthetic. Real ordinary-mode delivery and clean-machine installation/upgrade are not claimed as verified.

The ordinary scheduler integration test uses an isolated SQLite database and synthetic injected RPC. It verifies due checks, quota guard, one exact queue request/receipt, persistence, no replay on reopen and account isolation. See [development and tests](DEVELOPMENT.md). The locally built DMG is validated by read-only mounting, checksums and app-signature integrity checks, copying into an isolated temporary directory and running its memory-only UI and background smoke modes. Ad-hoc signature integrity is not identity verification; Gatekeeper rejected the candidate in testing.

## Remaining distribution limitations / 公开发行边界

- **Architecture:** ARM64 is locally verified on macOS 26.6.2. Intel/universal builds, other macOS versions and compatibility with every Codex version remain unverified. Do not infer support from build metadata alone.
- **Signing:** Developer ID signing, hardened runtime/entitlements verification, notarization, stapled ticket and a clean-device Gatekeeper/upgrade test remain pending for a formally signed release. See [Apple Developer ID](https://developer.apple.com/help/account/certificates/create-developer-id-certificates) and [notarization workflow](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
- **Licensing:** [dependency inventory](../third-party/release-notices/inventory.md) and [attribution provenance](../third-party/release-notices/README.md) distinguish actual notice texts, upstream policy and non-bundled build/platform dependencies. The upstream objc2 project acknowledges uncertainty about Apple SDK-derived bindings; available official policies, license text and notices are retained, but complete copyright/SDK interpretation is not independently legally cleared. This app does not package the Apple SDK or system frameworks. Review actual redistribution duties and corresponding sources; MIT for Pacer-owned code does not override third-party terms.
- **Real account acceptance:** normal operation relies on Codex desktop's version-dependent local interfaces, current identity and fresh usage. Native queue acceptance does not guarantee model execution, completion or reply. Real account acceptance requires a separately approved isolated test.

早期预览仅实测 Apple Silicon macOS 26.6.2，正式签名、公证、干净机器安装升级、其他系统/架构、真实隔离账号验证及完整第三方权利审查仍未完成。objc2 上游对 Apple SDK 衍生绑定的解释有明确不确定性；本项目保留实际可获得的官方许可和声明，不把收集声明等同于法律审查放行。
