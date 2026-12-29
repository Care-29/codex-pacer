# Windows 桌面桥接只读验证

Windows 10.0.26300、Store 包 OpenAI.Codex 26.1218.6710.0、内置 App Server 0.180.0 真机只读验证通过。独立 stdio 服务前后两次读取的用户和工作区均与桌面索引相符，300 和 10080 分钟额度窗口字段完整。一个已核验归属的样本通过 thread/list 的 ID 和目录检查，thread/queue/list 返回列表。没有验证额度与 GUI 显示值是否一致、队列内容同步、实际入队、执行、忙闲判断或中断。

实测 GUI 为 app\ChatGPT.exe，通过同路径的 utility 子进程托管 app\resources\codex.exe app-server。仅匹配 Codex.exe 或只检查直接子进程会漏检。探针也兼容同包 app\Codex.exe 和直接子进程，这两种布局尚未实测。索引目录比 RPC 多出 `\\?\` 前缀，仅在本地盘符路径去前缀后逐字相等且系统确认同一目录时接受差异。此探针独立于产品，不开启 Windows 投递功能。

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
