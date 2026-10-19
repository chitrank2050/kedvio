"""Exercise actual workflow checksum verification with old and portable receipts."""

import hashlib
import pathlib
import subprocess
import tempfile
import unittest


WORKFLOW = pathlib.Path(__file__).resolve().parents[2] / ".github/workflows/release.yml"


class ChecksumCompatibilityTests(unittest.TestCase):
    def test_recovery_and_publication_preserve_both_receipt_formats(self):
        lines = [line.strip() for line in WORKFLOW.read_text().splitlines() if "shasum -a 256 --check" in line]
        self.assertEqual(len(lines), 2)
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / "dist").mkdir()
            archive = root / "dist/kedvio-aarch64-apple-darwin.tar.gz"
            archive.write_bytes(b"candidate")
            checksum = archive.with_suffix(archive.suffix + ".sha256")
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            for name in [archive.name, "dist/" + archive.name]:
                receipt = f"{digest}  {name}\n"
                checksum.write_text(receipt)
                for command in lines:
                    script = f'checksum="dist/{checksum.name}"\n{command}'
                    result = subprocess.run(["bash", "-c", script], cwd=root, capture_output=True)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(checksum.read_text(), receipt)
                checksum.write_text("0" * 64 + f"  {name}\n")
                for command in lines:
                    script = f'checksum="dist/{checksum.name}"\n{command}'
                    self.assertNotEqual(subprocess.run(["bash", "-c", script], cwd=root, capture_output=True).returncode, 0)


if __name__ == "__main__":
    unittest.main()
