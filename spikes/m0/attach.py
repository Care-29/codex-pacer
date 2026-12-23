"""Read-only macOS runtime attachment check. Never starts an app server."""
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

from probe import Sidecar, desktop
from shared_lab import Client


class Inspector(Client):
    methods = {"initialize", "server/diagnostics", "thread/loaded/list"}

    def __init__(self, path):
        if not path:
            raise ValueError("socket required")
        super().__init__(path)

    def initialize(self):
        # The desktop may be logged in. Do not run the synthetic lab's auth check.
        Sidecar.initialize(self)

    def send(self, obj):
        if obj.get("method") not in self.methods | {"initialized"}:
            raise ValueError("read-only attachment")
        super().send(obj)

    def contains(self, target):
        cursor = None
        for _ in range(10):
            page = self.read("thread/loaded/list", {"limit": 100, "cursor": cursor})
            if "data" not in page:
                return None
            if target in page["data"]:
                return True
            cursor = page.get("nextCursor")
            if not cursor:
                return False
        return None


def inspect(path, expected_pid, target=None):
    try:
        # macOS Codex creates a user-owned symlink to its short private socket.
        if path.lstat().st_uid != os.getuid():
            return "untrustedSocket"
        endpoint = path.resolve(strict=True)
        st = endpoint.stat()
        if not stat.S_ISSOCK(st.st_mode) or st.st_uid != os.getuid() or st.st_mode & 0o077:
            return "untrustedSocket"
        with Inspector(endpoint) as rpc:
            if sys.platform == "darwin":
                # macOS sys/un.h: SOL_LOCAL = 0, LOCAL_PEERPID = 2.
                if rpc.ws.socket.getsockopt(0, 2) != expected_pid:
                    return "differentServer"
            rpc.initialize()
            if rpc.pid() != expected_pid:
                return "differentServer"
            if not target:
                return "serverOnly"
            if rpc.contains(target) is not True:
                return "targetUnconfirmed"
            return "sameRuntime" if rpc.pid() == expected_pid else "differentServer"
    except (OSError, KeyError, ValueError):
        return "unavailable"
    except Exception as exc:
        # websockets is optional until an actual socket has passed the checks.
        if type(exc).__module__.startswith("websockets."):
            return "handshakeOrTransportFailed"
        raise


def descendant(pid, root, table):
    visited = set()
    while pid in table and pid not in visited:
        if pid == root:
            return True
        visited.add(pid)
        pid = table[pid][0]
    return False


def transport(args):
    if "app-server" not in args:
        return None
    args = args[args.index("app-server")+1:]
    if args[:1] == ["proxy"]:
        return "proxy", None
    for i, arg in enumerate(args):
        if arg == "--listen" and i+1 < len(args):
            value = args[i+1]
        elif arg.startswith("--listen="):
            value = arg.split("=", 1)[1]
        else:
            continue
        if value.startswith("unix://"):
            return "unix", value[7:]
        return ("stdio" if value == "stdio://" else "other"), None
    return ("stdio" if "--stdio" in args else "default"), None


def inventory():
    instance = desktop()
    if not instance:
        return {"mode": "noUniqueDesktop"}
    gui = int(instance[0])
    rows = subprocess.check_output(["/bin/ps", "-ax", "-o", "pid=,ppid=,comm="])
    table = {}
    for line in rows.splitlines():
        fields = line.strip().split(None, 2)
        if len(fields) == 3:
            table[int(fields[0])] = (int(fields[1]), os.fsdecode(fields[2]))
    if gui not in table:
        return {"mode": "desktopChanged"}
    contents = Path(table[gui][1]).parents[1]
    cli = contents / "Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex"
    home = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex"))
    default = home / "app-server-control/app-server-control.sock"
    results = []
    for pid, (_, executable) in table.items():
        if Path(executable) != cli or not descendant(pid, gui, table):
            continue
        args = subprocess.run(["/bin/ps", "-p", str(pid), "-o", "args="],
                              capture_output=True).stdout.decode(errors="replace").split()
        parsed = transport(args)
        if not parsed:
            continue
        kind, address = parsed
        evidence = {"transport": kind, "attachment": "noVerifiedEndpoint"}
        # Do not connect to arbitrary IPC sockets or infer ownership from a path alone.
        if kind == "unix":
            path = Path(address) if address else default
            if path.is_absolute() and path.is_socket() and desktop() == instance:
                evidence["attachment"] = inspect(path, pid, os.environ.get("CODEX_THREAD_ID"))
        results.append(evidence)
    if desktop() != instance:
        return {"mode": "desktopChanged"}
    return {"version": instance[1], "defaultSocket": default.is_socket(),
            "descendantServers": results}


if __name__ == "__main__":
    try:
        print(json.dumps(inventory(), indent=2))
    except Exception as exc:
        print(json.dumps({"error": type(exc).__name__}))
        sys.exit(1)
