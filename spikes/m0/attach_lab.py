"""Positive and negative controls on the same synthetic history, distinct runtimes."""
import json
import os
from pathlib import Path
import subprocess
import sys

from attach import inspect
from queue_lab import check_child, run
from shared_lab import Client, dispatch, require, until


def experiment():
    check_child()
    root = Path(os.environ["HOME"])
    paths = [root / name for name in ("primary.sock", "other.sock")]
    processes = []
    results = {}
    try:
        for path in paths:
            processes.append(subprocess.Popen(
                ["codex", "app-server", "--listen", "unix://" + str(path)],
                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
            require(until(path.is_socket), "socket not ready")
        first, other = processes
        with Client(paths[0]) as owner:
            owner.initialize()
            require(owner.pid() == first.pid, "server mismatch")
            target = owner.read("thread/start", {"cwd": os.getcwd(), "ephemeral": False,
                                "approvalPolicy": "never", "sandbox": "read-only",
                                "historyMode": "paginated"})["thread"]["id"]
            results["initial"] = inspect(paths[0], first.pid, target)
            require(results["initial"] in ("sameRuntime", "targetUnconfirmed"), results["initial"])
            with Client(paths[0]) as client:
                client.initialize()
                results["startedByAttachedClient"] = dispatch(client, owner, target)
            require(results["startedByAttachedClient"].get("confirmed"), "start failed")
            require(until(lambda: owner.idle(target)), "not idle")
            with Client(paths[1]) as detached:
                detached.initialize()
                row = detached.metadata(target)
                results["sameHistory"] = row["id"] == target and row["cwd"] == os.getcwd()
                results["otherView"] = row["status"]["type"]
            results["wrongPid"] = inspect(paths[1], first.pid, target)
            results["wrongRuntime"] = inspect(paths[1], other.pid, target)
            require(results["sameHistory"] and results["wrongPid"] == "differentServer"
                    and results["wrongRuntime"] == "targetUnconfirmed", "negative control")
            results["reattach"] = inspect(paths[0], first.pid, target)
            require(results["reattach"] == "sameRuntime", "cannot reattach " + str(results))
            with Client(paths[0]) as client:
                client.initialize()
                results["stoppedByReattachedClient"] = dispatch(owner, client, target)
            require(results["stoppedByReattachedClient"].get("confirmed"), "interrupt failed")
        return results
    finally:
        for server in processes:
            if server.poll() is None:
                server.terminate()
            server.wait(timeout=5)


if __name__ == "__main__":
    if sys.argv[1:] != ["--child"]:
        sys.exit(run(__file__))
    print(json.dumps(experiment(), indent=2))
