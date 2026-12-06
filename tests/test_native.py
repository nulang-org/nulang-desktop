"""Run only with the pinned real runtime, native WebKitGTK, and an isolated X display."""
import os
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]

class NativeWebView(unittest.TestCase):
    def check_case(self, case, expected):
        mode = (["--embedded"] if os.environ.get("DESKTOP_EMBEDDED") == "1"
                else ["--runtime", os.environ["NULANG_RUNTIME"]])
        result = subprocess.run(
            [sys.executable, str(ROOT / "native" / "linux.py"),
             "--host", os.environ["DESKTOP_HOST"], *mode,
             "--self-test", case],
            capture_output=True, text=True, timeout=35,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(expected, result.stdout)
        print(result.stdout.strip(), flush=True)
    def test_real_click_applies_patch(self):
        self.check_case("click", "PASS native click: revision=2 value=42")
    def test_unknown_action_does_not_apply_patch(self):
        self.check_case("denied", "PASS native denied: revision=1 value=0")
    def test_navigation_cannot_replace_trusted_document(self):
        self.check_case("navigation", "PASS native navigation: revision=1 value=0")

    def test_untrusted_frame_cannot_call_native_bridge(self):
        self.check_case("frame", "PASS native frame: revision=1 value=0")

if __name__ == "__main__":
    unittest.main()
