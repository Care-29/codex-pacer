"""Contract tests for Pacer's SQLite storage slice, using only synthetic fixtures."""
import sqlite3
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
from threading import Barrier

SQL = Path(__file__).resolve().parents[2] / "src-tauri" / "sql"
SCHEMA = (SQL / "0001_tasks.sql").read_text()
CLAIM = (SQL / "claim_attempt.sql").read_text()
RECOVER = (SQL / "recover_attempts.sql").read_text()


class TaskStoreTests(unittest.TestCase):
    def connect(self):
        db = sqlite3.connect(self.path, isolation_level=None)
        db.execute("PRAGMA foreign_keys = ON")
        self.assertEqual(db.execute("PRAGMA foreign_keys").fetchone(), (1,))
        return db

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "fixture.sqlite"
        self.db = self.connect()
        self.addCleanup(self.db.close)
        self.db.executescript(SCHEMA)
        self.assertEqual(self.db.execute("PRAGMA user_version").fetchone(), (1,))

    def task(self, account="A", task="t1", target="room"):
        self.db.execute("INSERT INTO tasks(account_key,task_id,target_id,body) VALUES(?,?,?,?)",
                        (account, task, target, "synthetic text"))

    def claim(self, account="A", task="t1", target="room", version=1, attempt="a1", db=None):
        connection = db or self.db
        connection.execute(CLAIM, dict(account_key=account, task_id=task,
                                                    target_id=target, expected_version=version,
                                                    attempt_id=attempt))
        # CPython 3.9 reports -1 rowcount for DML with leading SQL comments.
        return connection.execute('SELECT changes()').fetchone()[0]

    def recovery(self, account, db=None):
        return (db or self.db).execute(RECOVER, {"account_key": account}).fetchall()

    def test_identical_ids_in_different_accounts_are_independent(self):
        self.task()
        self.task(account="B")
        self.assertEqual(self.claim(), 1)
        self.assertEqual(self.recovery("B"), [])
        self.assertEqual(self.claim(account="B", attempt="a2"), 1)
        self.assertEqual(self.recovery("A"), [("t1", "room", 1, "a1")])
        self.assertEqual(self.recovery("B"), [("t1", "room", 1, "a2")])

    def test_stale_version_wrong_account_and_wrong_target_never_claim(self):
        self.task()
        self.db.execute("UPDATE tasks SET version=2, body='edited' WHERE account_key='A'")
        self.assertEqual(self.claim(), 0)
        self.assertEqual(self.claim(account="B", version=2), 0)
        self.assertEqual(self.claim(target="other", version=2), 0)
        self.assertEqual(self.recovery("A"), [])
        self.assertEqual(self.claim(version=2), 1)

    def test_one_open_attempt_per_target_across_connections(self):
        self.task()
        self.task(task="t2")
        self.task(task="t3", target="elsewhere")
        start = Barrier(2)

        def compete(task):
            with closing(self.connect()) as connection:
                start.wait(timeout=5)
                return self.claim(task=task, attempt="attempt-" + task, db=connection)

        with ThreadPoolExecutor(max_workers=2) as pool:
            self.assertEqual(sorted(pool.map(compete, ("t1", "t2"))), [0, 1])
        self.assertEqual(len(self.recovery("A")), 1)
        self.assertEqual(self.claim(task="t3", target="elsewhere", attempt="a3"), 1)

    def test_restart_without_receipt_returns_only_existing_claim(self):
        self.task()
        self.assertEqual(self.claim(), 1)
        self.db.close()
        with closing(self.connect()) as reopened:
            expected = [("t1", "room", 1, "a1")]
            self.assertEqual(self.recovery("A", reopened), expected)
            for attempt in ("a1", "new-id"):
                self.assertEqual(self.claim(attempt=attempt, db=reopened), 0)
            self.assertEqual(self.recovery("A", reopened), expected)

    def test_uncommitted_claim_does_not_survive_process_loss(self):
        self.task()
        self.db.execute("BEGIN IMMEDIATE")
        self.assertEqual(self.claim(), 1)
        self.db.close()  # No commit: no authorization to dispatch.
        with closing(self.connect()) as reopened:
            self.assertEqual(self.recovery("A", reopened), [])
            self.assertEqual(self.claim(attempt="after-rollback", db=reopened), 1)

    def test_claimed_task_cannot_be_edited_retargeted_or_deleted(self):
        self.task()
        self.assertEqual(self.claim(), 1)
        for statement in (
                "UPDATE tasks SET body='changed'",
                "UPDATE tasks SET body='changed', version=2",
                "UPDATE tasks SET target_id='other', version=2",
                "UPDATE tasks SET account_key='B', version=2",
                "DELETE FROM tasks"):
            with self.subTest(statement=statement), self.assertRaises(sqlite3.IntegrityError):
                self.db.execute(statement)
        self.assertEqual(self.recovery("A"), [("t1", "room", 1, "a1")])

    def test_foreign_key_rejects_cross_account_claim(self):
        self.task()
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO open_attempts VALUES ('B','t1','room',1,'a1')")
        self.assertEqual(self.recovery("B"), [])

    def test_reused_attempt_id_on_another_task_is_not_success(self):
        self.task()
        self.task(task="t2", target="other")
        self.assertEqual(self.claim(), 1)
        with self.assertRaises(sqlite3.IntegrityError):
            self.claim(task="t2", target="other")
        self.assertEqual(self.recovery("A"), [("t1", "room", 1, "a1")])


if __name__ == "__main__":
    unittest.main()
