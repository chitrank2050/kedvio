"""Release versions must agree before artifacts can be published."""

import os
import pathlib
import subprocess
import tempfile
import unittest


GUARD = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/verify-version.py"


class VersionGuardTests(unittest.TestCase):
    def test_workflow_accepts_only_a_new_stable_tag_on_main(self):
        workflow = (GUARD.parents[2] / ".github/workflows/release.yml").read_text()
        start = workflow.index("          set -euo pipefail", workflow.index("Check the tag is a new version on main"))
        end = workflow.index("      - name:", start)
        self.assertLess(end, workflow.index("scripts/release/"))
        script = """
git() { [ "$*" = "merge-base --is-ancestor candidate refs/remotes/origin/main" ] && [ "$ON_MAIN" = yes ]; }
gh() { echo v1.2.2; }
""" + workflow[start:end]
        for kind, tag, on_main, accepted in [
            ("tag", "v1.2.3", "yes", True),
            ("tag", "v1.2.3", "no", False),
            ("tag", "v1.2.3-rc.1", "yes", False),
            ("tag", "v1.2.2", "yes", False),  # Already published.
            ("branch", "v1.2.3", "yes", False),
        ]:
            env = dict(os.environ, REF_TYPE=kind, TAG_NAME=tag, ON_MAIN=on_main, GITHUB_SHA="candidate")
            result = subprocess.run(["bash", "-c", script], env=env, capture_output=True)
            self.assertEqual(result.returncode == 0, accepted, (kind, tag, on_main, result.stderr))

    def test_a_release_needs_the_mac_tests_to_have_run_on_its_commit(self):
        workflow = (GUARD.parents[2] / ".github/workflows/release.yml").read_text()
        start = workflow.index("          set -euo pipefail", workflow.index("Require a passed CI run on main"))
        script = """
sleep() { exit 9; }
gh() { case "$*" in *"/jobs"*) echo "$MAC" ;; *) echo "7 $CI" ;; esac; }
""" + workflow[start:workflow.index("\n  build:", start)]
        for ci, mac, code in [("success", "success", 0), ("success", "skipped", 1), ("success", "", 1),
                              ("failure", "failure", 1), ("pending", "", 9)]:
            env = dict(os.environ, CI=ci, MAC=mac, GITHUB_SHA="candidate", GITHUB_REPOSITORY="owner/repo")
            result = subprocess.run(["bash", "-c", script], env=env, capture_output=True)
            self.assertEqual(result.returncode, code, (ci, mac, result.stdout, result.stderr))

    def test_only_a_release_branch_can_be_tagged(self):
        workflow = (GUARD.parents[2] / ".github/workflows/tag-release.yml").read_text()
        script = """
gh() {
  case "$*" in
    *"git/ref/tags/"*) [ -n "$EXISTING" ] && echo "$EXISTING" ;;
    *) echo "$*" >> "$CALLS" ;;
  esac
}
""" + workflow[workflow.index("          set -euo pipefail"):]
        for branch, existing, calls in [
            ("chore/release-v1.2.3", "", ["git/refs", "--ref v1.2.3"]),
            ("chore/release-v1.2.3", "merged", ["--ref v1.2.3"]),  # Run again after a failure.
            ("chore/release-v1.2.3", "other", []),
            ("chore/release-v1.2.3;id", "", []),
            ("chore/release-v1.2", "", []),
        ]:
            with tempfile.TemporaryDirectory() as directory:
                log = pathlib.Path(directory) / "calls"
                log.touch()
                env = dict(os.environ, BRANCH=branch, EXISTING=existing, COMMIT="merged", CALLS=str(log),
                           GH_REPO="owner/repo", GITHUB_STEP_SUMMARY=os.devnull)
                result = subprocess.run(["bash", "-c", script], env=env, capture_output=True)
                made = log.read_text().splitlines()
                self.assertEqual(result.returncode == 0, bool(calls), (branch, existing, result.stderr))
                self.assertEqual(len(made), len(calls), made)
                for call, expected in zip(made, calls):
                    self.assertIn(expected, call)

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
