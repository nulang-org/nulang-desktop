"""Adversarial private-transport tests; no GTK window or network."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
import hashlib
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from native.transport import Worker

class WorkerTests(unittest.TestCase):
    def worker(self, code, embedded=False):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        host = Path(folder.name) / "fake-host"
        host.write_text("#!" + sys.executable + "\n" + code)
        host.chmod(0o700)
        runtime = os.environ.get("NULANG_RUNTIME")
        if embedded:
            worker = Worker(host, None)
        elif runtime:
            worker = Worker(host, runtime)
        else:
            # CI exercises transport without downloading Core's expiring artifact.
            # The native lane separately verifies the real pinned artifact.
            fixture = Path(folder.name) / "runtime-fixture"
            fixture.write_bytes(b"transport-test-fixture")
            digest = hashlib.sha256(fixture.read_bytes()).hexdigest()
            with patch("native.transport.RUNTIME_SHA256", digest):
                worker = Worker(host, fixture)
        self.addCleanup(worker.close)
        return worker

    def response(self, code, embedded=False):
        return self.worker("import os,sys,time\n"
                           "print('{}',flush=True)\n"
                           "sys.stdin.readline()\n" + code, embedded=embedded)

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

    def test_embedded_worker_has_no_external_runtime_argument(self):
        w = self.worker("import sys\nassert len(sys.argv)==2\nprint('{}',flush=True)\nsys.stdin.readline()\nprint('{}',flush=True)\n", embedded=True)
        self.assertEqual(w.invoke("{}"), {})

    def test_worker_cannot_be_reinvoked(self):
        w = self.response("print('{}',flush=True)\n")
        self.assertEqual(w.invoke("{}"), {})
        with self.assertRaisesRegex(RuntimeError, "already consumed"):
            w.invoke("{}")

    def test_stderr_budget_is_cumulative(self):
        w = self.worker("import os,sys,time\nos.write(2,b'x'*10000)\nprint('{}',flush=True)\nsys.stdin.readline()\nos.write(2,b'x'*10000)\ntime.sleep(30)\n")
        with self.assertRaisesRegex(RuntimeError, "oversized stderr"):
            w.invoke("{}")

    def test_nonfinite_json_is_rejected(self):
        w = self.response("print('{\"value\":NaN}',flush=True)\n")
        with self.assertRaisesRegex(RuntimeError, "nonfinite JSON value"):
            w.invoke("{}")

    def test_legacy_runtime_hash_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            fixture = Path(folder) / "runtime"
            fixture.write_bytes(b"wrong runtime")
            with self.assertRaisesRegex(RuntimeError, "does not match admitted artifact"):
                Worker(sys.executable, fixture)

if __name__ == "__main__":
    unittest.main()
