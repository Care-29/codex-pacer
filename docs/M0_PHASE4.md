# M0 第四阶段 · 共享运行时接入和 macOS 辅助功能

**结论**　共享服务与自有测试面板通过隔离实验。真实桌面端未发现可验证的共享接入端点。辅助功能授权生效后能读到焦点窗口，但未识别到对话 ID 或编辑器，应用拒绝了 AXManualAccessibility 属性。本版本不能据此承诺任意桌面对话到点启动或自动中断。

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

[AXProbe.swift](../spikes/m0/ax/AXProbe.swift) 的初轮验证使用以下三个入口。授权后的补测见下文。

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

### 授权后复测

Pacer AX Lab 使用本地临时签名。实测首次手动授权后，独立应用进程返回 trusted=true。更换二进制后，原路径的应用即使通过签名校验，仍曾返回 trusted=false。不能只看设置里的开关。若开关无效，可由用户移除该条目，重新选择已构建的应用。构建脚本在源码、脚本、应用描述及二进制摘要相同且签名有效时复用现有构建。临时目录中验证了连续构建保留原文件、源码变化触发重建。

0.2 版增加了两种显式模式。两者通过标准输入接收单个预期 UUID，拒绝无效输入。用 open 的 --stdin 选项传入受保护的临时文件，--stdout 接收脱敏结果。避免把 ID 放入命令行参数、仓库或报告。

| 模式 | 观察与约束 |
| --- | --- |
| --compare | 只读核对焦点窗口和 AXWebArea 的严格对话地址。另计 AXURL、AXDocument、AXIdentifier、AXDOMIdentifier 中包含预期编号的节点，链接或其他节点命中不能证明当前对话 |
| --electron | 显式请求 [Electron 官方说明的 AXManualAccessibility](https://www.electronjs.org/docs/latest/tutorial/accessibility)，仅在前台且有焦点窗口时采样。已启用则沿用，自行请求成功后尝试关闭并读回。作用于应用进程，无法将该开关限定到某个对话 |

两种模式均不读输入框正文、不填写或点击。窗口或严格地址变化、遍历截断、多个不同目标、缺少地址或与预期不符时保留手选。即便仅有一个匹配也只记为候选。辅助功能返回可设置或可按压，只表示接口能力，不能证明消息被接收或任务停止。

### 真机观察

同一桌面版本下，复核了原隔离目录唯一目标、三个已完成的测试轮次、当前用户与账号归属、额度可用和空队列。桌面宿主按 ID 导航后，对话从 notLoaded 变成 idle。宿主导航用于建立对照，不能作为 Pacer 可用的前台识别接口。测试后已请求切回原工作对话。

初版授权后，前台窗口两次有 10 和 11 个可遍历节点，均未见 AXWebArea 或编辑器。导航到隔离对话后，先后遇到应用失焦、应用在前台但无焦点窗口。以上不足以断言 Codex 不提供控件。没有凭窗口标题或先前的导航成功来认定发送目标。

重新定位应用并由用户处理授权后，0.2 版实测 trusted=true。用同一个签名包复测，整个过程没有开启系统级屏幕阅读器或重启 Codex。

| 样本 | 脱敏观察 | 判定 |
| --- | --- | --- |
| 隔离对话空闲，--compare | 1 个非最小化窗口，前台焦点稳定，遍历未截断。11 个节点、3 个按钮，网页区域、编辑器、匹配的地址和元数据均为 0 | 看到了窗口，无法绑定对话 |
| 同一目标，--electron | 设置属性返回 -25205，仍为 11 个节点，未见发送或停止候选 | 本机 SDK 的 AXError.h 将其定义为 kAXErrorAttributeUnsupported。属性请求未成功，无需回写。不能用 Electron 的通用用法推断此应用支持 |
| 导航后等待 8 秒再检查 | 一度失焦，重新置前后仍为 11 个节点，无目标或编辑器。后续两次失焦时未执行属性请求或遍历 | 延长页面加载时间未改善本次观察。失焦样本不计作控件缺失 |

桌面宿主最后仍为 idle，原三轮均已完成。未发送消息，未尝试中断，未读取草稿或使用全局按键。没有运行轮次时，找不到停止按钮不能证明运行时也没有。由于前置的对话绑定未通过，没有让测试消息进入队列来试探按钮。上述结果限于当前版本、AXChildren 遍历及所检查的属性，未覆盖其他辅助功能模式。

本轮 25 个 Python 单元测试通过。Swift 合成标签、目标冲突与遍历不完整检查、签名校验、AppKit 测试面板和双运行时对照通过。应用包与编译缓存由 Git 忽略，仓库只包含源码和构建脚本。

## 4. 对产品的影响

共享服务仅在已验证的运行时内启用启动和中断。现有桌面实例缺少入口时，保留手选、明确的队列状态和 Pacer 自身的调度暂停。未授权、窗口失焦或目标不确定时，不自动操作原生界面。V04 的原生空闲自动执行、V08 的前台 ID 映射、V09 的真实桌面中断及 V10 的草稿导入仍未验收。
