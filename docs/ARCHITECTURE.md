# 技术架构

技术栈为 Tauri v2、Rust、React、TypeScript 和 Tailwind CSS。以下模块、SQLite 存储和 IPC 名称为工程建议，待 [技术验证](TECHNICAL_SPIKES.md) 后定稿。本文不代表已有代码。

## 1. 分层与依赖

| 层 | 组件 | 责任 |
| --- | --- | --- |
| 视图 | Capsule、Popover、GuardModal | 展示核心快照、编辑草稿、提交明确操作。窗口不持有业务计时器 |
| 核心 | Coordinator、TaskScheduler、QuotaGuard、Store | 串行处理事件，计算到期、等待原因和保护决策，保存任务与尝试记录 |
| Codex 桥接 | Account、Quota、Threads、Delivery、Control | 绑定当前运行实例，读取账号和额度，识别目标、确认接收、按轮次请求中断 |
| 系统适配 | Lifecycle、Window、Power、Notifications、Shortcuts | macOS 生命周期、窗口坐标与焦点、空闲休眠、系统通知、快捷键与可选辅助功能 |

前端只访问类型化 IPC。Rust 核心依赖桥接、存储、系统和时钟接口。真实实现与测试替身在入口注入。未来 Windows 适配不进入业务判断。

### 推荐目录

~~~text
src-tauri/src/
  main.rs               应用入口、Dock 和窗口
  ipc.rs                命令、事件、输入校验
  core/
    coordinator.rs      运行模式、账号代次、事件分发
    scheduler.rs        排程、等待、提交和核对
    guard.rs            时间段、阈值、放行和倒计时
    store.rs            数据分区与事务
  bridge/
    account.rs          当前身份与连接
    quota.rs            额度快照及周期证据
    threads.rs          对话目录和活动状态
    delivery.rs         提交和接收证据
    control.rs          桌面轮次中断
  os/
    lifecycle.rs        应用启动、退出、睡眠和唤醒
    window.rs           窗口跟随与可选草稿导入
    power.rs            防休眠锁
    notifications.rs    通知
    shortcuts.rs        快捷键
src/
  ipc/                  生成类型与调用封装
  components/           Capsule、Popover、GuardModal
  features/             任务编辑、规则与设置
~~~

## 2. 数据流

1. Pacer 启动时先查询 Codex 桌面应用是否运行。待机只监听系统应用事件。CLI、后台服务或残留文件存在均不足以推断桌面端已启动。
2. 连接已验证的当前实例，取得稳定账号标识，分配连接代次。核对本地分区，拉取初始快照与未决尝试。任何无法归属的数据都不跨账号展示。
3. 核心同时接收系统生命周期、额度及对话变化、到期时间、保护边界和用户命令。优先使用事件，缺失时限频刷新并退避。重连、唤醒、时区变化时重算。
4. 调度与保护共享同一份已校验快照。发送、停止等外部操作使用带代次和版本的请求。耗时 I/O 在核心循环之外执行，返回时再次校验。
5. 持久化后向 UI 发布版本化更新。窗口重开或事件版本跳跃时拉取完整快照。退出 Codex、退出 Pacer 或切换账号时撤销旧订阅、窗口上下文和电源锁。

### 桥接约束

[M0 实测](M0_BRIDGE.md) 已确认独立 stdio 服务与桌面运行时的加载状态不同。忙闲必须保留「未知」分支。实验队列中的 clientUserMessageId 可以关联消息，不能保证去重。

[第二阶段实测](M0_PHASE2.md) 进一步区分了队列接收、轮次启动与中断控制。桥接能力要分别记录能否入队、能否唤起指定会话、能否核实前台目标和能否中断指定轮次。独立进程入队成功不能推出其拥有运行时控制权。未加载时允许用户明确选择仅入队，默认等空闲的任务不可自动改为该模式。当前实验组合中关闭跨进程自动中断，保留 Pacer 暂停与手动停止提示。

