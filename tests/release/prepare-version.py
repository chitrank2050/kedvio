"""Release preparation edits only the package version, without a closed research tree."""
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/set-version.py"


class PrepareVersionTests(unittest.TestCase):
    def fixture(self, root):
        paths = [root / "Cargo.toml", root / "Cargo.lock"]
        paths[0].write_text('# preserve\n[package]\nname = "kedvio"\nversion = "0.3.1" # keep\n[dependencies]\nother = "1"\n')
        lock = '# preserve lock\nversion = 4\n\n[[package]]\nname = "kedvio"\nversion = "0.3.1"\n\n[[package]]\nname = "other"\nversion = "0.3.1"\n'
        for path in paths[1:]:
            path.write_text(lock)
        return paths

    def run_script(self, root, version, *args):
        return subprocess.run(['python3', str(SCRIPT), version, '--root', str(root), *args], capture_output=True, text=True)

    def test_updates_all_versions_preserving_everything_else_and_is_idempotent(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            paths = self.fixture(root)
            before = [p.read_text() for p in paths]
            self.assertEqual(self.run_script(root, 'v0.3.2', '--validate').returncode, 0)
            self.assertEqual([p.read_text() for p in paths], before)
            result = self.run_script(root, 'v0.3.2')
            self.assertEqual(result.returncode, 0, result.stderr)
            expected = [text.replace('version = "0.3.1"', 'version = "0.3.2"', 1) for text in before]
            self.assertEqual([p.read_text() for p in paths], expected)
            self.assertEqual(self.run_script(root, '0.3.2').returncode, 0)
            self.assertEqual([p.read_text() for p in paths], expected)

    def test_retained_research_lock_is_not_a_release_input(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            self.fixture(root)
            research_lock = root / "tools/pack-evaluation/Cargo.lock"
            research_lock.parent.mkdir(parents=True)
            archived = '[[package]]\nname = "kedvio"\nversion = "0.1.0"\n'
            research_lock.write_text(archived)
            result = self.run_script(root, '0.3.2')
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(research_lock.read_text(), archived)

    def test_invalid_versions_and_inconsistent_inputs_never_modify_files(self):
        for version in ['0.3.0', 'v01.3.2', '0.3.2;touch bad', '0.4', '0.4.0-rc.1', '0.4.0+build']:
            with self.subTest(version=version), tempfile.TemporaryDirectory() as directory:
                root = pathlib.Path(directory)
                paths = self.fixture(root)
                before = [p.read_bytes() for p in paths]
                self.assertNotEqual(self.run_script(root, version).returncode, 0)
                self.assertEqual([p.read_bytes() for p in paths], before)
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            paths = self.fixture(root)
            paths[1].write_text(paths[1].read_text().replace('0.3.1', '0.1.0'))
            before = [p.read_bytes() for p in paths]
            self.assertNotEqual(self.run_script(root, '0.3.2').returncode, 0)
            self.assertEqual([p.read_bytes() for p in paths], before)
            paths[1].unlink()
            self.assertNotEqual(self.run_script(root, '0.3.2').returncode, 0)
            self.assertEqual(paths[0].read_bytes(), before[0])


    def test_promotes_same_core_prerelease_to_stable(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            paths = self.fixture(root)
            for path in paths:
                path.write_text(path.read_text().replace('0.3.1', '0.3.2-dev'))
            result = self.run_script(root, '0.3.2')
            self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main()
