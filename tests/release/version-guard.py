"""Release versions must agree before artifacts can be published."""

import pathlib
import subprocess
import tempfile
import unittest


GUARD = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/verify-version.py"


class VersionGuardTests(unittest.TestCase):
    def test_manifest_lock_tag_and_binary_must_agree(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            manifest = root / "Cargo.toml"
            lock = root / "Cargo.lock"
            binary = root / "kedvio"
            manifest.write_text('[package]\nname = "kedvio"\nversion = "0.3.1"\n')
            lock.write_text('[[package]]\nname = "kedvio"\nversion = "0.3.1"\n')
            binary.write_text('#!/bin/sh\nprintf "kedvio 0.3.1\\n"\n')
            binary.chmod(0o755)

            def check(tag="v0.3.1", with_binary=False):
                command = ["python3", str(GUARD), tag, "--root", str(root)]
                if with_binary:
                    command += ["--binary", str(binary)]
                return subprocess.run(command, capture_output=True, text=True)

            self.assertEqual(check().returncode, 0)
            self.assertEqual(check(with_binary=True).returncode, 0)
            for tag in ["v0.3.0", "0.3.1", "v0.3", "v0.3.1;echo bad"]:
                self.assertNotEqual(check(tag).returncode, 0, tag)
            lock.write_text('[[package]]\nname = "kedvio"\nversion = "0.1.0"\n')
            self.assertNotEqual(check().returncode, 0)
            lock.write_text('[[package]]\nname = "kedvio"\nversion = "0.3.1"\n')
            evaluation_lock = root / "tools/pack-evaluation/Cargo.lock"
            evaluation_lock.parent.mkdir(parents=True)
            evaluation_lock.write_text('[[package]]\nname = "kedvio"\nversion = "0.1.0"\n')
            self.assertNotEqual(check().returncode, 0)
            evaluation_lock.write_text(lock.read_text())
            self.assertEqual(check().returncode, 0)
            binary.write_text('#!/bin/sh\nprintf "kedvio 0.1.0\\n"\n')
            self.assertNotEqual(check(with_binary=True).returncode, 0)
            binary.write_text('#!/bin/sh\nexit 1\n')
            self.assertNotEqual(check(with_binary=True).returncode, 0)
            manifest.write_text("invalid toml")
            self.assertNotEqual(check().returncode, 0)


if __name__ == "__main__":
    unittest.main()
