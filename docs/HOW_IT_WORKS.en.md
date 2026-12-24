# How it works

[简体中文](HOW_IT_WORKS.zh-CN.md) · [User guide](USER_GUIDE.en.md)

This describes the implemented ordinary mode, not the entire product roadmap.

```mermaid
flowchart LR
  U[AppKit window / React UI] -->|Scoped IPC| R[Tauri / Rust runtime]
  C[Running Codex desktop] -->|Local identity and thread index| R
  R -->|Read account and both limits| S[Bundled CLI App Server]
  R -->|Atomic saves and checks| D[(Local SQLite)]
  R -->|One eligible native queue submission| S
  S -->|Queue ID and matching receipt| R
  R -->|State and history| U
  S -->|Codex native processing| C
```

## Components and data flow

1. **Desktop layer:** AppKit code in `desktop/native/` observes app lifecycle and manages floating window geometry, level, menu bar and sleep assertions. Process and visible window geometry are used for layout, not screenshots or window titles for thread identification.
2. **Interface:** React and TypeScript in `ui/` display usage, tasks, settings and history in a Tauri WebView. The window is not the scheduler; the Rust background process runs after the panel collapses or closes.
3. **Connection and reads:** `desktop/src/usage.rs` and `desktop/src/live.rs` verify a unique Codex desktop instance, local identity/workspace, bundled CLI account, ordinary usage eligibility and both windows. A separate CLI, a matching title or similar percentages cannot substitute for identity. The bundled CLI still needs Codex's backend; Pacer does not operate a separate cloud service.
4. **Scheduler and storage:** `desktop/src/live.rs` and `src-tauri/src/live.rs` implement due evaluation, account protection, schedule/text versions, unresolved locks, transactions and history. SQLite is currently at schema v8; local partitions use a digest of user and workspace.
5. **Native queue:** persist a unique attempt before requesting `thread/queue/add` through the bundled CLI local App Server protocol. Match the target, client message ID, queue ID and text evidence before confirming acceptance. Unknown results are never automatically replayed. Codex processes its queue; ordinary mode does not equate acceptance with execution or completion.

## Safety and failure handling

- **Identity:** account, workspace, target, connection generation and task version must match. Obsolete callbacks and concurrent requests cannot authorize another generation. Missing older creator metadata, competing workspaces or an absent target lead to a safe refusal. Ordinary mode lists only verifiable local desktop conversations.
- **Usage:** periodic refresh and rechecks on reconnection, system events and manual retries. Submission requires fresh usage, valid reset times, eligibility, balances for both windows and protection thresholds. Failure or staleness cannot authorize sending. Last-known verified usage may be displayed as stale; same-account protection settings become read-only when it is unsafe to change them.
- **Queue and restart:** atomic SQLite writes reserve an attempt before submission. Unknown delivery or a crash preserves the unresolved lock. A process exit code is not delivery evidence, and creating a repeat request is not an automatic recovery strategy. History pruning does not clear unresolved locks.
- **Time and system:** local date/time and relative delays are evaluated again after wake or clock change. Misses beyond an hour require rescheduling. Both apps, a usable Mac, network and account availability are prerequisites; hard real-time delivery is not guaranteed.
- **History:** delivery and execution are independent; account-scoped text, versions, attempts and evidence are retained for about 90 days. Without trustworthy correlated turn events, execution remains unknown, not stopped or completed.

## Privacy boundary

Pacer uses locally permission-restricted Application Support and SQLite storage; it makes no additional encryption claim. Pending/history text and settings are local. Messages submitted to Codex are processed by Codex under its own service. Pacer does not store credentials in its database or dump raw interface responses; bounded diagnostics record allowlisted categories and times. Ordinary mode cross-checks local desktop markers and CLI evidence. Some interfaces are not public stable contracts, so future Codex changes may break reads or queue submission; Pacer fails closed.

## Verification boundary

`--demo` uses in-memory simulated data; `--demo-saved` uses a separate persistent simulation workspace. `--ui-smoke`, `--background-smoke` and offscreen tests use synthetic accounts and receipts to exercise real UI, IPC and transactions with a simulated adapter. They are not proof of real-account, cross-version delivery or evidence that extended demo rules, true reset triggers, native interruption and automatic thread creation are supported in ordinary mode. Previous technical experiments are historical observations, not a general compatibility guarantee.

More: [development and verification](DEVELOPMENT.md).
