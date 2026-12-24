"""Independent M0 queue observations. No GUI state or desktop host RPCs."""
from idle_observation import pending
from queue_lab import timed_dispatch


def settled(baseline, index, turns):
    """Check complete newest-first history. This does not prove GUI idleness.

    Index rows are (turn ID, status, has completion timestamp). RPC rows
    contain (turn ID, status). Both reads must be scoped to the same target.
    """
    return (isinstance(baseline, (list, tuple)) and bool(baseline)
            and all(isinstance(t, str) and t for t in baseline)
            and len(set(baseline)) == len(baseline)
            and index == [(t, "completed", True) for t in baseline]
            and turns == [(t, "completed") for t in baseline])


def observe(baseline, index, turns, page, receipt, client, items):
    """Match one submission to exactly one additional completed turn.

    Never infer a start from a disappearing queue or a detached runtime's
    notLoaded state. Inconsistent reads may be sampled again without a write.
    """
    if (not isinstance(page, dict) or page.get("nextCursor") is not None
            or not isinstance(index, list) or not isinstance(turns, list)
            or not isinstance(baseline, (tuple, list)) or not baseline
            or not receipt or not client):
        return "unknown"
    if settled(baseline, index, turns) and pending(page, receipt, client):
        return "pending"
    if (page.get("data") != [] or not index or not isinstance(index[0], (tuple, list))
            or len(index[0]) != 3 or len(index) != len(baseline) + 1
            or not settled(baseline, index[1:], turns[1:]) or not turns):
        return "unknown"
    turn, status, ended = index[0]
    if (not isinstance(turn, str) or not turn or turn in baseline
            or not isinstance(ended, int) or ended not in (0, 1)
            or not isinstance(items, list)
            or not all(isinstance(i, dict) for i in items)):
        return "unknown"
    messages = [i.get("clientId") for i in items if i.get("type") == "userMessage"]
    if messages != [client] or turns[0] != (turn, status):
        return "unknown"
    if status == "inProgress" and not ended:
        return "running"
    if status in ("completed", "interrupted", "failed") and ended:
        return status
    return "unknown"


def schedule_one(deadline, ready, claim, submit, **timing):
    """The caller supplies a durable, exclusive claim per attempt.

    Never release the claim, even on a missing reply. A failed final check
    also leaves it in place for inspection. There is no retry loop.
    """
    def prepare():
        return ready() and claim() and ready()

    return timed_dispatch(deadline, prepare, submit, **timing)
