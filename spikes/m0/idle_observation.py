"""M0 evidence for one idle queue experiment. No RPCs, prompts or retries."""


def pending(page, receipt, client):
    """Require the whole queue to consist of the one identified submission."""
    if not receipt or not client or not isinstance(page, dict) or page.get("nextCursor") is not None:
        return False
    rows = page.get("data")
    return (isinstance(rows, list) and len(rows) == 1 and isinstance(rows[0], dict)
            and rows[0].get("id") == receipt and rows[0].get("clientUserMessageId") == client)


def classify(target, baseline, receipt, client, thread, turns, page):
    """Compare complete, newest-first host turns against an idle baseline.

    The caller checks account, runtime and project and reads the target's queue.
    The result describes one sample only. It never authorizes a write.
    """
    if (not target or not receipt or not client or not baseline
            or not isinstance(baseline, (list, tuple))
            or not all(isinstance(t, str) and t for t in baseline)
            or len(set(baseline)) != len(baseline)
            or not isinstance(thread, dict) or thread.get("id") != target
            or not isinstance(thread.get("status"), dict)
            or not isinstance(turns, list) or not all(isinstance(t, dict) for t in turns)
            or not isinstance(page, dict) or page.get("nextCursor") is not None):
        return "unknown"
    ids = [t.get("id") for t in turns]
    state = thread["status"].get("type")
    if ids == list(baseline):
        if (state == "idle" and all(t.get("status") == "completed" for t in turns)
                and pending(page, receipt, client)):
            return "pending"
        return "unknown"
    if (not ids or not isinstance(ids[0], str) or not ids[0]
            or ids[0] in baseline or ids[1:] != list(baseline)
            or page.get("data") != [] or any(t.get("status") != "completed" for t in turns[1:])):
        return "unknown"
    current = turns[0]
    items = current.get("items")
    if not isinstance(items, list) or not all(isinstance(i, dict) for i in items):
        return "unknown"
    messages = [i.get("clientId") for i in items if i.get("type") == "userMessage"]
    if messages != [client]:
        return "unknown"
    if state == "active" and current.get("status") == "inProgress":
        return "started"
    if state == "idle" and current.get("status") in ("completed", "interrupted", "failed"):
        return current["status"]
    return "unknown"