优先研究 [App Server 协议](https://developers.openai.com/codex/app-server/) 的账号、额度与会话接口及 [CLI 的 queue 命令](https://developers.openai.com/codex/cli/reference/)。协议存在不保证能访问现有桌面端、证明会话归属或取得接收回执。

[第三阶段对照实验](M0_PHASE3.md) 表明连接到同一 App Server 的客户端可互相启动和中断轮次。必须将能力绑定到运行实例与连接代次。独立服务的 notLoaded 和桌面端的 idle 都不能证明原服务已释放写入权。写入冲突时保留原目标，不尝试强制接管。

[第四阶段](M0_PHASE4.md) 对 macOS Unix 套接字接入增加了对端进程、协议 PID 和目标加载状态的交叉检查。断开后重新验证。同一份历史可以同时被两个服务读取。辅助功能路径还需单独确认授权、焦点、对话 ID 和控件能力。自有测试面板通过不代表真实桌面会话可控。

- 不从空白连接、全局会话目录或最近活跃记录推定当前桌面账号。辅助功能仅在获授权时读取必要界面信息。
- 消息发送适配器需声明是否能验证目标、确认接收、判断忙闲和排队。优先选择不在命令行参数暴露消息的已验证通道。若评估 CLI，使用独立参数而非拼接 shell 命令，评估进程参数可见性，不记录正文。
- 只对能证明属于当前桌面实例的活动轮次请求中断。不向整个 Codex 进程发送信号，不触碰独立终端任务。
- 在每次提交和中断前验证能力。桌面端退出后放弃尚未发出的调用。对已在途的操作按 [未决结果](STATE_MACHINES.md) 处理。

## 3. 核心数据

建议使用本地 SQLite 支持事务和唯一约束。全局设置与账号分区分开。下表为概念字段，不固定具体编码。

| 对象 | 关键字段 | 约束 |
| --- | --- | --- |
| Runtime | mode、bindingGeneration、capabilities、revision | 易失状态，代次变化时原 IPC 操作失效 |
| AccountScope | localAccountKey、settings | 由可靠身份映射，不以邮箱或昵称单独决定 |
| QuotaSnapshot | observedAt、freshness、windows[] | 窗口保留来源 ID、时长、已用比例、重置点和周期证据。未知值不能填成 0 或 100 |
| Task | id、accountKey、version、target、prompt、trigger、busyPolicy、quotaPolicy、status、reasons、createdAt | target 区分已有对话 ID 与待创建的项目。切换窗口不改变已存目标 |
| Trigger | kind、dueAt、zone、duration、windowRef、boundResetAt | 依据四种触发类型校验必填字段，统一时间单位 |
| Attempt | attemptId、taskId、accountKey、targetId、phase、receiptRef | 提交前落盘，每任务最多一个未决尝试。成功清除任务正文，仅保留必要去重信息 |
| Rule | id、weekdays、localRange、windowPolicies[] | 按周验证重叠。阈值基于剩余比例 |
| GuardDecision | scope、cycle、ruleId、thresholdId、action、until | 记录放行、暂缓和停机依据，按窗口失效 |
| Preferences | locale、theme、capsule、shortcuts、autoStart、preventSleep | 仅共享全局偏好。自定义提示词保存在账号内 |

本地数据库限制为当前系统用户访问。默认不记录正文、剪贴板、凭证、原始账号信息或完整协议响应。成功或删除后清理业务数据，不构建历史表。逻辑删除不承诺擦除文件系统备份。投递和外部服务间没有跨进程事务，结果模糊时依靠核实与人工确认避免重复。

## 4. IPC 草案

以 Rust 数据类型生成 TypeScript 绑定。所有写命令绑定当前连接代次，修改已有对象时附预期版本。账号归属由后端决定，前端不能指定任意账号或执行任意命令。

| 命令 | 输入与结果 |
| --- | --- |
| get_snapshot | 返回模式、能力、当前分区的任务摘要、额度、保护、偏好和版本 |
| list_threads | 分页与项目筛选，返回对话元数据和可空的 activeThreadId |
| get_task / schedule_task / update_task | 按需加载正文，创建或修改任务，返回校验后的任务版本 |
| task_action | 暂停、恢复、立即发送、复制、取消、删除、重试、确认过期或核对送达，返回新状态 |
| update_guard_config / resolve_guard | 保存时间规则，或按当前告警 ID、窗口和阈值选择停止、放行、暂缓 |
| refresh_quota / import_draft | 主动刷新或由用户发起导入，返回状态或明确失败原因 |
| update_preferences / update_templates | 全局偏好和账号快捷提示词分开写入 |

事件包含 runtime_changed、quota_updated、tasks_changed、guard_triggered、guard_changed、capabilities_changed。事件仅携带必要摘要和版本，避免向隐藏窗口广播正文。错误区分账号已变、状态已变、能力不可用、目标不确定、数据过期、提交未知。具体操作状态与可用按钮由核心计算。
