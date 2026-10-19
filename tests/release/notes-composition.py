"""Release notes include an optional version-specific narrative exactly once."""

import pathlib
import subprocess
import tempfile
import unittest


SCRIPT = pathlib.Path(__file__).resolve().parents[2] / "scripts/release/compose-notes.py"


class NotesCompositionTests(unittest.TestCase):
    def test_optional_narrative_and_same_path_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            generated = root / "notes.md"
            generated.write_text("## Changes\n\n- Generated change\n")
            command = ["python3", str(SCRIPT), "v0.3.1", str(generated), str(generated), "--root", str(root)]
            subprocess.run(command, check=True, capture_output=True)
            self.assertEqual(generated.read_text(), "## Changes\n\n- Generated change\n")
            hero = root / "docs/release/notes/v0.3.1.md"
            hero.parent.mkdir(parents=True)
            hero.write_text("# Corrective release\n")
            subprocess.run(command, check=True, capture_output=True)
            self.assertEqual(generated.read_text(), "# Corrective release\n\n## Changes\n\n- Generated change\n")
            generated.write_text("")
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            self.assertEqual(generated.read_text(), "")
            command[2] = "../../outside"
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)


if __name__ == "__main__":
    unittest.main()
