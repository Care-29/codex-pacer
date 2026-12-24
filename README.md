# Codex Pacer

[English](README.en.md) · [使用手册](docs/USER_GUIDE.zh-CN.md) · [工作原理](docs/HOW_IT_WORKS.zh-CN.md)

**随时看 Codex 额度，提前安排下一条消息。**

Codex Pacer 是面向 macOS 上 Codex 桌面端用户的第三方浮窗工具。不必反复打开用量页面，即可查看 5 小时和每周额度；也可以为指定 Codex 对话设置未来要发送的消息，例如 30 分钟后提醒它继续某项工作。Pacer 不提供额外额度，也不替代 Codex。

## 主要功能

- **额度速览**：双窗口剩余/已用比例、预计重置、刷新状态；支持展开面板、条形收起和双环最小化。
- **定时消息**：手选当前账号可核验的目标对话，指定本地时间或相对延迟；入队前可编辑、暂停、恢复、取消。
- **额度保护**：独立设置两个剩余阈值，任一达到阈值即暂停 Pacer 自己的待发送任务，恢复后重新核验。
- **消息历史**：按账号保存正文、投递和执行状态、版本以及尝试时间线；原生入队不等于执行完成。
- **浮窗设置**：拖动、随 Codex 移动、置顶、主题和中英文切换；菜单栏唤回隐藏窗口。

## 界面预览

<p align="center"><img src="docs/public-media/01-full-overview.png" width="370" alt="Codex Pacer 完整展开浮窗，模拟额度与空任务列表"></p>

> 演示为实际 AppKit 浮窗与 WebView 界面的离屏合成数据截图，未连接真实 Codex，未发送消息。显示的额度、重置时间和「已连接」均为模拟状态。

| 收起额度条 | 最小化圆环 |
| --- | --- |
| <img src="docs/public-media/07-collapsed-window.png" width="310" alt="完整条形浮窗，模拟数据"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="完整双环，模拟数据"> |

[查看完整操作演示 GIF（未发送）](docs/public-media/06-window-walkthrough.gif) · [完整设置、表单及截图](docs/MEDIA.md)

## 快速开始

**0.1.0 源码首发 · MIT 许可证**。目前仅发布源码，不提供正式签名和公证的 DMG 下载。

已核实环境：Apple Silicon Mac、macOS 26.6.2；Codex 桌面端在标准应用程序目录运行并已登录。Pacer 必须成功核验当前账号和双额度。其他 macOS 版本、Intel、Windows、Linux 及所有 Codex 版本兼容性尚未验证。

1. 按下方步骤在 Apple Silicon macOS 本地构建应用；查看[发布说明](docs/RELEASE.md)了解本地构建和正式分发的区别。
2. 打开 Codex 并登录，等待 Pacer 核验额度。
3. 展开浮窗，点「新建定时消息」，选择目标、时间及正文；首次提交阅读并确认原生排队说明。
4. 保持 Mac 唤醒、Pacer 和 Codex 运行；到待发列表和历史查看状态。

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
