"""Adversarial private-transport tests; no GTK window or network."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from native.linux import Worker, MAX_REPLY

class WorkerTests(unittest.TestCase):
    def worker(self, code):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        host = Path(folder.name) / "fake-host"
        host.write_text("#!" + sys.executable + "\n" + code)
        host.chmod(0o700)
        worker = Worker(host, os.environ["NULANG_RUNTIME"])
        self.addCleanup(worker.close)
        return worker

    def response(self, code):
        return self.worker("import os,sys,time\n"
                           "print('{}',flush=True)\n"
                           "sys.stdin.readline()\n" + code)

    def test_reply_cap_is_enforced_before_eof(self):
        w = self.response("os.write(1,b'x'*32768)\ntime.sleep(30)\n")
        with self.assertRaisesRegex(RuntimeError, "oversized stdout"):
            w.invoke("{}")
        self.assertIsNotNone(w.proc.poll())

    def test_stderr_cap_is_enforced_before_eof(self):
        w = self.response("os.write(2,b'x'*32768)\ntime.sleep(30)\n")
        with self.assertRaisesRegex(RuntimeError, "oversized stderr"):
            w.invoke("{}")
        self.assertIsNotNone(w.proc.poll())

    def test_startup_stderr_does_not_stall_snapshot(self):
        with self.assertRaisesRegex(RuntimeError, "oversized stderr"):
            self.worker("import os,time\nos.write(2,b'x'*32768)\ntime.sleep(30)\n")

    def test_duplicate_keys_in_worker_reply_are_rejected(self):
        w = self.response("print('{\"type\":\"x\",\"type\":\"y\"}',flush=True)\n")
        with self.assertRaisesRegex(RuntimeError, "duplicate JSON key"):
            w.invoke("{}")

    def test_single_reply_accepted(self):
        w = self.response("print('{\"type\":\"patch\"}',flush=True)\n")
        self.assertEqual(w.invoke("{}"), {"type": "patch"})

    def test_nonzero_worker_cannot_supply_patch(self):
        w = self.response("print('{}',flush=True)\nsys.exit(1)\n")
        with self.assertRaisesRegex(RuntimeError, "unexpected output"):
            w.invoke("{}")

if __name__ == "__main__":
    unittest.main()
