"""GitHub Releases continue while public distribution remains gated."""

import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/verify-release-policy.py"


class ReleasePolicyTests(unittest.TestCase):
    def test_channels_and_fail_closed_policy(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            policy = root / ".release-policy.toml"

            def check(channel):
                return subprocess.run(["python3", str(SCRIPT), "--root", str(root), "--channel", channel], capture_output=True)

            for contents in [None, "invalid", "release=[]", "[release]", '[release]\ngithub_releases="true"']:
                if contents is not None:
                    policy.write_text(contents)
                for channel in ["github", "public"]:
                    self.assertNotEqual(check(channel).returncode, 0)
            policy.write_text("[release]\ngithub_releases=true\npublic_distribution=false\nplan_completed=false\n")
            self.assertEqual(check("github").returncode, 0)
            self.assertNotEqual(check("public").returncode, 0)
            policy.write_text("[release]\ngithub_releases=true\npublic_distribution=true\nplan_completed=false\n")
            self.assertNotEqual(check("public").returncode, 0)
            policy.write_text("[release]\ngithub_releases=true\npublic_distribution=true\nplan_completed=true\n")
            self.assertEqual(check("public").returncode, 0)


if __name__ == "__main__":
    unittest.main()
