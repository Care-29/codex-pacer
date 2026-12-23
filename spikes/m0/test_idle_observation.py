import unittest

from idle_observation import classify


class IdleObservationTests(unittest.TestCase):
    def setUp(self):
        self.host = {"id": "target", "status": {"type": "idle"}}
        self.turns = [{"id": "before", "status": "completed"}]
        self.page = {"data": [{"id": "submission", "clientUserMessageId": "client"}]}

    def sample(self):
        return classify("target", ["before"], "submission", "client",
                        self.host, self.turns, self.page)

    def new_turn(self):
        self.page["data"] = []
        self.turns.insert(0, {"id": "after", "status": "completed",
                              "items": [{"type": "userMessage", "clientId": "client"}]})

    def test_same_receipt_idle(self):
        self.assertEqual(self.sample(), "pending")
        self.host["status"]["type"] = "notLoaded"
        self.assertEqual(self.sample(), "unknown")

    def test_queue_disappears_without_a_turn(self):
        self.page["data"] = []
        self.assertEqual(self.sample(), "unknown")

    def test_skipped_running_sample_is_not_required(self):
        self.assertEqual(self.sample(), "pending")
        self.new_turn()
        self.assertEqual(self.sample(), "completed")

    def test_mixed_snapshots_cannot_prove_execution(self):
        previous = self.page["data"]
        self.new_turn()
        self.page["data"] = previous
        self.assertEqual(self.sample(), "unknown")
        self.page["data"] = []
        self.host["status"]["type"] = "active"
        self.assertEqual(self.sample(), "unknown")
        self.turns[0]["status"] = "inProgress"
        del self.turns[0]["items"][0]["clientId"]
        self.assertEqual(self.sample(), "unknown")

    def test_missing_target_state_or_receipt(self):
        self.assertEqual(classify("target", ["before"], "", "client",
                                  self.host, self.turns, self.page), "unknown")
        self.host["status"] = "idle"
        self.assertEqual(self.sample(), "unknown")
        self.host = None
        self.assertEqual(self.sample(), "unknown")

    def test_pagination_duplicates_and_same_client_replay(self):
        self.page["nextCursor"] = "more"
        self.assertEqual(self.sample(), "unknown")
        self.page["nextCursor"] = None
        self.page["data"] *= 2
        self.assertEqual(self.sample(), "unknown")
        self.page["data"].pop()
        self.page["data"][0]["id"] = "replay"
        self.assertEqual(self.sample(), "unknown")

    def test_matching_running_and_terminal_samples(self):
        self.new_turn()
        self.host["status"]["type"] = "active"
        self.turns[0]["status"] = "inProgress"
        self.assertEqual(self.sample(), "started")
        self.host["status"]["type"] = "idle"
        for status in ("completed", "interrupted", "failed"):
            self.turns[0]["status"] = status
            self.assertEqual(self.sample(), status)

    def test_wrong_message_or_multiple_users(self):
        self.new_turn()
        items = self.turns[0]["items"]
        items.append({"type": "userMessage", "clientId": "another"})
        self.assertEqual(self.sample(), "unknown")
        items.pop(0)
        self.assertEqual(self.sample(), "unknown")
        items[0] = {"type": "agentMessage", "clientId": "client"}
        self.assertEqual(self.sample(), "unknown")

    def test_wrong_target_and_changed_history(self):
        self.new_turn()
        self.host["id"] = "different"
        self.assertEqual(self.sample(), "unknown")
        self.host["id"] = "target"
        self.turns.pop()
        self.assertEqual(self.sample(), "unknown")
