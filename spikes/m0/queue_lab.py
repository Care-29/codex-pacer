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
               "thread/queue/list", "thread/read", "thread/turns/list", "thread/items/list",
               "turn/interrupt", "thread/queue/start"}

    def initialize(self):
        super().initialize()
        account = self.read("account/read", {"refreshToken": False})
        if "account" not in account or account["account"] is not None:
            raise RuntimeError("requires signed-out test environment")

    def queue(self, target):
        return self.read("thread/queue/list", {"threadId": target, "limit": 10})["data"]

    def latest(self, target):
        turns = self.read("thread/turns/list", {"threadId": target,
                          "itemsView": "notLoaded", "limit": 1}).get("data", [])
        return turns[0] if turns else {}


def interrupt_comparison(owner, observer, target, turn):
    """Only for this lab's disposable thread, never a user-selected ID."""
    result = {}
    for role, rpc in (("otherProcess", observer), ("owner", owner)):
        current = owner.latest(target)
        if current.get("id") != turn or current.get("status") != "inProgress":
            break
        rpc.read("turn/interrupt", {"threadId": target, "turnId": turn})
        end = time.monotonic() + 0.5
        while time.monotonic() < end:
            current = owner.latest(target)
            if current.get("id") != turn or current.get("status") != "inProgress":
                break
            time.sleep(0.05)
        result[role] = {"rpcError": rpc.errors.get("turn/interrupt"),
                        "sameTurn": current.get("id") == turn,
                        "ownerStatus": current.get("status")}
    return result


def timed_dispatch(deadline, check, submit, clock=time.monotonic, sleep=time.sleep):
    """Wait for the deadline and recheck the target immediately before one attempt."""
    while (left := deadline - clock()) > 0:
        sleep(left)
    if not check():
        return {"skipped": "preconditionChanged"}
    delay = round((clock() - deadline) * 1000)
    return {"afterDueMs": delay, "response": submit()}


def loaded_idle(owner, observer, target, last_id):
    """Test an already materialized, idle target from a separate process."""
    def still_idle():
        row = owner.read("thread/read", {"threadId": target, "includeTurns": False})["thread"]
        return (row["id"] == target and row["status"]["type"] == "idle"
                and owner.latest(target).get("id") == last_id and not owner.queue(target))

    client_id = str(uuid4())
    params = {"threadId": target, "clientUserMessageId": client_id,
              "input": [{"type": "text", "text": "Synthetic timer check"}]}
    sample = timed_dispatch(time.monotonic() + 0.25, still_idle,
                            lambda: observer.read("thread/queue/add", params))
    if "skipped" in sample:
        return sample
    receipt = sample.pop("response").get("queuedSubmission", {})
    sample["receipt"] = bool(receipt.get("id")) and receipt.get("clientUserMessageId") == client_id
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        latest = owner.latest(target)
        if latest.get("id") and latest["id"] != last_id:
            items = owner.read("thread/items/list", {"threadId": target,
                               "turnId": latest["id"]}).get("data", [])
            if any(entry["item"].get("clientId") == client_id for entry in items):
                sample["ownerStarted"] = True
                break
        time.sleep(0.1)
    sample.setdefault("ownerStarted", False)
    sample["pending"] = any(r["clientUserMessageId"] == client_id for r in owner.queue(target))
    if sample["pending"] and sample["receipt"] and not sample["ownerStarted"]:
        # Never submit again. Compare the two processes on the same queued receipt.
        request = {"threadId": target, "queuedSubmissionId": receipt["id"]}
        turn = observer.read("thread/queue/start", request).get("turn", {})
        sample["detachedStartError"] = observer.errors.get("thread/queue/start")
        starter = observer
        if not turn and sample["detachedStartError"] is not None:
            pending = owner.queue(target)
            if len(pending) != 1 or pending[0]["id"] != receipt["id"]:
                return sample
            starter = owner
            turn = owner.read("thread/queue/start", request).get("turn", {})
            sample["ownerStartError"] = owner.errors.get("thread/queue/start")
        if turn.get("id"):
            sample["startedBy"] = "owner" if starter is owner else "otherProcess"
            end = time.monotonic() + 2
            while time.monotonic() < end:
                entries = starter.read("thread/items/list", {"threadId": target,
                                       "turnId": turn["id"]}).get("data", [])
                sample["explicitStartMatched"] = any(
                    e["item"].get("clientId") == client_id for e in entries)
                if sample["explicitStartMatched"]:
                    break
                time.sleep(0.1)
    return sample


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
                if result["turnHasClientId"] and result["turnStatus"] == "inProgress":
                    result["interrupt"] = interrupt_comparison(a, b, target, turns[0]["id"])
                    if result["interrupt"].get("owner", {}).get("ownerStatus") == "interrupted":
                        result["loadedIdle"] = loaded_idle(a, b, target, turns[0]["id"])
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
        ids = {**added[0], "threadId": target} if added else {}
        result["cliPrintedIds"] = [key for key in ("id", "clientUserMessageId", "threadId")
                                   if ids.get(key) and ids[key].encode() in cli.stdout + cli.stderr]
    with Lab() as c:
        c.initialize()
        result["receiptSurvivedRestart"] = any(r["id"] == response["id"] for r in c.queue(target))
    return result


def run(script=__file__):
    cli = shutil.which("codex")
    if not cli:
        raise FileNotFoundError
    # Run as a separate script only. Neither real auth nor user config is inherited.
    # Keep the Unix socket path under macOS's sockaddr_un length limit.
    with TemporaryDirectory(prefix="pacer-queue-", dir="/private/tmp" if sys.platform == "darwin" else None) as root:
        work = Path(root) / "empty"
        work.mkdir()
        home = Path(root) / "test-codex"
        home.mkdir()
        (home / "config.toml").write_text('cli_auth_credentials_store = "file"\nopenai_base_url = "http://127.0.0.1:1/v1"\n')
        env = {"PATH": str(Path(cli).parent) + ":/usr/bin:/bin", "HOME": root,
               "CODEX_HOME": str(home), "TMPDIR": root, "LANG": "en_US.UTF-8"}
        proc = subprocess.run([sys.executable, "-B", str(Path(script).resolve()), "--child"],
                              cwd=work, env=env, timeout=90)
        return proc.returncode


def check_child():
    root = Path(os.environ["HOME"])
    if (not root.name.startswith("pacer-queue-") or Path.cwd() != (root / "empty").resolve()
            or Path(os.environ["CODEX_HOME"]) != root / "test-codex"):
        sys.exit("Run queue_lab.py without arguments")


if __name__ == "__main__":
    if sys.argv[1:] != ["--child"]:
        sys.exit(run())
    check_child()
    print(json.dumps(experiment(), indent=2))
