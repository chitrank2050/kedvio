"""Check source links and changes to the collected licence texts."""

import gzip
import pathlib
import runpy
import tempfile
import unittest
from unittest.mock import patch


class LicenceTests(unittest.TestCase):
    def test_source_and_full_text(self):
        script = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/licenses.py"
        module = runpy.run_path(str(script))
        package = {"name": "option-ext", "version": "0.2.0", "license": "MPL-2.0"}
        with tempfile.TemporaryDirectory() as directory:
            output = pathlib.Path(directory) / "licenses.txt.gz"
            with patch.dict(module["write"].__globals__, OUTPUT=output, libraries=lambda: [package],
                            texts=lambda _: ["Original text"], standard_library=lambda: "Rust " * 3000):
                module["write"]()
                body = gzip.decompress(output.read_bytes())
                self.assertIn(b"https://crates.io/api/v1/crates/option-ext/0.2.0/download", body)
                module["check"]()
                for wrong in [body.replace(b"Original text", b"Changed text"), body[:-9000]]:
                    output.write_bytes(gzip.compress(wrong))
                    with self.assertRaises(SystemExit):
                        module["check"]()


if __name__ == "__main__":
    unittest.main()
