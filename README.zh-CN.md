<p align="center">
  <img src="desktop/icons/128x128@2x.png" alt="Codex Pacer 应用图标" width="104">
</p>
<h1 align="center">Codex Pacer</h1>
<p align="center"><strong>5 小时额度用完了？不用守着等重置，提前安排下一轮 Codex 工作。</strong></p>
<p align="center">为已有对话写好下一步任务，按预计额度重置后的时间提前排好；到点重新核验，符合条件才入队。</p>
<p align="center">
  <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/Codex-Pacer-0.1.0-macos-arm64.dmg"><strong>⬇ 下载 DMG · Apple Silicon</strong></a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0">版本发布页</a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0/SHA256SUMS">SHA-256</a><br>
  <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe"><strong>⬇ 下载 EXE · Windows x64</strong></a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1">版本发布页</a>
  &nbsp;·&nbsp; <a href="https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS">SHA-256</a>
</p>
<p align="center"><code>v0.1.0</code> · 早期预览 · Apple Silicon macOS · Windows x64 · <a href="LICENSE">MIT</a></p>
<p align="center"><a href="https://care-29.github.io/codex-pacer/"><strong>官网 / 使用文档</strong></a> · <a href="README.md">English</a> · <a href="docs/USER_GUIDE.zh-CN.md">使用手册</a> · <a href="docs/RELEASE.md">版本与安装</a> · <a href="docs/HOW_IT_WORKS.zh-CN.md">工作原理</a></p>

