"""Check that smaller, broken context cannot win the comparison."""
import importlib.util
import unittest
import json
import subprocess
import sys
import tempfile
import hashlib
from pathlib import Path

spec = importlib.util.spec_from_file_location("comparison", Path(__file__).with_name("run.py"))
comparison = importlib.util.module_from_spec(spec)
spec.loader.exec_module(comparison)


class PreservationTests(unittest.TestCase):
    def test_nested_destinations_are_scoped_and_traversal_is_rejected(self):
        workspace = Path("/tmp/workspace")
        self.assertEqual(comparison.destination(workspace, "src/lib.rs"), workspace / "src/lib.rs")
        for value in ("../escape", "/absolute", "src/../../escape", "bad\\path"):
            with self.assertRaises(ValueError):
                comparison.destination(workspace, value)

    def test_manifest_relative_sources_are_reproducible(self):
        manifest = {"source_base": "."}
        self.assertEqual(comparison.source_for(manifest, Path("/tmp/corpus/manifest.json"), {"source": "files/src/lib.rs"}), Path("/tmp/corpus/files/src/lib.rs"))

    def test_scalar_types_and_duplicates_remain_distinct(self):
        self.assertNotEqual(comparison.strict_json('[{"a":true}]'), comparison.strict_json('[{"a":"true"}]'))
        self.assertNotEqual(comparison.strict_json('{"a":1,"a":2}'), comparison.strict_json('{"a":2}'))

    def test_missing_declaration_is_reported(self):
        result = comparison.check_facts("fn kept() {}", ["fn kept()", "fn missing()"])
        self.assertEqual(result["omitted"], ["fn missing()"])

    def test_json_bundle_rejects_malformed_output(self):
        with self.assertRaises(ValueError):
            comparison.decode_bundle("{oops", "json")

    def test_unknown_format_does_not_guess(self):
        with self.assertRaises(ValueError):
            comparison.decode_bundle("anything", "unknown")

    def test_xml_preserves_escaped_data(self):
        self.assertEqual(comparison.decode_bundle('<context><file path="a">&lt;x&gt;</file></context>', "xml"), {"a": "<x>"})

    def test_missing_tool_is_unavailable_not_zero(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "result.json"
            subprocess.run([sys.executable, str(Path(__file__).with_name("run.py")), "--kedvio", "/absent-kedvio", "--output", str(output)], check=True)
            records = json.loads(output.read_text())["cases"]
            self.assertEqual(records[0]["status"], "unavailable")
            self.assertNotIn("tokens", records[0])

    def test_crlf_normalization_is_not_byte_preservation(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            fixture = base / "data.json"
            fixture.write_bytes(b'[1]\r\n')
            manifest = base / "manifest.json"
            manifest.write_text(json.dumps({"fixtures": [{"source": str(fixture), "path": "data.json",
                "sha256": hashlib.sha256(fixture.read_bytes()).hexdigest()}]}))
            binary = base / "synthetic-cli"
            binary.write_text("#!/bin/sh\nif [ \"$1\" = --version ]; then echo fixture; exit 0; fi\nfor last do :; done\nprintf '<context><file path=\"data.json\">[1]\\r\\n</file></context>' > \"$last\"\n")
            binary.chmod(0o700)
            output = base / "results.json"
            subprocess.run([sys.executable, str(Path(__file__).with_name("run.py")), "--manifest", str(manifest),
                "--kedvio", str(binary), "--output", str(output)], check=True)
            fact = json.loads(output.read_text())["cases"][0]["facts"][0]
            self.assertFalse(fact["byte_preserved"])
            self.assertTrue(fact["data_preserved"])


if __name__ == "__main__":
    unittest.main()
