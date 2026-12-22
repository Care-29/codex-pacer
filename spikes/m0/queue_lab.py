"""Exercise local queue storage in a disposable, signed-out CODEX_HOME. A loaded owner may consume a queued message."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from tempfile import TemporaryDirectory
from uuid import uuid4

from probe import Sidecar


class Lab(Sidecar):
    methods = {"initialize", "account/read", "thread/start", "thread/queue/add",
               "thread/queue/list", "thread/read", "thread/turns/list", "thread/items/list"}

    def initialize(self):
        super().initialize()
        account = self.read("account/read", {"refreshToken": False})
        if "account" not in account or account["account"] is not None:
            raise RuntimeError("requires signed-out test environment")

    def queue(self, target):
        return self.read("thread/queue/list", {"threadId": target, "limit": 10})["data"]


def experiment():
    result = {}
    message = 'Synthetic "quote"\n第二行'
    client_id = str(uuid4())
    with Lab() as a:
        a.initialize()
        created = a.read("thread/start", {"cwd": os.getcwd(), "ephemeral": False,
                         "approvalPolicy": "never", "sandbox": "read-only"})
        target = created["thread"]["id"]
        params = {"threadId": target, "input": [{"type": "text", "text": message}],
                  "clientUserMessageId": client_id}
        if a.queue(target):
            raise RuntimeError("expected empty queue")
        with Lab() as b:
            b.initialize()
            # Add from a detached process while a different owner has the thread loaded.
            response = b.read("thread/queue/add", params)
            result["unloadedAddError"] = b.errors.get("thread/queue/add")
            if not response:
                # Materialize a new, never-used thread via its owning server.
                response = a.read("thread/queue/add", params)
            submission = response["queuedSubmission"]
            result["echoedClientId"] = submission["clientUserMessageId"] == client_id
            result["assignedSubmissionId"] = bool(submission["id"])
            time.sleep(1)
            rows = a.queue(target)
            result["ownerSeesReceipt"] = any(r["id"] == submission["id"] for r in rows)
            result["ownerStatus"] = a.read("thread/read", {
                "threadId": target, "includeTurns": False})["thread"]["status"]["type"]
            turns = a.read("thread/turns/list", {"threadId": target,
                           "itemsView": "notLoaded", "limit": 1}).get("data", [])
            result["turnStatus"] = turns[0]["status"] if turns else None
            if turns:
                items = a.read("thread/items/list", {"threadId": target,
                               "turnId": turns[0]["id"]}).get("data", [])
                result["turnHasClientId"] = any(it.get("item", {}).get("clientId") == client_id for it in items)
    # No owning runtime remains. Compare repeat submissions with the same client key.
    params["clientUserMessageId"] = str(uuid4())
    with Lab() as b, Lab() as c:
        b.initialize()
        c.initialize()
        before = len(b.queue(target))
        response = b.read("thread/queue/add", params)["queuedSubmission"]
        rows = c.queue(target)
        result["crossProcessReceipt"] = any(
            r["id"] == response["id"] and r["clientUserMessageId"] == params["clientUserMessageId"]
            and r["input"][0]["text"] == message for r in rows)
        b.read("thread/queue/add", params)
        result["sameClientIdReplay"] = {"addedTotal": len(c.queue(target)) - before,
                                        "error": b.errors.get("thread/queue/add")}
        known = {r["id"] for r in c.queue(target)}
        cli = subprocess.run(["codex", "queue", "--thread", target, "--message", message],
                             capture_output=True, timeout=15)
        result["cliExit"] = cli.returncode
        added = [r for r in c.queue(target) if r["id"] not in known]
        result["cliNewEntries"] = len(added)
        result["cliPrintedIds"] = [key for key in ("id", "clientUserMessageId", "threadId")
                                   if added and str(target if key == "threadId" else added[0].get(key))
                                   .encode() in cli.stdout + cli.stderr]
    with Lab() as c:
        c.initialize()
        result["receiptSurvivedRestart"] = any(r["id"] == response["id"] for r in c.queue(target))
    return result


def run():
    cli = shutil.which("codex")
    if not cli:
        raise FileNotFoundError
    # Run as a separate script only. Neither real auth nor user config is inherited.
    with TemporaryDirectory(prefix="pacer-queue-") as root:
        work = Path(root) / "empty"
        work.mkdir()
        home = Path(root) / "test-codex"
        home.mkdir()
        (home / "config.toml").write_text('cli_auth_credentials_store = "file"\nopenai_base_url = "http://127.0.0.1:1/v1"\n')
        env = {"PATH": str(Path(cli).parent) + ":/usr/bin:/bin", "HOME": root,
               "CODEX_HOME": str(home), "TMPDIR": root, "LANG": "en_US.UTF-8"}
        proc = subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()), "--child"],
                              cwd=work, env=env, timeout=90)
        return proc.returncode


if __name__ == "__main__":
    if sys.argv[1:] != ["--child"]:
        sys.exit(run())
    root = Path(os.environ["HOME"])
    if (not root.name.startswith("pacer-queue-") or Path.cwd() != (root / "empty").resolve()
            or Path(os.environ["CODEX_HOME"]) != root / "test-codex"):
        sys.exit("Run queue_lab.py without arguments")
    print(json.dumps(experiment(), indent=2))
