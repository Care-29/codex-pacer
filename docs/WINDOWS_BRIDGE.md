# Windows 桌面桥接只读验证

当前仅在 macOS 上用合成数据验证探针。Windows 版本、安装包版本、App Server 版本和真机结果均待记录。此探针独立于产品，不开启 Windows 投递功能。

在 Windows 本机使用普通用户、Python 3.10+，保持已登录的 Codex 桌面端运行。在仓库根目录执行以下命令，也可单独复制 windows_probe.py 到 Windows 执行。

```powershell
py -3 -B .\spikes\m0\windows_probe.py
```

探针假设 Store 包名为 OpenAI.Codex，唯一 GUI 有直接运行的 resources\codex.exe app-server 子进程，数据在用户目录的 .codex 中。这些是待验证的候选条件。只启动同一安装包内的独立 stdio 子进程，读取账号、额度及最多一个已核验归属的会话的索引元数据。额度查询可能访问 Codex 服务。探针不保存或输出原始响应、路径、账号、标题或预览。仅分享最终 JSON。

| stage | 含义 |
| --- | --- |
| windows | 需要 Windows 原生 Python |
| store_gui_and_child | 包、运行实例、子进程或 PowerShell 查询未确认 |
| desktop_identity | 默认数据目录、登录态或唯一工作区未确认 |
| initialize | 内置服务启动、握手或数据目录核对失败 |
| account_and_quota | 账号、工作区或双窗口读取未通过 |
| ownership_index | 本地索引或归属检查失败 |
| thread_metadata | 读取前复核或限定 ID 和目录的查询失败 |
| recheck | 结束复核失败，丢弃结果 |
| quota_only_no_sample | 账号和额度通过，缺少可验证的会话样本 |
| read_checks_passed | 本次只读检查通过 |

失败时停止，不回退到全局 CLI。失败仅表示当前路径未确认。即使通过，也不能据此确认桌面端忙闲、队列投递、执行或中断能力。真实写入与中断需另行授权并限定测试环境。
