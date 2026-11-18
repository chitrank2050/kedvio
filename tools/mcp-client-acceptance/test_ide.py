"""Acceptance results must fail closed rather than accepting incomplete editor probes."""
import copy
import json
import os
from unittest import TestCase, mock

from ide import DATA, SECRET, SOURCE, environment, launch_editor, matching_processes, owns_process, validate_probe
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


class LaunchTests(TestCase):
    def test_exact_process_match_ignores_neighbor_profiles(self):
        argv = ['/Applications/Example.app/Contents/MacOS/Example', '--user-data-dir', '/private/tmp/owned']
        output = '12 ' + ' '.join(argv) + '\n13 ' + ' '.join(argv) + '-other\n'
        with mock.patch('ide.subprocess.run', return_value=mock.Mock(stdout=output)):
            self.assertEqual(matching_processes(argv), [12])

    def test_macos_launch_preserves_test_paths_and_clears_credentials(self):
        case = Path('/private/tmp/case')
        argv = ['/Applications/Visual Studio Code.app/Contents/MacOS/Code', '--user-data-dir', str(case / 'profile')]
        record = {'client': 'vscode', 'executable': argv[0]}
        with mock.patch.dict(os.environ, {'OPENAI_API_KEY': 'do-not-forward', 'HOME': '/native-user-home'}), \
                mock.patch('ide.subprocess.run') as run, \
                mock.patch('ide.matching_processes', return_value=[42]):
            self.assertEqual(launch_editor(case, record, argv, 'macos-new-instance'), 42)
        command = run.call_args.args[0]
        self.assertEqual(command[:4], ['open', '-n', '-a', '/Applications/Visual Studio Code.app'])
        self.assertIn('HOME=/private/tmp/case/home', command)
        self.assertIn('OPENAI_API_KEY=', command)
        self.assertNotIn('do-not-forward', ' '.join(command))
        self.assertEqual(command[command.index('--args') + 1:], argv[1:])
        self.assertNotIn('OPENAI_API_KEY', run.call_args.kwargs['env'])
        self.assertEqual(run.call_args.kwargs['env']['HOME'], '/native-user-home')

    def test_ambiguous_launch_never_claims_a_process(self):
        case = Path('/private/tmp/case')
        argv = ['/Applications/Visual Studio Code.app/Contents/MacOS/Code', '--user-data-dir', str(case / 'profile')]
        with mock.patch('ide.subprocess.run'), mock.patch('ide.matching_processes', return_value=[42, 43]):
            with self.assertRaisesRegex(ValueError, 'Ambiguous'):
                launch_editor(case, {'client': 'vscode', 'executable': argv[0]}, argv, 'macos-new-instance')

    def test_direct_launch_remains_the_default(self):
        case = Path('/private/tmp/case')
        with mock.patch('pathlib.Path.open', mock.mock_open()), \
                mock.patch('ide.subprocess.Popen', return_value=mock.Mock(pid=42)) as popen, \
                mock.patch('ide.subprocess.run') as run:
            self.assertEqual(launch_editor(case, {'client': 'vscode'}, ['editor']), 42)
        run.assert_not_called()
        self.assertEqual(popen.call_args.args[0], ['editor'])

    def test_native_option_refuses_other_clients_before_launch(self):
        with mock.patch('ide.subprocess.run') as run:
            with self.assertRaises(ValueError):
                launch_editor(Path('/private/tmp/case'), {'client': 'cursor'}, ['editor'], 'macos-new-instance')
        run.assert_not_called()
