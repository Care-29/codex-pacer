"""Windows Store candidate bridge. Only print fixed stages, booleans and versions."""
import json
import os
import platform
import queue
import re
import sqlite3
import subprocess
import sys
import threading
import time
from contextlib import closing, contextmanager
from pathlib import Path


# Require a running packaged GUI and its own bundled App Server executable.
# Never guess a CLI from PATH or launch the desktop application.
DISCOVER = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$pkg = @(Get-AppxPackage -Name OpenAI.Codex)
if ($pkg.Count -ne 1 -or $pkg[0].SignatureKind -ne 'Store') { exit 1 }
$root = $pkg[0].InstallLocation + '\'
$rows = @(Get-CimInstance Win32_Process -Filter "Name='Codex.exe' OR Name='ChatGPT.exe'")
$gui = @($rows | Where-Object {
    $_.ExecutablePath -and $_.ExecutablePath.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -and
    $_.CommandLine -and $_.CommandLine -notmatch '\s--type=' -and
    $_.ExecutablePath.Substring($root.Length) -in @('app\ChatGPT.exe','app\Codex.exe')
})
if ($gui.Count -ne 1) { exit 2 }
$cli = Join-Path (Split-Path $gui[0].ExecutablePath) 'resources\codex.exe'
$parents = @($gui[0].ProcessId)
$parents += @($rows | Where-Object {
    $_.ParentProcessId -eq $gui[0].ProcessId -and $_.ExecutablePath -eq $gui[0].ExecutablePath -and
    $_.CommandLine -match '\s--type=utility(\s|$)'
} | Select-Object -ExpandProperty ProcessId)
$child = @($rows | Where-Object {
    $_.ParentProcessId -in $parents -and $_.ExecutablePath -eq $cli -and
    $_.CommandLine -match '\sapp-server(\s|$)'
})
if ($child.Count -ne 1) { exit 3 }
@{pid=$gui[0].ProcessId; serverPid=$child[0].ProcessId; cli=$cli; version=$pkg[0].Version.ToString()} | ConvertTo-Json -Compress
"""


def require(ok):
    if not ok:
        raise ValueError


def desktop():
    shell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    raw = subprocess.check_output([str(shell), "-NoProfile", "-NonInteractive", "-Command", DISCOVER],
                                  stderr=subprocess.DEVNULL, timeout=15)
    return json.loads(raw.decode("utf-8-sig"))


@contextmanager
def database(home, name):
    with closing(sqlite3.connect((home / name).as_uri() + "?mode=ro", uri=True, timeout=.25)) as db:
        db.execute("BEGIN")
        yield db


def owner(home):
    with database(home, ".codex-global-state.sqlite") as db:
        def setting(key):
            return json.loads(db.execute("SELECT value FROM settings WHERE key=?", (key,)).fetchone()[0])
        checkpoint = setting("client-session-checkpoint")
        who = checkpoint["identity"]
        user = who["userId"]
        require(checkpoint["version"] == 1 and who["isAuthenticated"] is True and
                isinstance(user, str) and user.strip())
        accounts = set()
        for key in setting("new-task-execution-by-account-project").keys():
            pair = json.loads(key)
            require(isinstance(pair, list) and len(pair) >= 2)
            if pair[1] == user:
                accounts.add(pair[0])
        account, = accounts
        require(isinstance(account, str) and account.strip())
        return user, account


def sample(home, identity):
    with database(home, "state_5.sqlite") as db:
        require(not db.execute("""SELECT 1 FROM threads WHERE originator='Codex Desktop'
            AND creator_user_id=? AND creator_account_id<>? LIMIT 1""", identity).fetchone())
        return db.execute("""SELECT id,cwd FROM threads WHERE creator_user_id=?
            AND creator_account_id=? AND originator='Codex Desktop' AND archived=0
            AND attached_thread_parent_id IS NULL AND source='vscode'
            AND COALESCE(thread_source,'') NOT IN ('guardian_review','subagent')
            ORDER BY id LIMIT 1""", identity).fetchone()


class Rpc:
    methods = {"initialize", "account/read", "account/rateLimits/read", "thread/list",
               "thread/queue/list"}

    def __init__(self, cli):
        self.process = subprocess.Popen([cli, "app-server", "--listen", "stdio://"],
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL)
        self.seq = 0
        self.lines = queue.Queue(64)
        threading.Thread(target=self.pump, daemon=True).start()

    def pump(self):
        # Windows select() cannot wait for an anonymous subprocess pipe.
        while True:
            line = self.process.stdout.readline(4 * 1024 * 1024)
            self.lines.put(line)
            if not line.endswith(b"\n"):
                return

    def call(self, method, params):
        require(method in self.methods)
        self.seq += 1
        p = self.process
        p.stdin.write(json.dumps(dict(id=self.seq, method=method, params=params)).encode() + b"\n")
        p.stdin.flush()
        end = time.monotonic() + 15
        while True:
            line = self.lines.get(timeout=end - time.monotonic())
            require(line.endswith(b"\n"))
            reply = json.loads(line)
            if "method" in reply or reply.get("id") != self.seq:
                continue
            require("error" not in reply and isinstance(reply["result"], dict))
            if method == "initialize":
                p.stdin.write(b'{"method":"initialized","params":{}}\n')
                p.stdin.flush()
            return reply["result"]

    def close(self):
        p = self.process
        try:
            p.stdin.close()
            p.wait(timeout=3)
        except (OSError, subprocess.TimeoutExpired):
            p.kill()  # Only our own diagnostic child.
            p.wait(timeout=5)
        p.stdout.close()


def check_account(call, identity):
    user, account = identity
    login = call("account/read", {"refreshToken": False})
    require(login["account"]["type"] == "chatgpt" and login["userId"] == user)
    limits = call("account/rateLimits/read", {"excludeResetCreditDetails": True})
    require(limits["accountId"] == account)
    buckets = limits.get("rateLimitsByLimitId")
    bucket = buckets["codex"] if buckets else limits["rateLimits"]
    require(bucket.get("limitId") in (None, "codex"))
    items = [bucket[k] for k in ("primary", "secondary")]
    require({i["windowDurationMins"] for i in items} == {300, 10080})
    require(all(type(i["usedPercent"]) is int and 0 <= i["usedPercent"] <= 100 and
                type(i["resetsAt"]) is int and 10**9 <= i["resetsAt"] < 10**10 for i in items))


def same_directory(indexed, reported):
    if not isinstance(reported, str):
        return False
    if indexed == reported:
        return True
    # Windows SQLite can retain the verbatim drive prefix omitted by thread/list.
    # Do not canonicalize unrelated aliases, UNC paths or case changes.
    prefix = "\\\\?\\"
    plain = indexed.removeprefix(prefix)
    if (not re.match(r"^[a-zA-Z]:\\", plain) or
            plain != reported.removeprefix(prefix)):
        return False
    try:
        return os.path.isdir(plain) and os.path.samefile(indexed, reported)
    except OSError:
        return False


def run(report):
    report["stage"] = "windows"
    require(sys.platform == "win32")
    report["os"] = platform.version()
    report["stage"] = "store_gui_and_child"
    host = desktop()
    report["package"] = host["version"]
    report["stage"] = "desktop_identity"
    home = Path.home() / ".codex"
    require("CODEX_HOME" not in os.environ or Path(os.environ["CODEX_HOME"]).resolve() == home.resolve())
    identity = owner(home)
    report["stage"] = "initialize"
    with closing(Rpc(host["cli"])) as rpc:
        init = rpc.call("initialize", {"capabilities": {"experimentalApi": True},
                        "clientInfo": {"name": "pacer_probe", "version": "0.1.0"}})
        match = re.search(r"/(\d+\.\d+\.\d+)\b", init.get("userAgent", ""))
        report["server"] = match.group(1) if match else "unknown"
        require(Path(init["codexHome"]).resolve() == home.resolve())
        report["stage"] = "account_and_quota"
        check_account(rpc.call, identity)
        report["stage"] = "ownership_index"
        row = sample(home, identity)
        if row:
            report["stage"] = "thread_metadata"
            tid, cwd = row
            require(isinstance(tid, str) and tid.strip() and isinstance(cwd, str) and cwd.strip())
            require(desktop() == host and owner(home) == identity)
            data = rpc.call("thread/list", dict(currentAccountOnly=True, includedThreadIds=[tid],
                            archived=False, sourceKinds=["vscode"], useStateDbOnly=True, limit=1))["data"]
            require(len(data) == 1 and data[0]["id"] == tid and same_directory(cwd, data[0]["cwd"]))
            report["stage"] = "queue_read"
            queue_result = rpc.call("thread/queue/list", {"threadId": tid, "limit": 1})
            require(isinstance(queue_result["data"], list))
            del queue_result
        report["stage"] = "recheck"
        check_account(rpc.call, identity)
        require(desktop() == host and owner(home) == identity and sample(home, identity) == row)
        report["stage"] = "read_checks_passed" if row else "quota_only_no_sample"


def main():
    report = {"ok": False}
    try:
        run(report)
        report["ok"] = report["stage"] == "read_checks_passed"
    except Exception:
        pass  # Raw errors may contain local paths, account IDs or message contents.
    print(json.dumps(report))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
