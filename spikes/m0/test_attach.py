import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

import attach


class AttachmentTests(TestCase):
    def test_lifecycle_filter(self):
        table = {1: (0, "system"), 3: (1, "app"), 4: (3, "helper"), 5: (4, "server"),
                 6: (1, "server"), 7: (8, "a"), 8: (7, "b")}
        self.assertTrue(attach.descendant(5, 3, table))
        for pid in (6, 7, 9):
            self.assertFalse(attach.descendant(pid, 3, table))

    def test_transports(self):
        for args, result in [
            (["exec"], None), (["app-server"], ("default", None)),
            (["app-server", "--stdio"], ("stdio", None)),
            (["app-server", "--listen", "unix://"], ("unix", "")),
            (["app-server", "--listen=unix:///tmp/test"], ("unix", "/tmp/test")),
            (["app-server", "proxy", "--sock", "/tmp/other"], ("proxy", None)),
            (["app-server", "--listen", "ws://localhost:7777"], ("other", None))
        ]:
            self.assertEqual(attach.transport(args), result)

    def test_no_desktop_never_starts_a_server(self):
        with patch.object(attach, "desktop", return_value=None), patch.object(attach, "Inspector") as rpc:
            self.assertEqual(attach.inventory(), {"mode": "noUniqueDesktop"})
            rpc.assert_not_called()

    def test_readonly_inspector(self):
        with self.assertRaises(ValueError):
            attach.Inspector(None)
        self.assertEqual(attach.Inspector.methods, {"initialize", "server/diagnostics", "thread/loaded/list"})
        with self.assertRaises(ValueError):
            attach.Inspector("synthetic").send({"method": "turn/start"})

    def test_unexpected_file_or_missing_socket(self):
        with TemporaryDirectory() as d:
            p = Path(d) / "sock"
            self.assertEqual(attach.inspect(p, os.getpid()), "unavailable")
            p.touch()
            self.assertEqual(attach.inspect(p, os.getpid()), "untrustedSocket")
            link = Path(d) / "link"
            link.symlink_to(p)
            self.assertEqual(attach.inspect(link, os.getpid()), "untrustedSocket")

    def test_loaded_pages_and_failed_read(self):
        inspector = attach.Inspector("synthetic")
        with patch.object(inspector, "read", side_effect=[
                {"data": ["other"], "nextCursor": "next"}, {"data": ["target"]}]):
            self.assertTrue(inspector.contains("target"))
        with patch.object(inspector, "read", return_value={}):
            self.assertIsNone(inspector.contains("target"))
        with patch.object(inspector, "read", return_value={"data": []}):
            self.assertFalse(inspector.contains("target"))
