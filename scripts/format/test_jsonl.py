"""Behavioral tests for the development-only JSONL formatting boundary."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from jsonl import format_jsonl

SCRIPT = Path(__file__).with_name("jsonl.py")


class JsonlFormattingTests(unittest.TestCase):
    def test_preserves_tokens_types_order_and_duplicate_keys(self):
        original = b' { "n": 9007199254740993, "n": -0, "e": 1e400, "s": "a b\\t\\u0061\\\"", "v": [ true, null ] }\r\n [ false, 2 ] '
        expected = b'{"n":9007199254740993,"n":-0,"e":1e400,"s":"a b\\t\\u0061\\\"","v":[true,null]}\n[false,2]\n'
        self.assertEqual(format_jsonl(original), expected)
        self.assertEqual(format_jsonl(expected), expected)

    def test_rejects_invalid_records_and_encoding(self):
        for data in [b"{broken\n", b"{}\n\n", b"  \n", b"\xff", b"\xef\xbb\xbf{}\n", b"NaN\n", b"Infinity\n", b"-Infinity\n"]:
            with self.subTest(data=data), self.assertRaises(ValueError):
                format_jsonl(data)
        self.assertEqual(format_jsonl(b""), b"")

    def test_cli_check_does_not_write_and_malformed_file_stays_untouched(self):
        with tempfile.TemporaryDirectory(prefix="kedvio-jsonl-") as directory:
            path = Path(directory) / "with spaces.jsonl"
            path.write_bytes(b'{ "ok": true }\r\n')
            def run(mode):
                return subprocess.run([sys.executable, str(SCRIPT), mode, "--", str(path)], capture_output=True)
            self.assertEqual(run("--check").returncode, 1)
            self.assertEqual(path.read_bytes(), b'{ "ok": true }\r\n')
            self.assertEqual(run("--write").returncode, 0)
            self.assertEqual(path.read_bytes(), b'{"ok":true}\n')
            self.assertEqual(run("--check").returncode, 0)
            malformed = b'{ "ok": true }\n{BROKEN_CONTENT_SENTINEL\n'
            path.write_bytes(malformed)
            result = run("--write")
            self.assertEqual(result.returncode, 1)
            self.assertEqual(path.read_bytes(), malformed)
            self.assertNotIn(b"BROKEN_CONTENT_SENTINEL", result.stderr)


if __name__ == "__main__":
    unittest.main()
