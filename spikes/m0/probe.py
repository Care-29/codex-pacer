"""macOS M0 diagnostic. Read-only RPCs, no GUI launch, no transcripts in output."""
import json
import os
import pathlib
import plistlib
import select
import sqlite3
import subprocess
import sys
import time
from contextlib import closing


READS = {"initialize", "account/read", "account/rateLimits/read",
         "thread/list", "thread/read", "thread/loaded/list", "thread/turns/list",
         "thread/queue/list"}


def desktop():
    """Check running executable and bundle ID. A CLI process alone is insufficient."""
    rows = subprocess.check_output(
        ["/bin/ps", "-ax", "-o", "pid=,comm="], text=True, stderr=subprocess.DEVNULL)
    found = []
    for line in rows.splitlines():
        parts = line.strip().split(None, 1)
        if len(parts) != 2:
            continue
        pid, path = parts
        if not path.endswith(("/Contents/MacOS/ChatGPT", "/Contents/MacOS/Codex")):
            continue
        info = pathlib.Path(path).parents[1] / "Info.plist"
        with info.open("rb") as f:
            bundle = plistlib.load(f)
        if bundle.get("CFBundleIdentifier") == "com.openai.codex":
            found.append((pid, bundle["CFBundleShortVersionString"]))
    return found[0] if len(found) == 1 else None


