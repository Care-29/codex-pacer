# Windows x64 开发版

## 使用

在装有 WebView2 的 Windows 桌面上，以和 Codex 相同的普通用户运行 EXE。使用 Microsoft Store 版 Codex 并先自行登录。普通模式连接已运行的桌面端，不会启动 Codex。首次启动会显示主面板，关闭窗口后调度继续运行。单击系统托盘图标或浮窗可重新打开，右键可切换吸附/隐藏或退出。

浮窗默认按已核验的 Codex GUI 进程 PID（不按窗口标题猜测）通过 `EnumWindows`、`DWMWA_EXTENDED_FRAME_BOUNDS` 和 `DWMWA_CLOAKED` 吸附到 Codex 主工作区顶部居中，并通过进程级 `SetWinEventHook`（`WINEVENT_OUTOFCONTEXT`）和 250ms 兜底轮询跟随移动、缩放、最小化与虚拟桌面切换。当 Codex 或 Pacer 处于前台（或开启「始终置顶」）时，浮窗与下拉面板保持在 `HWND_TOPMOST` 层，避免点击 Codex 覆盖浮窗；切到其他应用且关闭「始终置顶」时，通过 `GW_HWNDPREV`（无窗口数量上限）降回 Codex 正上方、前台应用下方。关闭「始终置顶」时，Codex 隐藏或最小化会同时收起非编辑态详情并隐藏浮窗。编辑中保留窗口，以免打断输入。拖动仅调整位置（靠近 Codex 上下内边缘有磁吸与边框高亮），不会自动改变「解除吸附」开关；通过开关或右键菜单切换吸附/解除吸附时会保留当前屏幕位置。锚点、固定位置及自定义下拉尺寸以 DWORD 存入 `Software\Codex Pacer`（演示模式为 `\Demo`）注册表项，偏移量与尺寸采用 96-DPI 逻辑像素。浮窗与右键菜单（含语言与 6 套主题子菜单）使用 GDI+ 双缓冲绘制，随主题同步配色、圆角、边框与吉祥物（像素小怪兽、暖白机器人、黑猫、1-Bit 像素鸭、颜文字徽章、深空小幽灵），并同步下拉面板的 DWM 深浅色边框。点击浮窗（或展开按钮）会在浮窗正下方（贴底时在正上方）展开无边框圆角下拉面板，支持拖动外框 5px 边缘/角落缩放大小（360×340 起、最大宽 960 逻辑像素），浮窗随面板宽度实时对齐并在拖动时同步跟随；切回 Codex 时在非编辑态自动收起。开启「最小化浮窗」后鼠标移出即通过约 200ms 过渡收缩为 54×54 圆形双环浮窗（外环 5 小时、内环每周、中心待发数），移入即恢复。展开/收起仍复用独立的 Tauri WebView2 窗口（非 macOS 单窗视图层级）。

**测试版尚未签名。** 真实入队、执行回执、重启恢复后的真实投递、中断，以及干净机器安装/升级/卸载、多显示器、跨 DPI 和虚拟桌面切换尚未完成验收。普通模式保存并确认定时任务会启用真实调度。体验流程请用 `--demo`。关闭面板不会取消任务。

本地任务数据库继承当前用户 LocalAppData 目录权限，使用独占工作锁，拒绝重解析点和多硬链接数据库。偏好保存在当前用户的 `Software\Codex Pacer` 注册表项。演示通知使用面板提醒。未设置开机自启动。

## 从源码构建

需要 Node.js、npm、Rust stable x86_64-pc-windows-msvc、Visual Studio 2022 Build Tools 的 C++ 桌面工具、Windows SDK 和 WebView2。实测 Node 26.15.1、Rust 1.101.0、MSVC 14.44、SDK 10.0.26100、WebView2 159.0.4402.78。仓库根目录运行

```powershell
.\scripts\build-windows.ps1 -Smoke
```

脚本按锁文件构建前端，运行 C++ 贴窗几何单元测试（`scripts\test-windows-docking.ps1`，测试 `desktop\native\windows\docking.hpp` 与 `tests\windows\docking_test.cpp`）和两个 Rust 测试套件，生成 `desktop\target\release\codex-pacer-desktop.exe` 并输出 SHA-256。带 `-Smoke` 时需在已登录的图形桌面执行。直接在 SSH 非交互会话创建 WebView2 可能返回 0x80070578。通过 SSH 编译时可省略此参数，再到用户桌面运行图形测试。

| 参数 | 验证范围 |
| --- | --- |
| `--bridge-smoke` | 不创建窗口，使用 Rust 生产桥接只读核验桌面、账号、额度与目录。可从 SSH 运行 |
| `--background-smoke` | 内存模拟，关闭面板后完成定时调度 |
| `--ui-smoke` | 内存模拟，检查 WebView2 编辑、保护、额度恢复、防休眠和浮窗数据 |
| `--panel-smoke` | 连接当前桌面读取会话，使用内存数据库，拒绝保存和派发。验证编辑、隐藏、最小化和焦点恢复，会显示面板 |

测试进程以 0 表示通过。上述四项均不发送或中断真实任务。Rust 桥接在创建私有子进程和派发前重新检查 Store 包与进程链。独立服务只证明本次查询结果，不能将其内存状态视为桌面端忙闲证据。

## 构建 Windows 安装包

