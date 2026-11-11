"""Prevent context reports from mistaking file presence or unrelated text for required facts."""
import unittest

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


if __name__ == "__main__":
    unittest.main()
