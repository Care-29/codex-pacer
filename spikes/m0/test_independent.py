import unittest
from unittest.mock import Mock

from independent import observe, schedule_one, settled


class IndependentTests(unittest.TestCase):
    def setUp(self):
        self.base = ["before"]
        self.index = [("before", "completed", True)]
        self.turns = [("before", "completed")]
        self.page = {"data": [{"id": "submission", "clientUserMessageId": "client"}]}
        self.items = [{"type": "userMessage", "clientId": "client"}]

    def sample(self):
        return observe(self.base, self.index, self.turns, self.page,
                       "submission", "client", self.items)

    def append(self, state="completed"):
        self.page = {"data": []}
        self.index.insert(0, ("after", state, state != "inProgress"))
        self.turns.insert(0, ("after", state))

    def test_pending_running_completed(self):
        self.assertEqual(self.sample(), "pending")
        self.append("inProgress")
        self.assertEqual(self.sample(), "running")
        self.index[0] = ("after", "completed", True)
        self.assertEqual(self.sample(), "unknown")
        self.turns[0] = ("after", "completed")
        self.assertEqual(self.sample(), "completed")

    def test_reused_client_or_missing_page(self):
        self.page["data"][0]["id"] = "replay"
        self.assertEqual(self.sample(), "unknown")
        self.page = {}
        self.assertEqual(self.sample(), "unknown")

    def test_stale_service_and_missing_end(self):
        self.append("inProgress")
        self.turns[0] = ("after", "interrupted")
        self.assertEqual(self.sample(), "unknown")
        self.turns[0] = ("after", "completed")
        self.index[0] = ("after", "completed", False)
        self.assertEqual(self.sample(), "unknown")

    def test_running_index_and_interrupted_rpc_reconcile_without_replay(self):
        self.append("inProgress")
        self.turns[0] = ("after", "interrupted")
        self.assertEqual(self.sample(), "unknown")
        self.index[0] = ("after", "completed", 1)
        self.turns[0] = ("after", "completed")
        self.assertEqual(self.sample(), "completed")
        self.index[0] = ("after", "completed", "false")
        self.assertEqual(self.sample(), "unknown")

    def test_same_text_requires_new_client_id_and_turn(self):
        self.append()
        self.items[0]["text"] = "same synthetic input"
        self.assertEqual(self.sample(), "completed")
        self.assertEqual(observe(self.base, self.index, self.turns, self.page,
                                 "second", "second-client", self.items), "unknown")
        self.items[0]["clientId"] = "second-client"
        self.assertEqual(observe(["after", "before"], self.index, self.turns, self.page,
                                 "second", "second-client", self.items), "unknown")

    def test_wrong_turn_or_unrelated_user(self):
        self.append()
        self.turns[0] = ("other", "completed")
        self.assertEqual(self.sample(), "unknown")
        self.turns[0] = ("after", "completed")
        self.items[0]["clientId"] = "other"
        self.assertEqual(self.sample(), "unknown")

    def test_no_false_completion_on_empty_queue(self):
        self.page = {"data": []}
        self.assertEqual(self.sample(), "unknown")
        self.append()
        self.append()
        self.assertEqual(self.sample(), "unknown")

    def test_incomplete_and_paginated(self):
        self.append()
        self.page["nextCursor"] = "more"
        self.assertEqual(self.sample(), "unknown")
        self.page = {"data": []}
        self.turns = None
        self.assertEqual(self.sample(), "unknown")
        self.assertFalse(settled([], [], []))

    def test_terminal_failure_is_not_success(self):
        self.append("failed")
        self.assertEqual(self.sample(), "failed")
        self.assertFalse(settled(["after", "before"], self.index, self.turns))

    def test_changed_after_claim(self):
        send = Mock()
        result = schedule_one(0, Mock(side_effect=[True, False]), lambda: True, send)
        self.assertIn("skipped", result)
        send.assert_not_called()

    def test_crash_or_lost_receipt_never_replays(self):
        claim = Mock(side_effect=[True, False])
        submit = Mock(side_effect=TimeoutError)
        with self.assertRaises(TimeoutError):
            schedule_one(0, lambda: True, claim, submit)
        schedule_one(0, lambda: True, claim, submit)
        submit.assert_called_once()

    def test_three_serial_deadlines_and_exclusive_attempts(self):
        now = [0]
        sent = []
        for delay in (3, 5, 7):
            def sleep(seconds):
                now[0] += min(seconds, 1)
            schedule_one(now[0] + delay, lambda: True, lambda: True,
                         lambda: sent.append(now[0]), clock=lambda: now[0], sleep=sleep)
        self.assertEqual(sent, [3, 8, 15])
