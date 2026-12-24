# How it works

[简体中文](HOW_IT_WORKS.zh-CN.md) · [User guide](USER_GUIDE.en.md)

## 1. Connecting to Codex

Pacer requires a running, signed-in Codex desktop app on the Mac. It launches an App Server subprocess using the Codex CLI bundled in the desktop app and exchanges newline-delimited JSON requests and responses (JSON-RPC style) over standard input and output (stdio). It uses the existing sign-in, with no separate API key to configure.

Pacer cross-checks the desktop identity and local workspace against the account information returned by the CLI before trusting reads or allowing submissions.

## 2. What it reads and how

- **App Server interfaces:** `account/read` and `account/rateLimits/read` supply account verification information, ordinary usage eligibility, and usage percentages and estimated reset times for the five-hour and weekly windows.
- **Local Codex indexes:** read-only queries against Codex's SQLite databases retrieve project and existing conversation metadata, including project names, conversation IDs, titles, working directories and update times, to list and verify targets. Pacer does not read conversation bodies or rely on screen recognition or simulated clicks.

## 3. Submitting scheduled messages to Codex

When a scheduled time arrives, Pacer rechecks the account, usage, protection thresholds and target. It verifies the existing conversation via App Server's `thread/list`, then uses `thread/queue/add` to add the message text and a unique submission identifier to that conversation's native Codex queue. Pacer confirms acceptance only after checking the returned queue ID and message evidence; ambiguous outcomes are not automatically replayed.

This is neither simulated keyboard input nor a direct model API call. Codex decides how to process queued messages. Queue acceptance does not prove that the model started, completed or replied.

These local interfaces are not stable public APIs and may change with Codex updates. See the [user guide](USER_GUIDE.en.md) for installation, runtime requirements and privacy information.
