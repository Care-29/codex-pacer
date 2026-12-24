# How it works

[简体中文](HOW_IT_WORKS.zh-CN.md) · [User guide](USER_GUIDE.en.md)

**Current `main` source:** the RPC-first conversation directory described here has not been released in the v0.1.0 DMG. That download uses the previous read-only local-index-first directory.

![Codex Pacer App Server integration and native queue flow](public-media/how-it-works.en.svg)

## 1. Connecting to Codex

With the desktop app running and signed in, Pacer launches its bundled Codex CLI App Server as a separate subprocess, exchanging newline-delimited JSON requests and responses (JSON-RPC style) via stdio. It uses the existing sign-in and cross-checks desktop identity, user and workspace with CLI evidence; no separate API key is required.

## 2. Reading account, usage, conversations and projects

- **Account and quota:** `account/read` and `account/rateLimits/read` provide identity verification, ordinary usage eligibility, five-hour and weekly usage and estimated reset times.
- **Conversations:** prefer App Server's `thread/list` for conversation titles and update times, using current-account filtering, indexed metadata only, bounded pagination and only IDs whose ownership and working directory the local read-only index has verified. RPC account visibility alone is not creator ownership. Explicit conflicts or a partial failed listing cannot authorize a submission. Missing RPC titles, explicit initial method/parameter incompatibility or the bounded directory-size limit use the same-account local label compatibility path; a successfully omitted ID is not selectable. Thread responses can contain a first-message preview; Pacer ignores it, never stores or displays it and does not request full conversation history.
- **Projects:** desktop project order, local/cloud group membership and ownership evidence still use read-only local SQLite metadata. The bundled CLI supports experimental `project/list`, but its project IDs and metadata do not yet establish an authoritative mapping to the current desktop sidebar, and it lacks an explicit account filter. Pacer does not guess project identity from names or paths.

## 3. Submitting scheduled messages

At the scheduled time, Pacer rechecks identity, usage, thresholds and the exact existing target via `thread/list`; it persists a unique attempt before calling experimental `thread/queue/add` with the target, message and unique submission identifier. It confirms native queue acceptance only after matching the receipt. Ambiguous delivery is not automatically replayed; acceptance does not prove model execution, completion or reply.

The local interfaces are published in Codex App Server's protocol, not a guarantee of compatibility with every desktop version. No keystroke simulation, separate cloud relay or direct model API call is used. See the [user guide](USER_GUIDE.en.md) for usage and privacy.
