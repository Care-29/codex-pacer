import unittest
from unittest.mock import Mock, patch

import shared_lab as shared


class SharedRuntimeTests(unittest.TestCase):
    def test_empty_or_unrelated_turn_is_not_interrupted(self):
        row = {"id": "a", "status": "interrupted"}
        self.assertTrue(shared.same_turn(row, "a", "interrupted"))
        self.assertFalse(shared.same_turn(row, "b", "interrupted"))
        self.assertFalse(shared.same_turn(row, "a", "inProgress"))
        self.assertFalse(shared.same_turn({}, None, None))

    def test_start_only_our_single_pending_receipt(self):
        row = {"id": "q", "clientUserMessageId": "client"}
        previous = {"id": "prior", "status": "completed"}
        self.assertTrue(shared.can_start_receipt([row], "q", "client", previous, "prior"))
        for queue in ([], [row, row], [dict(row, id="different")],
                      [dict(row, clientUserMessageId="other")]):
            self.assertFalse(shared.can_start_receipt(queue, "q", "client", previous, "prior"))

    def test_turn_changed_or_running_blocks_queue_start(self):
        queue = [{"id": "q", "clientUserMessageId": "client"}]
        for turn in ({"id": "prior", "status": "inProgress"},
                     {"id": "new", "status": "completed"}, {}):
            self.assertFalse(shared.can_start_receipt(queue, "q", "client", turn, "prior"))

    @patch.object(shared, "timed_dispatch", side_effect=lambda _, check, submit:
                  {"response": submit()} if check() else {})
    def test_busy_target_no_write(self, _):
        sender, viewer = Mock(), Mock()
        viewer.idle.return_value = False
        with self.assertRaisesRegex(RuntimeError, "not idle"):
            shared.dispatch(sender, viewer, "test")
        sender.read.assert_not_called()
        viewer.read.assert_not_called()

    @patch.object(shared, "until", return_value=False)
    @patch.object(shared, "timed_dispatch", side_effect=lambda _, check, submit: {"response": submit()})
    def test_unconfirmed_start_no_retry_or_interrupt(self, *_):
        sender, viewer = Mock(), Mock()
        sender.read.return_value = {"turn": {"id": "attempt"}}
        result = shared.dispatch(sender, viewer, "test")
        self.assertFalse(result["autoStarted"])
        self.assertEqual(sender.read.call_count, 1)
        viewer.read.assert_not_called()

    @patch.object(shared, "timed_dispatch", side_effect=lambda _, check, submit: {"response": submit()})
    def test_newer_turn_after_confirmation_prevents_interrupt(self, _):
        sender, viewer = Mock(), Mock()
        sender.read.return_value = {"turn": {"id": "ours"}}
        viewer.latest.side_effect = [{"id": "prior"}, {"id": "ours", "status": "inProgress"},
                                     {"id": "another", "status": "inProgress"}]
        viewer.has_message.return_value = True
        with self.assertRaisesRegex(RuntimeError, "different turn"):
            shared.dispatch(sender, viewer, "test")
        viewer.read.assert_not_called()


if __name__ == "__main__":
    unittest.main()
