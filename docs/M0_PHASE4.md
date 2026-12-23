# M0 第四阶段 · 共享运行时接入和 macOS 辅助功能

**结论**　能验证两个客户端是否连到同一测试服务，也能通过 macOS 辅助功能接口操作本进程测试控件。本机桌面端未发现可验证的共享接入端点，跨进程控制 Codex 原生界面尚未通过。第一版不能据此承诺任意桌面对话到点启动或自动中断。

环境为 macOS 26.6.2、桌面端 26.1218.42203、codex-cli 0.180.0-alpha.5。以下是本机样本，其他版本需要重测。

## 1. 共享运行时

### 本机入口核对

- [官方 App Server 协议](https://developers.openai.com/codex/app-server/) 提供 stdio、WebSocket 和 Unix 套接字传输。[CLI 参考](https://developers.openai.com/codex/cli/reference/) 的远程连接选项适用于所列 CLI 命令。本机 codex app --help 没有展示选择已有 App Server 的选项。
- [桌面远程连接文档](https://learn.chatgpt.com/docs/remote-connections) 介绍设备连接及 SSH 主机。本轮没有找到能用这些设置把第三方客户端绑定到本机现有桌面对话的官方步骤。没有启用远程访问或修改用户配置。
- 进程树中有两个内置 App Server。一个未显式指定传输，另一个使用 stdio。两者均未发现具名 Unix 套接字。默认控制套接字不存在，daemon version 查询也返回路径不存在。
- 只读探针 [attach.py](../spikes/m0/attach.py) 只跟踪已运行桌面应用的内置子进程，识别显式 Unix 监听。即便默认路径上存在独立服务，也不会仅凭路径给出接入成功。未处理自定义 TCP、SSH、托管代理或无法从进程参数可靠解析的路径。未启动、重启或接管桌面端。

### 同历史、不同服务的对照

[attach_lab.py](../spikes/m0/attach_lab.py) 在相同临时 HOME 和 CODEX_HOME 中启动两个未登录的服务。服务 A 持有合成对话，服务 B 可读同一对话 ID 和目录。模型地址指向不可用的本机端口，仅验证轮次启动与中断。

| 操作 | 实测结果 |
| --- | --- |
| 对 A 核对内核对端 PID、协议 PID 和加载列表 | sameRuntime |
| 连接到 A 的第二个客户端定时调用 turn/start | 在两端核实同一轮次及客户端消息编号，原客户端中断成功 |
| 带着 A 的期望 PID 连接 B | differentServer |
| 使用 B 的正确 PID 查同一对话 | B 的历史可见，状态为 notLoaded，判定 targetUnconfirmed |
| 第二个客户端退出并重新连接 A | 再次确认 sameRuntime，能精确中断原客户端新启动的合成轮次 |

macOS 上该 CLI 为实验端点创建了符号链接。探针核对链接与实际套接字所有者、套接字类型和访问模式，结合 LOCAL_PEERPID 与 server/diagnostics 复核进程。加载列表最多检查 10 页，未能确认就保持未知。探针不输出 PID、路径或对话 ID。协议请求限定为初始化、进程诊断和加载列表。

sameRuntime 只证明采样时进程与目标的对应关系，不能代替登录身份、额度、忙闲及提交前的再次核验。测试对话的写入与中断均在隔离服务内执行。真实桌面进程没有可验证端点，不能把上述结果套用到它。

## 2. macOS 辅助功能

[AXProbe.swift](../spikes/m0/ax/AXProbe.swift) 包含三个独立入口。

| 模式 | 行为与本次结果 |
| --- | --- |
| 默认只读 | 检查授权、实例数量和前台状态。授权后仅统计窗口目标候选、输入控件与可按压的候选按钮，不读取输入框正文。未授权或目标不明确时手选 |
| --fixture | 对自身非激活测试面板使用 AXUIElementSetAttributeValue 与 AXUIElementPerformAction。写入合成文本、触发发送、拒绝过期轮次、停止正确轮次及核实回调均通过 |
| --request | 仅在用户主动选择后请求系统展示权限提示。该模式不修改权限，返回值只表示发起时状态 |

真实探针采样时找到一个桌面应用实例，应用不在前台，AXIsProcessTrusted 为 false。本轮没有更改系统授权、切换对话、读取真实草稿、发出真实消息或尝试真实中断。自有控件测试不能证明 Electron 编辑器支持 AXValue 写入，也不能证明真实按钮支持 AXPress。

[Apple 授权接口](https://developer.apple.com/documentation/applicationservices/1459186-axisprocesstrustedwithoptions) 的提示异步展示。授权后必须重新检查。示例程序只在自身控件中写入。真实路径仅做只读检查，不能用标题、最近活跃时间、按钮数量或全局按键确定操作目标。后续需要用户授权后核实焦点窗口、唯一目标 ID、控件能力及同一轮次的终态，任何一步不能确认均停止操作。[Apple AX 操作接口](https://developer.apple.com/documentation/applicationservices/1462091-axuielementperformaction) 的返回值也不能单独证明业务成功。

## 3. 复现与边界

从仓库根目录运行。共享实验沿用第三阶段的 Python 依赖。默认检查不会请求辅助功能权限。

~~~sh
python3 -B -m unittest discover -s spikes/m0 -v
uv run --no-project --with websockets==16.0 python -B spikes/m0/attach.py
uv run --no-project --with websockets==16.0 python -B spikes/m0/attach_lab.py
sh spikes/m0/ax/build.sh
"spikes/m0/ax/.build/Pacer AX Lab.app/Contents/MacOS/PacerAXLab" --fixture
~~~

如需测试授权，先构建本地应用，再由用户决定是否执行以下命令。只给 Pacer AX Lab 授权。完成后可在系统设置的「隐私与安全性 → 辅助功能」撤销。重新构建本地临时签名应用后需要再次确认权限状态。

~~~sh
app="$PWD/spikes/m0/ax/.build/Pacer AX Lab.app"
open -g -W "$app" --args --request
~~~

本轮 25 个 Python 单元测试通过。Swift 合成标签检查、签名校验、AppKit 测试面板和双运行时对照通过。应用包与编译缓存由 Git 忽略，仓库只包含源码和构建脚本。

## 4. 对产品的影响

共享服务仅在已验证的运行时内启用启动和中断。现有桌面实例缺少入口时，保留手选、明确的队列状态和 Pacer 自身的调度暂停。未授权、窗口失焦或目标不确定时，不自动操作原生界面。V04 的原生空闲自动执行、V08 的前台 ID 映射、V09 的真实桌面中断及 V10 的草稿导入仍未验收。
