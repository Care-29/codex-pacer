import unittest
from unittest.mock import Mock

from queue_lab import interrupt_comparison, timed_dispatch


class DispatchTests(unittest.TestCase):
    def test_rechecks_after_early_wakeup(self):
        now = [0]
        events = []

        def wait(seconds):
            now[0] += min(1, seconds)

        def ready():
            events.append(("check", now[0]))
            return True

        result = timed_dispatch(2, ready, lambda: events.append(("send", now[0])),
                                lambda: now[0], wait)
        self.assertEqual(events, [("check", 2), ("send", 2)])
        self.assertEqual(result["afterDueMs"], 0)

    def test_target_changed_at_deadline(self):
        send = Mock()
        result = timed_dispatch(1, lambda: False, send, lambda: 2)
        self.assertEqual(result["skipped"], "preconditionChanged")
        send.assert_not_called()

    def test_lost_reply_does_not_retry(self):
        send = Mock(side_effect=TimeoutError)
        with self.assertRaises(TimeoutError):
            timed_dispatch(1, lambda: True, send, lambda: 2)
        send.assert_called_once()

    def test_interrupt_rejects_newer_turn(self):
        owner, observer = Mock(), Mock()
        owner.latest.return_value = {"id": "other", "status": "inProgress"}
        self.assertEqual(interrupt_comparison(owner, observer, "target", "old"), {})
        owner.read.assert_not_called()
        observer.read.assert_not_called()

    def test_request_success_requires_target_confirmation(self):
        owner, observer = Mock(), Mock()
        observer.errors = {}
        owner.latest.side_effect = [
            {"id": "one", "status": "inProgress"},
            {"id": "two", "status": "interrupted"},
            {"id": "two", "status": "interrupted"},
        ]
        result = interrupt_comparison(owner, observer, "target", "one")
        self.assertFalse(result["otherProcess"]["sameTurn"])
        observer.read.assert_called_once_with("turn/interrupt", {"threadId": "target", "turnId": "one"})
        owner.read.assert_not_called()


if __name__ == "__main__":
    unittest.main()
