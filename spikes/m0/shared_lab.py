"""Two clients of a private test server. Only synthetic, signed-out threads."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from uuid import uuid4

from queue_lab import Lab, check_child, run, timed_dispatch


class Client(Lab):
    methods = Lab.methods | {"server/diagnostics", "thread/resume", "turn/start"}

    def __init__(self, path=None):
        super().__init__()
        self.path = path

    def __enter__(self):
        if self.path is None:
            return super().__enter__()
        from websockets.sync.client import unix_connect
        self.ws = unix_connect(str(self.path), open_timeout=3, close_timeout=1,
                               compression=None, max_size=8 * 1024 * 1024)
        return self

    def __exit__(self, *args):
        if self.path is None:
            return super().__exit__(*args)
        self.ws.close()

    def send(self, obj):
        if self.path is None:
            return super().send(obj)
        self.ws.send(json.dumps(obj))

    def read(self, method, params):
        if self.path is None:
            return super().read(method, params)
        if method not in self.methods:
            raise ValueError("unsupported method")
        self.sequence += 1
        self.send({"id": self.sequence, "method": method, "params": params})
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            response = json.loads(self.ws.recv(timeout=max(0, deadline - time.monotonic())))
            if "method" in response or response.get("id") != self.sequence:
                continue
            if "error" in response:
                self.errors[method] = response["error"]["code"]
                return {}
            return response["result"]
        raise TimeoutError

    def pid(self):
        return self.read("server/diagnostics", {})["process"]["id"]

    def metadata(self, target):
        return self.read("thread/read", {"threadId": target, "includeTurns": False})["thread"]

    def idle(self, target):
        row = self.metadata(target)
        return (row["id"] == target and row["cwd"] == os.getcwd()
                and row["status"]["type"] == "idle" and not self.queue(target))

    def has_message(self, target, turn, client_id):
        data = self.read("thread/items/list", {"threadId": target, "turnId": turn})["data"]
        return any(r["item"].get("type") == "userMessage" and
                   r["item"].get("clientId") == client_id for r in data)


def until(check, timeout=3):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if check():
            return True
        time.sleep(0.05)
    return False


def require(ok, label):
    if not ok:
        raise RuntimeError(label)


def same_turn(row, expected, status):
    return bool(expected) and row.get("id") == expected and row.get("status") == status


def can_start_receipt(queue, receipt, client, latest, previous):
    """The client key alone is not unique. Require exactly our pending submission."""
    return (bool(client and receipt and previous) and len(queue) == 1
            and queue[0].get("id") == receipt and queue[0].get("clientUserMessageId") == client
            and latest.get("id") == previous and latest.get("status") in ("completed", "interrupted"))


def resume_params(target):
    return {"threadId": target, "excludeTurns": True, "approvalPolicy": "never",
            "sandbox": "read-only"}


def dispatch(sender, watcher, target, *, enqueue=False):
    cid = str(uuid4())
    params = {"threadId": target, "clientUserMessageId": cid,
              "input": [{"type": "text", "text": "Synthetic runtime test"}]}
    previous = watcher.latest(target).get("id")
    method = "thread/queue/add" if enqueue else "turn/start"
    attempt = timed_dispatch(time.monotonic() + 0.25,
                             lambda: sender.idle(target) and watcher.idle(target),
                             lambda: sender.read(method, params))
    require("response" in attempt, "not idle at deadline")
    response = attempt.pop("response")
    if enqueue:
        receipt = response.get("queuedSubmission", {})
        require(receipt.get("id") and receipt.get("clientUserMessageId") == cid, "no receipt")
        attempt["receipt"] = True
    else:
        require(response.get("turn", {}).get("id"), "turn/start failed")

    observed = None

    def started():
        nonlocal observed
        turn = watcher.latest(target)
        tid = turn.get("id")
        expected = response.get("turn", {}).get("id")
        if (tid and tid != previous and turn.get("status") == "inProgress"
                and (not expected or tid == expected) and watcher.has_message(target, tid, cid)):
            observed = tid
            return True
        return False

    attempt["autoStarted"] = until(started)
    if not attempt["autoStarted"]:
        if not enqueue:
            return attempt
        queue = watcher.queue(target)
        if not can_start_receipt(queue, receipt["id"], cid, watcher.latest(target), previous):
            return attempt
        response = sender.read("thread/queue/start", {"threadId": target,
                               "queuedSubmissionId": receipt["id"]})
        require(response.get("turn", {}).get("id"), "queue start unconfirmed")
        attempt["explicitStarted"] = until(started)
        if not attempt["explicitStarted"]:
            return attempt
    tid = observed
    require(same_turn(watcher.latest(target), tid, "inProgress") and
            same_turn(sender.latest(target), tid, "inProgress") and
            watcher.has_message(target, tid, cid), "different turn")
    watcher.read("turn/interrupt", {"threadId": target, "turnId": tid})
    attempt["interruptError"] = watcher.errors.get("turn/interrupt")
    attempt["confirmed"] = until(lambda: same_turn(sender.latest(target), tid, "interrupted")
                                  and same_turn(watcher.latest(target), tid, "interrupted"))
    return attempt


def experiment():
    check_child()
    path = Path(os.environ["HOME"]) / "runtime.sock"
    server = subprocess.Popen(["codex", "app-server", "--listen", "unix://" + str(path)],
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL)
    result = {}
    try:
        require(until(path.is_socket), "private socket unavailable")
        with Client(path) as owner, Client(path) as pacer:
            owner.initialize()
            pacer.initialize()
            require(owner.pid() == pacer.pid() == server.pid, "server identity")
            result["sharedProcess"] = True
            target = owner.read("thread/start", {"cwd": os.getcwd(), "ephemeral": False,
                                "approvalPolicy": "never", "sandbox": "read-only",
                                "historyMode": "paginated"})["thread"]["id"]
            result["crossClient"] = dispatch(owner, pacer, target)
            require(result["crossClient"].get("confirmed"), "cross-client interrupt")
            require(until(lambda: owner.idle(target)), "not idle")
            result["sharedDirect"] = dispatch(pacer, owner, target)
            require(result["sharedDirect"].get("confirmed"), "cross-client start")
            require(until(lambda: owner.idle(target)), "not idle")
            result["sharedQueue"] = dispatch(pacer, owner, target, enqueue=True)
            require(result["sharedQueue"].get("confirmed"), "shared queue")
            require(until(lambda: owner.idle(target)), "owner not idle")
            with Client() as separate:
                separate.initialize()
                result["detachedView"] = separate.metadata(target)["status"]["type"]
                separate.read("thread/resume", resume_params(target))
                result["concurrentResumeError"] = separate.errors.get("thread/resume")
                require(result["concurrentResumeError"] is not None, "unexpected concurrent writer")
                require(owner.idle(target), "owner changed")
    finally:
        # Only the test subprocess created above, after the turn checks.
        if server.poll() is None:
            server.terminate()
        server.wait(timeout=5)
    with Client() as recovered:
        recovered.initialize()
        require(recovered.metadata(target)["status"]["type"] == "notLoaded", "unexpected load")
        require(not recovered.queue(target), "pending input")
        row = recovered.read("thread/resume", resume_params(target))
        require(row["thread"]["id"] == target and row["cwd"] == os.getcwd(), "wrong thread")
        result["resumed"] = dispatch(recovered, recovered, target)
        require(result["resumed"].get("confirmed"), "resumed turn")
    return result


if __name__ == "__main__":
    if sys.argv[1:] != ["--child"]:
        sys.exit(run(__file__))
    print(json.dumps(experiment(), indent=2))
