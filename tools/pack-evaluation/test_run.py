"""Evaluator guardrails: independently retain information Rust may normalize."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import run


class EvaluationTests(unittest.TestCase):
    def test_numbers_and_object_members_do_not_normalize(self):
        for left, right in [('1e2', '100.0'), ('-0.0', '0.0'),
                            ('18446744073709551617', '18446744073709551616'),
                            ('{"x":1,"x":2}', '{"x":2}'),
                            ('{"a":1,"b":2}', '{"b":2,"a":1}')]:
            self.assertNotEqual(run.strict_value(left), run.strict_value(right))
        self.assertEqual(run.strict_value('"a\\nb"'), run.strict_value('"a\\nb"'))

    def test_subset_rejects_lossy_shapes_before_codec_results(self):
        self.assertTrue(run.input_eligible('[{"x":1},{"x":2}]'))
        for text in ['[{"x":1e2},{"x":2}]', '[{"x":18446744073709551617},{"x":2}]',
                     '[{"x":1,"x":2},{"x":3}]', '{"items":[{"x":1},{"x":2}]}',
                     '[{"x":[]},{"x":[]}]']:
            self.assertFalse(run.input_eligible(text))

    def test_changed_fixture_cannot_reuse_frozen_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'case.json').write_text('changed')
            with patch.object(run, 'CORPUS', root):
                with self.assertRaisesRegex(ValueError, 'hash mismatch'):
                    run.validate_manifest({'records': [{'path': 'case.json', 'sha256': '0' * 64}]})

    def test_manifest_cannot_escape_fixture_directory(self):
        with tempfile.TemporaryDirectory() as folder:
            with patch.object(run, 'CORPUS', Path(folder)):
                with self.assertRaisesRegex(ValueError, 'fixture path'):
                    run.validate_manifest({'records': [{'path': '../outside', 'sha256': ''}]})

    def test_corpus_counts_and_declared_failures_are_frozen(self):
        manifest = json.loads((run.CORPUS / 'manifest.json').read_text())
        run.validate_manifest(manifest)
        self.assertEqual(sum(r['path'].startswith('source/') for r in manifest['records']), 40)
        self.assertEqual(sum(r['path'].startswith('data/') for r in manifest['records']), 30)
        self.assertEqual(sum(r.get('known_lexical_failure', False) for r in manifest['records']), 10)


if __name__ == '__main__':
    unittest.main()
