# Codex Pacer

[English](README.en.md) · [使用手册](docs/USER_GUIDE.zh-CN.md) · [工作原理](docs/HOW_IT_WORKS.zh-CN.md)

**5 小时额度用完了？不用守着等重置，提前安排下一轮 Codex 工作。**

Codex Pacer 是 macOS 上的 Codex 桌面浮窗助手。即使 5 小时额度已经耗尽，只要账号和额度状态可核验，也可以先选好对话、写好下一步任务，按显示的预计重置时间安排稍后的定时消息。到点后 Pacer 复核额度和保护规则，符合条件才入队。它不增加额度，也不替代 Codex。

**[下载 macOS DMG（Apple Silicon）](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg)** · [SHA-256 校验文件](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS)

> v0.1.0 早期预览：仅 ad-hoc 签名，未经过 Apple Developer ID 签名与公证，Gatekeeper 可能阻止打开。下载自本仓库并核验 SHA-256 后再判断是否使用。

## 主要功能

- **提前安排下一轮工作**：额度耗尽时为可核验的指定对话排好定时消息；按预计重置后的本地时间或延时安排，入队前可编辑、暂停、恢复、取消。
- **额度速览**：5 小时和每周额度的剩余/已用比例、预计重置、刷新状态；支持展开面板、条形收起和双环最小化。
- **额度保护**：两窗口独立设置剩余阈值，任一低于或等于阈值则暂停未入队消息，恢复后重新核验。
- **消息历史**：按账号保存正文、投递和执行状态、版本以及尝试时间线；原生入队不等于执行完成。
- **浮窗设置**：拖动、随 Codex 移动、置顶、主题和中英文切换；菜单栏唤回隐藏窗口。

## 界面预览

<p align="center"><img src="docs/public-media/01-full-overview.png" width="370" alt="Codex Pacer 完整展开浮窗，模拟额度与空任务列表"></p>

| 收起额度条 | 最小化圆环 |
| --- | --- |
| <img src="docs/public-media/07-collapsed-window.png" width="310" alt="完整条形浮窗，模拟数据"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="完整双环，模拟数据"> |

**操作演示（模拟数据，未发送）**

![操作演示（模拟数据，未发送）](docs/public-media/06-window-walkthrough.gif)

[完整设置、表单及截图](docs/MEDIA.md)

## 快速开始：提前安排额度恢复后的工作

**0.1.0 早期预览 · MIT 许可证**。提供 Apple Silicon DMG，Intel / universal 尚未验证。

已核实环境：Apple Silicon Mac、macOS 26.6.2；Codex 桌面端在标准应用程序目录运行并已登录。Pacer 必须成功核验当前账号和双额度。其他 macOS 版本、Intel、Windows、Linux 及所有 Codex 版本兼容性尚未验证。

1. 从上方下载 DMG 和 SHA256SUMS，将其放在同一目录，执行 `shasum -a 256 -c SHA256SUMS` 核验后再打开 DMG，把 Codex Pacer 拖入应用程序并启动。若系统提醒开发者无法验证，先查看[安装注意事项](docs/USER_GUIDE.zh-CN.md#安装和连接)。
2. 假设 5 小时额度已用完，Pacer 显示预计 21:00 重置（示例）。确认当前账号和额度可核验。
3. 打开「新建定时消息」，选定已有对话，写好下一步工作，例如「继续完成剩余测试」；选择指定时间 21:05，确认原生排队说明并保存。
4. 可开启额度保护并设置两个剩余阈值。保持 Mac 唤醒、Pacer 与 Codex 运行；到点后若额度仍不足或保护未解除，任务继续等待，恢复且其他检查通过后才入队。

这里是按预计重置时间之后安排的定时任务，不是自动绑定真实重置事件。正常在线检查期间等待额度或保护恢复不计入错过时间；到期后若累计无法检查的时间超过 1 小时，则需重新安排。

[完整使用手册与常见问题](docs/USER_GUIDE.zh-CN.md)

## 重要限制

Pacer 使用本机 Codex 桌面索引和应用内置 CLI 核对账号、读取额度及提交原生队列，这些本地接口可能随着版本变化。只有账号、额度、目标和历史证据可以核验时才尝试发送。已入队可能需要打开原目标对话，不保证模型开始或回复，也不保证准确到秒执行或无人值守运行。普通模式不支持真实额度重置事件触发、主动中断原生任务或自动新建对话。Pacer 退出、Mac 睡眠、账号不匹配或读取过期时不能发送；结果不明不会自动重发。

## 从源码构建

Apple Silicon macOS，安装 Xcode Command Line Tools、Rust/Cargo、Node.js 和 Python 3.11+（发布脚本需要 `tomllib`）。本机用 Node 22、Rust 1.100 构建；最低版本及全新机器安装尚未核验。

```sh
npm ci
./scripts/build-local.sh
```

命令打印本地应用路径。DMG、测试和模拟方式见[发布说明](docs/RELEASE.md)、[本地开发](docs/DEVELOPMENT.md)。模拟测试不代表真实账号投递已通过。

## 深入了解

- [中文使用手册](docs/USER_GUIDE.zh-CN.md) · [English guide](docs/USER_GUIDE.en.md)
- [工作原理与隐私](docs/HOW_IT_WORKS.zh-CN.md) · [English overview](docs/HOW_IT_WORKS.en.md)
- [发布候选及验证](docs/RELEASE.md)

## 许可证

Codex Pacer 自有代码采用 [MIT 许可证](LICENSE)。第三方依赖适用自身许可证，见[第三方声明](third-party/release-notices/README.md)。Codex Pacer 与 OpenAI 无官方隶属关系。
