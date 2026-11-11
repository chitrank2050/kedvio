"""Keep shared fixtures stable and reject fact retention without the outlier relationship."""
import hashlib
import unittest
import json
import shlex
from pathlib import Path
import subprocess
import sys
import tempfile

from shared_compression import facts, fixture


class SharedCompressionTests(unittest.TestCase):
    def test_json_fixture_matches_the_reviewed_headroom_input(self):
        self.assertEqual(hashlib.sha256(fixture().encode()).hexdigest(),
                         "f5f8766e67a410bb3637739cd55e969671b2fdab5910eaa8e7b0d24189c3fb68")

    def test_literals_in_different_rows_do_not_prove_the_outlier_relationship(self):
        result = facts("public-fixture-098 status=200\n503 9041 upstream unavailable; retry budget exhausted")
        self.assertEqual(result["missing_literals"], [])
        self.assertFalse(result["outlier_fields_in_one_row"])

    def test_dropped_status_remains_a_miss(self):
        self.assertEqual(facts("public-fixture-098 9041 upstream unavailable; retry budget exhausted"),
                         {"missing_literals": ["503"], "outlier_fields_in_one_row": False})

    def test_unchanged_hook_is_not_labeled_as_toon(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            binary = root / "fixture-cli"
            code = "import sys; sys.stdin.read() if sys.argv[1] == 'optimize-hook' else None"
            binary.write_text("#!/bin/sh\nexec " + shlex.quote(sys.executable) + " -c " + shlex.quote(code) + ' "$@"\n')
            binary.chmod(0o755)
            source = fixture("unique-log")
            compressed, original, output = [root / name for name in ["compressed.json", "original.json", "report.json"]]
            compressed.write_text(json.dumps({"hash": "fixture", "compressed": source}))
            original.write_text(json.dumps({"hash": "fixture", "original_content": source}))
            subprocess.run([sys.executable, str(Path(__file__).with_name("shared_compression.py")), "--kedvio", str(binary),
                            "--kind", "unique-log", "--headroom-compressed", str(compressed),
                            "--headroom-original", str(original), "--output", str(output)],
                           capture_output=True, check=True, timeout=20)
            result = json.loads(output.read_text())["kedvio"]
            self.assertFalse(result["replacement_emitted"])
            self.assertEqual(result["mechanism"], "installed optimize-hook")


if __name__ == "__main__":
    unittest.main()
