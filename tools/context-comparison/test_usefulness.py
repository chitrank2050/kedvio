"""Prevent context reports from mistaking file presence or unrelated text for required facts."""
import unittest
import hashlib
import json
import shlex
from pathlib import Path
import subprocess
import sys
import tempfile

from usefulness import assess_bundle


class FactAvailabilityTests(unittest.TestCase):
    def setUp(self):
        self.question = {"required_files": ["api.py", "session.py"],
                         "facts": [{"id": "send", "file": "session.py", "text": "transport.send(request)"}]}

    def test_skeleton_file_presence_does_not_prove_body_fact(self):
        score = assess_bundle([{"path": "api.py", "content": "def get(): ..."},
                               {"path": "session.py", "content": "def send(request): ..."}], self.question)
        self.assertEqual(score, {"missing_files": [], "missing_facts": ["send"]})

    def test_required_text_in_an_unrelated_file_does_not_count(self):
        score = assess_bundle([{"path": "api.py", "content": "transport.send(request)"}], self.question)
        self.assertEqual(score, {"missing_files": ["session.py"], "missing_facts": ["send"]})

    def test_fact_in_its_reviewed_file_counts_without_hiding_other_missing_files(self):
        score = assess_bundle([{"path": "session.py", "content": "return transport.send(request)"}], self.question)
        self.assertEqual(score, {"missing_files": ["api.py"], "missing_facts": []})

    def test_followup_combines_initially_retained_and_retrieved_facts(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            corpus = root / "corpora/python"
            corpus.mkdir(parents=True)
            fixtures = []
            for name, content in [("api.py", "FACT_A"), ("session.py", "FACT_B")]:
                (corpus / name).write_text(content)
                fixtures.append({"source": name, "path": name,
                                 "sha256": hashlib.sha256(content.encode()).hexdigest()})
            (corpus / "manifest.json").write_text(json.dumps({"provenance": {"commit": "fixture"}, "fixtures": fixtures}))
            questions = root / "questions.json"
            questions.write_text(json.dumps({"map_estimated_budget": 500, "pack_estimated_budget": 12000,
                "questions": [{"id": "mixed", "language": "python", "commit": "fixture", "question": "Find both facts",
                               "focus": "api.py", "required_files": ["api.py", "session.py"],
                               "facts": [{"id": "A", "file": "api.py", "text": "FACT_A"},
                                         {"id": "B", "file": "session.py", "text": "FACT_B"}]}]}))
            binary = root / "fixture-cli"
            code = (
                "import json,sys\n" +
                "if sys.argv[1] == 'map': result = {'modules': [{'path': 'api.py'}]}\n" +
                "elif '--include' not in sys.argv: result = [{'path':'api.py','content':'FACT_A'},{'path':'session.py','content':'outline'}]\n" +
                "else: result = [{'path':p,'content':c} for p,c in [('api.py','FACT_A'),('session.py','FACT_B')] if p in sys.argv]\n" +
                "print(json.dumps(result))\n")
            binary.write_text("#!/bin/sh\nexec " + shlex.quote(sys.executable) + " -c " + shlex.quote(code) + ' "$@"\n')
            binary.chmod(0o755)
            output = root / "report.json"
            subprocess.run([sys.executable, str(Path(__file__).with_name("usefulness.py")), "--kedvio", str(binary),
                            "--corpora", str(root / "corpora"), "--questions", str(questions), "--output", str(output)],
                           capture_output=True, check=True, timeout=20)
            row = next(row for row in json.loads(output.read_text())["cases"][0]["rows"] if row["mode"] == "whole_subset_pack")
            self.assertEqual(row["missing_facts"], ["B"])
            self.assertEqual(row["followup"]["remaining_missing_facts"], [])
            guided = next(row for row in json.loads(output.read_text())["cases"][0]["rows"]
                          if row["mode"] == "focused_map_files_pack")
            self.assertEqual(guided["selected_files"], ["api.py"])
            self.assertEqual(guided["missing_files"], ["session.py"])
            self.assertEqual(guided["missing_facts"], ["B"])


if __name__ == "__main__":
    unittest.main()
