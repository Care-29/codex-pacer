import io
import json
import sqlite3
import tempfile
import unittest
from contextlib import closing, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import windows_probe as probe


class WindowsProbeTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / ".codex"
        self.home.mkdir()
        with closing(sqlite3.connect(self.home / ".codex-global-state.sqlite")) as db:
            db.execute("CREATE TABLE settings(key,value)")
            db.executemany("INSERT INTO settings VALUES (?,?)", [
                ("client-session-checkpoint", json.dumps(dict(version=1, identity=dict(
                    userId="synthetic-user", isAuthenticated=True)))),
                ("new-task-execution-by-account-project", json.dumps({
                    json.dumps(["synthetic-account", "synthetic-user"]): {}}))])
            db.commit()
        with closing(sqlite3.connect(self.home / "state_5.sqlite")) as db:
            db.execute("""CREATE TABLE threads(id,cwd,creator_user_id,creator_account_id,
                       originator,archived,attached_thread_parent_id,source,thread_source)""")
            db.execute("""INSERT INTO threads VALUES ('fixture','project','synthetic-user',
                       'synthetic-account','Codex Desktop',0,NULL,'vscode',NULL)""")
            db.commit()
        self.host = dict(pid=1, version="1.2.3", cli="fixture")
        self.login = dict(account=dict(type="chatgpt"), userId="synthetic-user")
        self.limits = dict(accountId="synthetic-account", rateLimits={
            k: dict(windowDurationMins=n, usedPercent=10, resetsAt=2000000000)
            for k, n in (("primary", 300), ("secondary", 10080))})
        self.thread = dict(id="fixture", cwd="project", preview="sensitive fixture")
        self.calls = []

    def dispatch(self, method, params):
        self.calls.append((method, params))
        return {"initialize": dict(codexHome=str(self.home)),
                "account/read": self.login, "account/rateLimits/read": self.limits,
                "thread/list": dict(data=[self.thread]), "thread/queue/list": dict(data=[])}[method]

    def invoke(self, hosts=None):
        output = io.StringIO()
        with patch.object(probe.sys, "platform", "win32"), patch.object(Path, "home", return_value=self.root), \
             patch.object(probe.platform, "version", return_value="10"), \
             patch.dict(probe.os.environ, {}, clear=True), patch.object(probe, "desktop",
             side_effect=hosts, return_value=self.host), patch.object(probe, "Rpc") as rpc, redirect_stdout(output):
            rpc.return_value.call.side_effect = self.dispatch
            code = probe.main()
        result = json.loads(output.getvalue())
        self.assertEqual(code, int(not result["ok"]))
        for private in ("synthetic", "fixture", "project", str(self.root)):
            self.assertNotIn(private, output.getvalue())
        return result

    def test_scoped_read(self):
        self.assertTrue(self.invoke()["ok"])
        self.assertEqual(self.calls[3][1]["includedThreadIds"], ["fixture"])
        self.assertTrue(self.calls[3][1]["currentAccountOnly"])
        self.assertEqual(self.calls[4], ("thread/queue/list", {"threadId": "fixture", "limit": 1}))

    def test_no_gui(self):
        self.assertEqual(self.invoke([ValueError()])["stage"], "store_gui_and_child")
        self.assertFalse(self.calls)

    def test_wrong_workspace(self):
        self.limits["accountId"] = "other"
        self.assertEqual(self.invoke()["stage"], "account_and_quota")
        self.assertEqual(len(self.calls), 3)

    def test_missing_window(self):
        del self.limits["rateLimits"]["primary"]
        self.assertEqual(self.invoke()["stage"], "account_and_quota")

    def test_wrong_target(self):
        self.thread["id"] = "other"
        self.assertEqual(self.invoke()["stage"], "thread_metadata")
        self.assertNotIn("thread/queue/list", [m for m, _ in self.calls])

    def test_gui_changed(self):
        self.assertEqual(self.invoke([self.host, self.host, dict(self.host, pid=2)])["stage"], "recheck")

    def test_no_sample(self):
        with patch.object(probe, "sample", return_value=None):
            self.assertEqual(self.invoke()["stage"], "quota_only_no_sample")
        self.assertNotIn("thread/list", [m for m, _ in self.calls])

    def test_reject_writes(self):
        with self.assertRaises(ValueError):
            probe.Rpc.call(object.__new__(probe.Rpc), "thread/queue/add", {})

    def test_stdio(self):
        with patch.object(probe.subprocess, "Popen") as launch:
            child = launch.return_value
            child.stdout = io.BytesIO(b'{"method":"notice"}\r\n{"id":1,"result":{"ok":true}}\r\n')
            child.stdin = io.BytesIO()
            with closing(probe.Rpc("fixture")) as rpc:
                self.assertTrue(rpc.call("initialize", {})["ok"])
                self.assertIn(b'"initialized"', child.stdin.getvalue())
                with self.assertRaises(ValueError):
                    rpc.call("account/read", {})

    def test_verbatim_drive_prefix_requires_same_directory(self):
        indexed = r"\\?\C:\fixture"
        plain = r"C:\fixture"
        with patch.object(probe.os.path, "isdir", return_value=True), \
             patch.object(probe.os.path, "samefile", return_value=True) as same:
            self.assertTrue(probe.same_directory(indexed, plain))
            same.assert_called_once_with(indexed, plain)
            self.assertFalse(probe.same_directory(indexed, r"C:\Fixture"))
            self.assertFalse(probe.same_directory(indexed, r"D:\fixture"))
            self.assertFalse(probe.same_directory(r"\\?\UNC\host\share", r"\\host\share"))
            same.return_value = False
            self.assertFalse(probe.same_directory(indexed, plain))
            same.side_effect = FileNotFoundError()
            self.assertFalse(probe.same_directory(indexed, plain))
