"""Release versions must agree before artifacts can be published."""

import os
import pathlib
import subprocess
import tempfile
import unittest


GUARD = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/verify-version.py"


class VersionGuardTests(unittest.TestCase):
    def test_workflow_checks_main_before_running_candidate_scripts(self):
        workflow = (GUARD.parents[2] / ".github/workflows/release.yml").read_text()
        start = workflow.index("          set -euo pipefail", workflow.index("Resolve release tag"))
        end = workflow.index("      - name:", start)
        self.assertLess(end, workflow.index("scripts/release/"))
        script = """
git() {
  case "$1" in
    rev-parse) [ "$MODE" = recover ] ;;
    rev-list) echo candidate ;;
    merge-base) [ "$*" = "merge-base --is-ancestor candidate refs/remotes/origin/main" ] && [ "$ON_MAIN" = yes ] ;;
    *) exit 9 ;;
  esac
}
""" + workflow[start:end]
        for event, mode in [("workflow_dispatch", "create"), ("workflow_dispatch", "recover"), ("push", "")]:
            for tag, on_main, accepted in [("v1.2.3", "yes", True), ("v1.2.3", "no", False),
                                           ("v1.2.3-rc.1", "yes", False)]:
                env = dict(os.environ, GITHUB_EVENT_NAME=event, MODE=mode, GITHUB_SHA="candidate",
                           INPUT_VERSION=tag, REF_NAME=tag, ON_MAIN=on_main, GITHUB_OUTPUT=os.devnull,
                           CANDIDATE_RUN_ID="123" if mode == "recover" else "", GITHUB_RUN_ID="456")
                result = subprocess.run(["bash", "-c", script], env=env, capture_output=True)
                self.assertEqual(result.returncode == 0, accepted, (event, mode, tag, result.stderr))

    def test_local_release_rejects_prereleases_before_fetching(self):
        script = GUARD.with_name("local-release.sh").read_text().split("fail() {", 1)[0]
        result = subprocess.run(["bash", "-c", script, "release", "publish", "v1.2.3-rc.1"],
                                capture_output=True)
        self.assertEqual(result.returncode, 2)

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
            self.assertEqual(check().returncode, 0)
            evaluation_lock.write_text(lock.read_text())
            self.assertEqual(check().returncode, 0)
            binary.write_text('#!/bin/sh\nprintf "kedvio 0.1.0\\n"\n')
            self.assertNotEqual(check(with_binary=True).returncode, 0)
            binary.write_text('#!/bin/sh\nexit 1\n')
            self.assertNotEqual(check(with_binary=True).returncode, 0)
            manifest.write_text(manifest.read_text().replace("0.3.1", "0.3.1-rc.1"))
            lock.write_text(lock.read_text().replace("0.3.1", "0.3.1-rc.1"))
            self.assertNotEqual(check("v0.3.1-rc.1").returncode, 0)
            manifest.write_text("invalid toml")
            self.assertNotEqual(check().returncode, 0)


if __name__ == "__main__":
    unittest.main()