> **Windows x64** · 安装包未签名，需要 WebView2。请先打开 Microsoft Store 版 Codex 并登录。
>
> **macOS** · 早期预览采用 ad-hoc 签名，未经 Apple 公证。Gatekeeper 可能阻止打开；核验下载 SHA-256 并阅读[安装注意事项](docs/USER_GUIDE.zh-CN.md#安装和连接)后再判断是否使用。已实测 Apple Silicon / macOS 26.6.2。

## 界面预览

| 额度与下一轮工作 | 操作演示（模拟数据，未发送） |
| :---: | :---: |
| <img src="docs/public-media/01-full-overview.png" width="320" alt="完整展开浮窗，示例额度与待发列表"> | <img src="docs/public-media/06-window-walkthrough.gif" width="320" alt="完整操作演示，合成数据，未连接真实账户或发送消息"> |

| 条形额度浮窗 | 最小化双环 |
| :---: | :---: |
| <img src="docs/public-media/07-collapsed-window.png" width="300" alt="完整条形浮窗，模拟数据"> | <img src="docs/public-media/08-minimized-ring.png" width="54" alt="完整双环，模拟数据"> |

[完整设置、表单及截图](docs/MEDIA.md)

## 主要功能

- **提前安排下一轮工作**：额度耗尽时为可核验的指定对话排好定时消息；按预计重置后的本地时间或延时安排，入队前可编辑、暂停、恢复、取消。
- **额度速览**：5 小时和每周额度的剩余/已用比例、预计重置、刷新状态；支持展开面板、条形收起和双环最小化。
- **额度保护**：两窗口独立设置剩余阈值，任一低于或等于阈值则暂停未入队消息，恢复后重新核验。
- **消息历史**：按账号保存正文、投递和执行状态、版本以及尝试时间线；原生入队不等于执行完成。
- **浮窗设置**：拖动、随 Codex 移动、置顶、主题和中英文切换；菜单栏唤回隐藏窗口。

## 快速开始：提前安排额度恢复后的工作

### Windows x64

[Windows x64 EXE](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/Codex-Pacer-0.1.0-windows-x64-setup.exe) · [SHA-256](https://github.com/Care-29/codex-pacer/releases/download/v0.1.0-windows.1/SHA256SUMS) · [发布说明](https://github.com/Care-29/codex-pacer/releases/tag/v0.1.0-windows.1)

在下载目录打开 PowerShell，运行以下命令。将结果与 Windows 校验文件中的值对照，一致后双击安装包。

```powershell
Get-FileHash .\Codex-Pacer-0.1.0-windows-x64-setup.exe -Algorithm SHA256
```

[Windows 使用与构建说明](docs/WINDOWS_BRIDGE.md)

### macOS · Apple Silicon

**0.1.0 早期预览 · MIT 许可证**。提供 Apple Silicon DMG，Intel / universal 尚未验证。

已核实环境：Apple Silicon Mac、macOS 26.6.2；Codex 桌面端在标准应用程序目录运行并已登录。Pacer 必须成功核验当前账号和双额度。其他 macOS 版本、Intel、Linux 及所有 Codex 版本兼容性尚未验证。

1. 从上方下载 DMG 和 SHA256SUMS，将其放在同一目录，执行 `shasum -a 256 -c SHA256SUMS` 核验后再打开 DMG，把 Codex Pacer 拖入应用程序并启动。若系统提醒开发者无法验证，先查看[安装注意事项](docs/USER_GUIDE.zh-CN.md#安装和连接)。
2. 假设 5 小时额度已用完，Pacer 显示预计 21:00 重置（示例）。确认当前账号和额度可核验。
3. 打开「新建定时消息」，选定已有对话，写好下一步工作，例如「继续完成剩余测试」；选择指定时间 21:05，确认原生排队说明并保存。
4. 可开启额度保护并设置两个剩余阈值。保持 Mac 唤醒、Pacer 与 Codex 运行；到点后若额度仍不足或保护未解除，任务继续等待，恢复且其他检查通过后才入队。

这里是按预计重置时间之后安排的定时任务，不是自动绑定真实重置事件。正常在线检查期间等待额度或保护恢复不计入错过时间；到期后若累计无法检查的时间超过 1 小时，则需重新安排。

[完整使用手册与常见问题](docs/USER_GUIDE.zh-CN.md)

## 工作原理

下图说明当前 `main` 分支源码。已发布 v0.1.0 DMG 仍以旧版只读本地索引为会话目录来源；RPC 优先改造尚未随 DMG 发布。

<p align="center"><img src="docs/public-media/how-it-works.zh-CN.svg" width="780" alt="Codex Pacer 通过 stdio 接入内置 App Server，核验当前账号与会话，随后在到期时向 Codex 原生队列提交消息"></p>

- **接入**：启动已登录 Codex 桌面端自带 CLI 的 App Server 独立子进程，以 stdio 传输 JSON-RPC 风格消息，交叉核验桌面、CLI 与工作区身份，无需单独 API Key。
- **读取**：通过 App Server 查询账号和 5 小时、每周额度；优先以 `thread/list` 读取会话名称与更新时间，只查询经本机索引验证的会话 ID 和目录。SQLite 仍是只读所有权及项目侧边栏兼容证据，实验性 `project/list` 暂不能权威对应桌面项目；忽略 RPC 返回的消息预览，不请求完整对话历史。
- **发送**：到期且核验通过后，通过 `thread/list` 确认精确目标，再用实验性 `thread/queue/add` 将正文提交到 Codex 原生队列，匹配回执才确认入队。不模拟点击或直接调用模型 API。

## 重要限制

这些本机接口并非稳定的公开 API，可能随着 Codex 版本变化。只有账号、额度、目标和历史证据可以核验时才尝试发送。已入队可能需要打开原目标对话，不保证模型开始或回复，也不保证准确到秒执行或无人值守运行。普通模式不支持真实额度重置事件触发、主动中断原生任务或自动新建对话。Pacer 退出、Mac 睡眠、账号不匹配或读取过期时不能发送；结果不明不会自动重发。

## 性能与资源占用

在 Apple M4 / macOS 26.6.2 上，发布版 v0.1.0 合成 UI 操作期间主进程 RSS 中位约 96 MiB，CPU 中位约单个逻辑核的 4.2%；1,000 条合成待发任务单轮调度中位 6.35 ms（p95 8.86 ms）。未发布 RPC 优先候选版完成相同烟测，耗时观测相近。**并非整应用或长期空闲资源总量**；详见[可复现的性能测试](docs/PERFORMANCE.zh-CN.md)，其中标明版本、统计口径与限制。

## 从源码构建

Apple Silicon macOS，安装 Xcode Command Line Tools、Rust/Cargo、Node.js 和 Python 3.11+（发布脚本需要 `tomllib`）。本机用 Node 22、Rust 1.100 构建；最低版本及全新机器安装尚未核验。

```sh
npm ci
./scripts/build-local.sh
```

命令打印本地应用路径。DMG、测试和模拟方式见[发布说明](docs/RELEASE.md)、[本地开发](docs/DEVELOPMENT.md)。模拟测试不代表真实账号投递已通过。

## 深入了解

- [中文使用手册](docs/USER_GUIDE.zh-CN.md) · [English guide](docs/USER_GUIDE.en.md)
- [工作原理](docs/HOW_IT_WORKS.zh-CN.md) · [English overview](docs/HOW_IT_WORKS.en.md)
- [发布候选及验证](docs/RELEASE.md)

## 许可证

Codex Pacer 自有代码采用 [MIT 许可证](LICENSE)。第三方依赖适用自身许可证，见[第三方声明](third-party/release-notices/README.md)。Codex Pacer 与 OpenAI 无官方隶属关系。
