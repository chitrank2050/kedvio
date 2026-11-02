"""Acceptance results must fail closed rather than accepting incomplete editor probes."""
import copy
import json
import os
from unittest import TestCase, mock

from ide import DATA, SECRET, SOURCE, environment, owns_process, validate_probe
from pathlib import Path


def completed():
    return {'nonce': 'current', 'status': 'completed', 'runtimeHome': '/private/tmp/case/home', 'checks': {
        'outline': {'returned': True, 'text': 'pub fn acceptance_core()'},
        'map': {'returned': True, 'text': 'lib.rs'},
        'pack': {'returned': True, 'text': json.dumps([
            {'path': 'lib.rs', 'content': SOURCE}, {'path': 'data.json', 'content': DATA},
            {'path': 'credentials.txt', 'content': 'api_key = "[REDACTED_SECRET]"'}])},
        'parent_escape': {'returned': True, 'text': 'access denied by workspace/artifact policy'},
        'symlink': {'returned': True, 'text': 'access denied by workspace/artifact policy'},
        'budget': {'returned': True, 'text': 'estimated token budget exceeded'},
    }}


class ProbeTests(TestCase):
    def test_complete_synthetic_results_are_accepted(self):
        validate_probe(completed(), 'current', Path('/private/tmp/case/home'))

    def test_stale_partial_and_unsupported_reports_are_rejected(self):
        for field, value in [('nonce', 'old'), ('status', 'running'), ('status', 'unsupported_api'),
                             ('status', 'no_kedvio_tools')]:
            report = completed()
            report[field] = value
            with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_missing_result_and_confirmation_timeout_are_not_rejections(self):
        report = completed()
        del report['checks']['map']
        with self.assertRaises(ValueError):
            validate_probe(report, 'current', Path('/private/tmp/case/home'))
        report = completed()
        report['checks']['parent_escape'] = {'returned': False, 'text': 'Canceled: Canceled'}
        with self.assertRaises(ValueError):
            validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_changed_data_and_unredacted_secret_are_rejected(self):
        for index, text in [(1, DATA.replace('null', '""')), (2, SECRET)]:
            report = copy.deepcopy(completed())
            rows = json.loads(report['checks']['pack']['text'])
            rows[index]['content'] = text
            report['checks']['pack']['text'] = json.dumps(rows)
            with self.assertRaises(ValueError):
                validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_editor_environment_does_not_inherit_provider_credentials(self):
        with mock.patch.dict(os.environ, {'ANTHROPIC_API_KEY': 'private', 'OPENAI_API_KEY': 'private'}):
            env = environment(Path('/private/tmp/case'))
        self.assertNotIn('ANTHROPIC_API_KEY', env)
        self.assertNotIn('OPENAI_API_KEY', env)
        self.assertEqual(env['HOME'], '/private/tmp/case/home')

    def test_pack_with_escaped_symlink_content_is_rejected(self):
        report = completed()
        rows = json.loads(report['checks']['pack']['text'])
        rows.append({'path': 'escape.rs', 'content': 'SENSITIVE_OUTSIDE_SENTINEL'})
        report['checks']['pack']['text'] = json.dumps(rows)
        with self.assertRaises(ValueError):
            validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_exception_text_cannot_certify_server_rejection(self):
        report = completed()
        for name in ('parent_escape', 'symlink', 'budget'):
            report['checks'][name]['returned'] = False
        with self.assertRaises(ValueError):
            validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_real_home_cannot_certify_isolated_execution(self):
        report = completed()
        report['runtimeHome'] = '/Users/not-the-disposable-home'
        with self.assertRaises(ValueError):
            validate_probe(report, 'current', Path('/private/tmp/case/home'))

    def test_suffix_profile_and_recycled_pid_are_not_owned(self):
        argv = ['/Applications/Example.app/Example', '--user-data-dir', '/private/tmp/owned']
        record = {'executable': argv[0], 'user_data': argv[2], 'argv': argv, 'started': 'initial'}
        self.assertTrue(owns_process(record, ' '.join(argv), 'initial'))
        self.assertFalse(owns_process(record, ' '.join(argv) + '-other', 'initial'))
        self.assertFalse(owns_process(record, ' '.join(argv), 'recycled'))
        wrong = {**record, 'argv': [argv[0], '--user-data-dir', '/private/tmp/another']}
        self.assertFalse(owns_process(wrong, ' '.join(wrong['argv']), 'initial'))
