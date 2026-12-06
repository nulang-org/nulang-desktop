"""Subprocess contract regression tests, using deliberately hostile local fixtures."""
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import unittest

HOST = os.environ["DESKTOP_HOST"]

def request():
    return json.dumps({"type": "invoke_action", "protocol": "nulang-ui-msg/1",
                       "request": {"document_id": "test-session", "revision": "1",
                                   "action_id": "compute", "placement": "server",
                                   "correlation_id": "corr", "idempotency_key": "key",
                                   "payload": {"type": "null"}}}).encode() + b"\n"

class BrokerTests(unittest.TestCase):
    def execute(self, code, body):
        with tempfile.TemporaryDirectory() as directory:
            runtime = Path(directory) / "runtime"
            marker = Path(directory) / "invoked"
            runtime.write_text("#!" + sys.executable + "\n"
                               "from pathlib import Path\n"
                               "Path(" + repr(str(marker)) + ").touch()\n" + code)
            runtime.chmod(0o700)
            child = subprocess.Popen([HOST, str(runtime), "test-session"],
                                     cwd=directory, stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                     start_new_session=True)
            try:
                out, err = child.communicate(body, timeout=3)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                child.communicate()
                self.fail("broker did not reject bounded request or reply promptly")
            return child.returncode, out.splitlines(), err, marker.exists()

    def test_trailing_frame_is_rejected_before_execution(self):
        code, lines, _, invoked = self.execute("print(42)\n", request() + b"{}\n")
        self.assertNotEqual(code, 0)
        self.assertEqual(len(lines), 1)
        self.assertFalse(invoked)

    def test_oversized_runtime_stdout_rejected_before_eof(self):
        code, lines, _, invoked = self.execute("import os,time\nos.write(1,b'x'*32768)\ntime.sleep(30)\n", request())
        self.assertNotEqual(code, 0)
        self.assertEqual(len(lines), 1)
        self.assertTrue(invoked)

    def test_runtime_stderr_is_not_buffered(self):
        code, lines, err, invoked = self.execute("import os\nos.write(2,b'x'*32768)\nprint(42)\n", request())
        self.assertEqual(code, 0)
        self.assertEqual(len(lines), 2)
        self.assertEqual(err, b"")
        self.assertTrue(invoked)

    def test_exact_single_frame_is_accepted(self):
        code, lines, _, invoked = self.execute("print(42)\n", request())
        self.assertEqual(code, 0)
        self.assertEqual(len(lines), 2)
        self.assertTrue(invoked)
        self.assertEqual(json.loads(lines[1])["patch"]["revision"], "2")

if __name__ == "__main__":
    unittest.main()
