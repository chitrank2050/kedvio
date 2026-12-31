"""Exercise actual workflow checksum verification with old and portable receipts."""

import hashlib
import pathlib
import subprocess
import tempfile
import unittest


WORKFLOW = pathlib.Path(__file__).resolve().parents[2] / ".github/workflows/release.yml"


class ChecksumCompatibilityTests(unittest.TestCase):
    def test_local_publish_rejects_replaced_archive_and_checksum(self):
        script = (WORKFLOW.parents[2] / "scripts/release/local-release.sh").read_text()
        build = script[script.index('  digest='):script.index('  echo "Built')]
        publish = script[script.index('digest=', script.index('  echo "Built')):script.index('if ! gh release view')]
        setup = 'set -eu\nout=. name=archive tag=v1.2.3 commit=abc\nfail() { exit 1; }\n'
        with tempfile.TemporaryDirectory() as directory:
            archive = pathlib.Path(directory) / "archive"
            for contents in [b"original", b"replacement"]:
                archive.write_bytes(contents)
                digest = hashlib.sha256(contents).hexdigest()
                archive.with_suffix(".sha256").write_text(f"{digest}  archive\n")
                if contents == b"original":
                    subprocess.run(["bash", "-c", setup + build], cwd=directory, check=True)
                result = subprocess.run(["bash", "-c", setup + publish], cwd=directory, capture_output=True)
                self.assertEqual(result.returncode == 0, contents == b"original")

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