class Sidecar:
    methods = READS
    read_timeout = 20

    def __init__(self):
        self.sequence = 0
        self.buf = bytearray()
        self.errors = {}

    def __enter__(self):
        self.process = subprocess.Popen(
            ["codex", "app-server", "--listen", "stdio://"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, bufsize=0)
        return self

    def __exit__(self, *_):
        p = self.process
        p.stdin.close()
        p.stdout.close()
        try:
            p.wait(timeout=3)
        except subprocess.TimeoutExpired:
            p.terminate()  # Only this diagnostic's own subprocess.
            p.wait(timeout=5)

    def send(self, obj):
        self.process.stdin.write(json.dumps(obj).encode() + b"\n")

    def read(self, method, params):
        if method not in self.methods:
            raise ValueError("not a probe method")
        self.sequence += 1
        self.send({"id": self.sequence, "method": method, "params": params})
        end = time.monotonic() + self.read_timeout
        while time.monotonic() < end:
            if b"\n" not in self.buf:
                stream = self.process.stdout
                if not select.select([stream], [], [], max(0, end - time.monotonic()))[0]:
                    break
                chunk = os.read(stream.fileno(), 65536)
                if not chunk:
                    raise EOFError
                self.buf.extend(chunk)
                if len(self.buf) > 8 * 1024 * 1024:
                    raise BufferError
                continue
            line, _, self.buf = self.buf.partition(b"\n")
            reply = json.loads(line)
            if "method" in reply or reply.get("id") != self.sequence:
                continue
            if "error" in reply:
                code = reply["error"].get("code")
                self.errors[method] = code if isinstance(code, int) else "error"
                return {}
            return reply["result"]
        raise TimeoutError

    def initialize(self):
        if not self.read("initialize", {"capabilities": {"experimentalApi": True}, "clientInfo": {
                "name": "codex_pacer_m0", "title": "Pacer M0", "version": "0.1.0"}}):
            raise ConnectionError
        self.send({"method": "initialized", "params": {}})


def windows(result):
    buckets = result.get("rateLimitsByLimitId") or {}
    default = result.get("rateLimits") or {}
    bucket = buckets.get("codex") if buckets else default
    if not bucket or bucket.get("limitId") not in ("codex", None):
        return {}
    parsed = {}
    for key in ("primary", "secondary"):
        item = bucket.get(key) or {}
        duration = item.get("windowDurationMins")
        used = item.get("usedPercent")
        reset = item.get("resetsAt")
        if duration not in (300, 10080):
            continue
        if duration in parsed:
            return {}
        parsed[duration] = {
            "remaining": max(0, min(100, 100 - used)) if type(used) is int else None,
            "reset": reset if type(reset) is int and 10**9 <= reset < 10**10 else None}
    return parsed


def status(thread):
    value = (thread.get("status") or {}).get("type")
    return value if value in ("notLoaded", "idle", "systemError", "active") else "unknown"


def busy_hint(runtime, latest):
    if runtime == "active" or latest == "inProgress":
        return "busy"
    # Detached runtime and persisted history cannot prove GUI idleness.
    return "unknown"


def index_signals(target, user, account, home):
    """Version-specific evidence only. Do not return IDs or read item content."""
    def one(name, sql):
        uri = (home / name).resolve().as_uri() + "?mode=ro"
        with closing(sqlite3.connect(uri, uri=True, timeout=0.3)) as conn:
            conn.execute("PRAGMA query_only=ON")
            return conn.execute(sql, (target,)).fetchone()

    try:
        owner = one("state_5.sqlite",
                    "SELECT creator_user_id, creator_account_id, originator FROM threads WHERE id=?")
        if not user or not account or not owner or owner[:2] != (user, account):
            return {"creatorMatches": False}
        last = one("thread_history_1.sqlite",
                   "SELECT status, completed_at IS NULL FROM thread_turns "
                   "WHERE thread_id=? ORDER BY rollout_ordinal DESC LIMIT 1")
        known = {"completed", "failed", "interrupted", "inProgress"}
        return {"creatorMatches": True, "desktopOrigin": owner[2] == "Codex Desktop",
                "lastStatus": last[0] if last and last[0] in known else None,
                "unfinished": bool(last[1]) if last else None}
    except sqlite3.Error:
        return {"unavailable": True}


def inspect_thread(rpc, target, user, account):
    if not target:
        return {"skipped": True}
    filters = {"currentAccountOnly": True, "includedThreadIds": [target],
               "archived": False, "useStateDbOnly": True, "limit": 1}
    rows = rpc.read("thread/list", filters).get("data", [])
    if len(rows) != 1 or rows[0].get("id") != target:
        return {"visible": False}
    row = rows[0]
    home = pathlib.Path(os.environ.get("CODEX_HOME", pathlib.Path.home() / ".codex"))
    signals = index_signals(target, user, account, home)
    if signals.get("creatorMatches") is False:
        return {"visible": True, "localIndex": signals, "busyHint": "unknown"}
    meta = rpc.read("thread/read", {"threadId": target, "includeTurns": False}).get("thread", {})
    loaded = rpc.read("thread/loaded/list", {"limit": 100})
    turns = rpc.read("thread/turns/list", {"threadId": target, "limit": 1,
                     "sortDirection": "desc", "itemsView": "notLoaded"}).get("data", [])
    latest = turns[0].get("status") if turns else None
    queue = rpc.read("thread/queue/list", {"threadId": target, "limit": 1})
    source = row.get("source")
    return {"visible": True, "idMatches": meta.get("id") == target,
            "cwdMatches": meta.get("cwd") == os.getcwd(),
            "source": source if source in ("cli", "vscode", "exec", "appServer") else "other",
            "originatorPresent": bool(row.get("originator")),
            "latestTurn": latest if latest in ("completed", "failed", "interrupted", "inProgress") else None,
            "localIndex": signals,
            "busyHint": ("busy" if signals.get("lastStatus") == "inProgress"
                         else busy_hint(status(meta), latest)),
            "queueReadable": isinstance(queue.get("data"), list),
            "listStatus": status(row), "readStatus": status(meta),
            "loaded": (True if target in loaded.get("data", []) else
                       False if "data" in loaded and not loaded.get("nextCursor") else None)}


def probe():
    instance = desktop()
    if not instance:
        return {"mode": "no_unique_desktop"}
    with Sidecar() as rpc:
        rpc.initialize()
        first = rpc.read("account/read", {"refreshToken": False})
        user = first.get("userId")
        if not user or (first.get("account") or {}).get("type") != "chatgpt":
            return {"mode": "unbound", "errors": rpc.errors}
        quota = rpc.read("account/rateLimits/read", {"excludeResetCreditDetails": True})
        target = os.environ.get("CODEX_THREAD_ID")
        account = quota.get("accountId")
        thread = inspect_thread(rpc, target, user, account) if account else {"skipped": True}
        last = rpc.read("account/read", {"refreshToken": False})
        check = rpc.read("account/rateLimits/read", {"excludeResetCreditDetails": True})
        if user != last.get("userId") or account != check.get("accountId") or instance != desktop():
            return {"mode": "binding_changed"}
        return {"mode": "independent_stdio", "desktopVersion": instance[1],
                "sameUserAcrossReads": True, "accountIdPresent": bool(quota.get("accountId")),
                "windows": windows(check), "thread": thread, "errors": rpc.errors}


if __name__ == "__main__":
    try:
        result = probe()
        print(json.dumps(result, indent=2))
        sys.exit(0 if result["mode"] == "independent_stdio" and result["accountIdPresent"]
                 and not result["errors"] else 1)
    except Exception as exc:
        print(json.dumps({"probeError": type(exc).__name__}))
        sys.exit(2)
