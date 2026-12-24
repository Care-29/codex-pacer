# 工作原理

[English](HOW_IT_WORKS.en.md) · [使用手册](USER_GUIDE.zh-CN.md)

## 1. 如何接入 Codex

Pacer 需要本机运行且已登录的 Codex 桌面端。它启动桌面安装包自带的 Codex CLI 的 App Server 子进程，通过标准输入和输出（stdio）交换逐行 JSON 请求和响应（JSON-RPC 风格），使用现有登录态，无需另行配置 API Key。

Pacer 交叉核对桌面端登录身份、本地工作区和 CLI 返回的账号信息，确认一致后才使用读取结果和允许提交。

## 2. 通过什么方式读取哪些信息

- **App Server 接口**：通过 `account/read` 和 `account/rateLimits/read` 读取账号验证信息、普通用量许可、5 小时与每周额度的用量比例及预计重置时间。
- **本机 Codex 索引**：只读查询 Codex 的 SQLite 数据库，获取项目和已有对话的元数据，包括项目名称、对话 ID、标题、工作目录及更新时间等，用于列出和核对目标。不读取对话正文，不依赖识屏或模拟点击。

## 3. 如何定时向 Codex 发送消息

Pacer 在设定时间到达后重新核验账号、额度、保护阈值和目标，通过 App Server 的 `thread/list` 确认指定已有对话，再以 `thread/queue/add` 将消息正文和唯一提交编号加入该对话的 Codex 原生队列。Pacer 核对返回的队列编号和消息证据后确认入队；结果不明时不自动重复提交。

这不是模拟键盘发送，也不是直接调用模型 API。Codex 自己决定执行队列中的消息，确认入队不代表模型开始、完成或回复。

这些本机接口并非稳定的公开 API，Codex 更新后可能变化。安装、运行条件及隐私说明见[使用手册](USER_GUIDE.zh-CN.md)。
