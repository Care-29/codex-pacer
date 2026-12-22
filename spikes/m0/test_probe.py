import json
import sqlite3
import unittest
from contextlib import closing
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import probe


class M0Tests(unittest.TestCase):
    def test_absent_desktop_prevents_start(self):
        with patch.object(probe, "desktop", return_value=None), patch.object(probe, "Sidecar") as sidecar:
            self.assertEqual(probe.probe()["mode"], "no_unique_desktop")
            sidecar.assert_not_called()

    def test_rpc_refuses_writes(self):
        for method in ("turn/interrupt", "thread/start", "thread/queue/add", "turn/start"):
            with self.assertRaises(ValueError):
                probe.Sidecar().read(method, {})

    def test_logged_out(self):
        with patch.object(probe, "desktop", return_value=(1, "test")), patch.object(probe, "Sidecar") as cls:
            rpc = cls.return_value.__enter__.return_value
            rpc.read.return_value = {"account": None}
            self.assertEqual(probe.probe()["mode"], "unbound")
            rpc.read.assert_called_once_with("account/read", {"refreshToken": False})

    def test_switch_discards_snapshot(self):
        first = {"account": {"type": "chatgpt"}, "userId": "fixture-user"}
        for user, account in [("other", "a"), ("fixture-user", "b")]:
            with patch.object(probe, "desktop", return_value=(1, "test")), \
                    patch.object(probe, "Sidecar") as cls, patch.dict(probe.os.environ, {"CODEX_THREAD_ID": ""}):
                rpc = cls.return_value.__enter__.return_value
                rpc.read.side_effect = [first, {"accountId": "a"}, {"userId": user}, {"accountId": account}]
                self.assertEqual(probe.probe(), {"mode": "binding_changed"})

    def test_window_order_and_missing_fields(self):
        result = {"rateLimitsByLimitId": {"codex": {
            "primary": {"windowDurationMins": 10080, "usedPercent": 34, "resetsAt": 1800000000},
            "secondary": {"windowDurationMins": 300, "resetsAt": 1800000000000}}}}
        self.assertEqual(probe.windows(result), {
            10080: {"remaining": 66, "reset": 1800000000}, 300: {"remaining": None, "reset": None}})
        self.assertEqual(probe.windows({"rateLimitsByLimitId": {"other": result}}), {})
        self.assertEqual(probe.windows({"rateLimits": {"primary": {"windowDurationMins": 60}}}), {})

    def test_detached_history_never_proves_idle(self):
        for latest in ("completed", "interrupted", "failed", None):
            self.assertEqual(probe.busy_hint("notLoaded", latest), "unknown")
        self.assertEqual(probe.busy_hint("notLoaded", "inProgress"), "busy")

    def test_local_index_and_redaction(self):
        with TemporaryDirectory() as tmp:
            home = Path(tmp)
            self.assertEqual(probe.index_signals("t", "u", "a", home), {"unavailable": True})
            self.assertEqual(list(home.iterdir()), [])
            with closing(sqlite3.connect(home / "state_5.sqlite")) as db:
                db.executescript("""
                    CREATE TABLE threads(id, creator_user_id, creator_account_id, originator);
                    INSERT INTO threads VALUES ('t','fixture-user','a','Codex Desktop');
                """)
            with closing(sqlite3.connect(home / "thread_history_1.sqlite")) as db:
                db.executescript("""
                    CREATE TABLE thread_turns(thread_id, status, completed_at, rollout_ordinal);
                    INSERT INTO thread_turns VALUES ('t','completed',5,1), ('t','inProgress',NULL,2);
                """)
            self.assertEqual(probe.index_signals("t", "fixture-user", "b", home), {"creatorMatches": False})
            signals = probe.index_signals("t", "fixture-user", "a", home)
            self.assertTrue(signals["creatorMatches"] and signals["unfinished"])
            self.assertEqual(signals["lastStatus"], "inProgress")
            self.assertNotIn("fixture-user", json.dumps(signals))

    def test_unknown_target_prevents_detail_reads(self):
        with patch.object(probe, "Sidecar") as rpc:
            rpc.read.return_value = {"data": [{"id": "wrong"}]}
            self.assertEqual(probe.inspect_thread(rpc, "expected", "u", "a"), {"visible": False})
            self.assertEqual(rpc.read.call_count, 1)
            self.assertTrue(rpc.read.call_args.args[1]["currentAccountOnly"])


if __name__ == "__main__":
    unittest.main()