在已安装 Node.js、Rust、MSVC 和 Windows SDK 的 Windows 环境，于仓库根目录运行：

```powershell
.\scripts\package-windows.ps1
```

若已完成编译和测试，可加 `-SkipBuild` 仅执行打包。脚本使用 Tauri v2 CLI（`desktop\tauri.windows.conf.json`）生成**未签名**的当前用户级 NSIS 安装包（默认安装到 `%LOCALAPPDATA%\Codex Pacer`，支持中/英文界面，并在缺少 WebView2 时通过官方引导程序安装），输出到：

- `build\windows\Codex-Pacer-0.1.0-windows-x64-setup.exe`
- `build\windows\SHA256SUMS`

## Windows 窗口回归验证

在单显示器、96 DPI 的交互式桌面上，用独立数据库和独立偏好复核下列场景。常规的 WebView2 模拟测试不加载真实贴窗逻辑，不能单独证明以下交互通过。

- 关闭及开启「始终置顶」各测一次。展开详情，切到第三个应用，再点 Codex 标题栏。详情应收起，浮窗仍位于 Codex 上方，点击浮窗中心能重新展开。
- 展开详情后最小化 Codex。未置顶时浮窗和非编辑态详情应隐藏，恢复 Codex 后浮窗应出现（约 180ms 淡入、150ms 淡出）。开启置顶时可见。进入新建编辑器后切回 Codex，编辑器保持打开，不提交消息。
- 拖到上下内边缘后检查吸附方向。贴底向上展开，贴顶向下展开。默认下拉尺寸 416 × 560 逻辑像素（最小 360 × 340、最大宽 960），与浮窗同宽并支持拖边实时同步缩放；极简模式收起宽 296 像素，展开/收起带约 210ms/170ms 浮窗宽过渡与圆角幕帘动画。打开「最小化浮窗」后，移出指针收缩为 54 × 54 圆形双环浮窗，移入恢复。
- 使用合成进程存活结果验证 GUI 或内置服务失效后立即丢弃缓存，下次检查重新发现。未强制退出真实 Codex。

PowerShell 不允许运行脚本时，可在 Visual Studio 的 x64 Native Tools 命令提示符中直接执行以下几何和焦点测试，无需更改系统策略。

```bat
if not exist desktop\target mkdir desktop\target
cl.exe /nologo /std:c++17 /EHsc /utf-8 /W4 /WX tests\windows\docking_test.cpp /Fo:desktop\target\docking_test.obj /Fe:desktop\target\docking_test.exe
desktop\target\docking_test.exe
```

## 独立 Python 只读探针

Windows 10.0.26300、Store 包 OpenAI.Codex 26.1218.6710.0（后续已通过 `discover.ps1` 只读复核 26.1218.14179.0）、内置 App Server 0.180.0 真机只读验证通过。独立 stdio 服务前后两次读取的用户和工作区均与桌面索引相符，300 和 10080 分钟额度窗口字段完整。一个已核验归属的样本通过 thread/list 的 ID 和目录检查，thread/queue/list 返回列表。没有验证额度与 GUI 显示值是否一致、队列内容同步、实际入队、执行、忙闲判断或中断。

实测 GUI 为 app\ChatGPT.exe，通过同路径的 utility 子进程托管 app\resources\codex.exe app-server。仅匹配 Codex.exe 或只检查直接子进程会漏检。探针也兼容同包 app\Codex.exe 和直接子进程，这两种布局尚未实测。索引目录比 RPC 多出 `\\?\` 前缀，仅在本地盘符路径去前缀后逐字相等且系统确认同一目录时接受差异。该脚本可单独运行，不需要安装 Pacer。

在 Windows 本机使用普通用户、Python 3.10+，保持已登录的 Codex 桌面端运行。在仓库根目录执行以下命令，也可单独复制 windows_probe.py 到 Windows 执行。

```powershell
python -B .\spikes\m0\windows_probe.py
```

要求唯一运行的 Store 桌面实例及其内置服务，使用默认 .codex 目录。只启动同一安装包内的独立 stdio 子进程，读取账号、额度及最多一个已核验归属的会话的索引元数据，并查询该会话的队列（最多一项，丢弃内容）。额度查询可能访问 Codex 服务。探针不保存或输出原始响应、路径、账号、标题或预览。仅分享最终 JSON。

| stage | 含义 |
| --- | --- |
| windows | 需要 Windows 原生 Python |
| store_gui_and_child | 包、运行实例、子进程或 PowerShell 查询未确认 |
| desktop_identity | 默认数据目录、登录态或唯一工作区未确认 |
| initialize | 内置服务启动、握手或数据目录核对失败 |
| account_and_quota | 账号、工作区或双窗口读取未通过 |
| ownership_index | 本地索引或归属检查失败 |
| thread_metadata | 读取前复核或限定 ID 和目录的查询失败 |
| queue_read | 队列只读请求失败或列表结构不符 |
| recheck | 结束复核失败，丢弃结果 |
| quota_only_no_sample | 账号和额度通过，缺少可验证的会话样本 |
| read_checks_passed | 本次只读检查通过 |

失败时停止，不回退到全局 CLI。失败仅表示当前路径未确认。即使通过，也不能据此确认桌面端忙闲、队列投递、执行或中断能力。真实写入与中断需另行授权并限定测试环境。
