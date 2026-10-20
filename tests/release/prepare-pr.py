"""Exercise preparation against a local bare remote and a fake GitHub CLI, without network."""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts/release/prepare-pr.sh'
FAKE_GH = '''#!/usr/bin/env python3
import json, os, pathlib, sys
state = pathlib.Path(os.environ['FAKE_GH_STATE'])
data = json.loads(state.read_text())
args = sys.argv[1:]
assert os.environ['GH_TOKEN'] == 'app-fixture', 'PR credential scope mismatch'
if args[:2] == ['pr', 'list']:
    if '--head' in args:
        print(json.dumps(data['existing']))
    else:
        print(json.dumps(data['open']))
elif args[:2] == ['pr', 'create']:
    body = pathlib.Path(args[args.index('--body-file')+1]).read_text()
    data['bodies'].append(body)
    data['existing'] = [{'url':'https://example.test/pr/1', 'state':'OPEN'}]
    state.write_text(json.dumps(data))
    print('https://example.test/pr/1')
else:
    sys.exit(9)
'''


class PreparePrTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = pathlib.Path(self.temp.name)
        self.remote = self.directory / 'origin.git'
        self.repo = self.directory / 'repo'
        self.command('git', 'init', '--bare', '--initial-branch=main', str(self.remote), cwd=self.directory)
        self.command('git', 'clone', str(self.remote), str(self.repo), cwd=self.directory)
        (self.repo / 'Cargo.toml').write_text('[package]\nname="kedvio"\nversion="0.3.1"\n')
        lock = 'version=4\n[[package]]\nname="kedvio"\nversion="0.3.1"\n'
        (self.repo / 'Cargo.lock').write_text(lock)
        evaluation = self.repo / 'tools/pack-evaluation/Cargo.lock'
        evaluation.parent.mkdir(parents=True)
        evaluation.write_text(lock)
        self.commit('fixture')
        self.git('config', 'commit.gpgsign', 'false')
        self.git('push', '-u', 'origin', 'main')
        self.notes = self.directory / 'notes.md'
        self.notes.write_text('# Notes preview\nA fixture change.\n')
        self.state = self.directory / 'gh.json'
        self.state.write_text(json.dumps({'existing': [], 'open': [], 'bodies': []}))
        binaries = self.directory / 'bin'
        binaries.mkdir()
        gh = binaries / 'gh'
        gh.write_text(FAKE_GH)
        gh.chmod(0o755)
        git = binaries / 'git'
        git.write_text("#!/usr/bin/env python3\nimport os, sys\nif any(arg in {'fetch', 'push', 'ls-remote'} for arg in sys.argv[1:]):\n    assert os.environ['GH_TOKEN'] == 'repository-fixture', 'Git credential scope mismatch'\nos.execv(os.environ['REAL_GIT'], ['git', *sys.argv[1:]])\n")
        git.chmod(0o755)
        self.env = dict(os.environ, PATH=str(binaries) + os.pathsep + os.environ['PATH'], FAKE_GH_STATE=str(self.state), RELEASE_BASE_BRANCH='main', GH_TOKEN='app-fixture', RELEASE_GIT_TOKEN='repository-fixture', REAL_GIT=shutil.which('git'))

    def command(self, *args, cwd=None):
        return subprocess.check_output(args, cwd=cwd or self.repo, stderr=subprocess.STDOUT, text=True)

    def git(self, *args):
        return self.command('git', *args)

    def commit(self, message):
        self.git('add', '.')
        self.git('-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false', '-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.test', 'commit', '-m', message)

    def prepare(self, version='0.3.2'):
        return subprocess.run(['bash', str(SCRIPT), version, str(self.notes)], cwd=self.repo, env=self.env, capture_output=True, text=True)

    def checkout_main(self):
        self.git('switch', 'main')
        self.git('branch', '-D', 'chore/release-v0.3.2')

    def test_creates_one_pr_and_retries_without_rewriting_branch_or_notes(self):
        first = self.prepare()
        self.assertEqual(first.returncode, 0, first.stderr)
        commit = self.git('rev-parse', 'HEAD').strip()
        changed = self.git('diff', '--name-only', 'origin/main', 'HEAD').splitlines()
        self.assertEqual(changed, ['Cargo.lock', 'Cargo.toml', 'tools/pack-evaluation/Cargo.lock'])
        self.assertEqual(self.git('tag'), '')
        self.assertIn('Generated release notes preview', json.loads(self.state.read_text())['bodies'][0])
        self.checkout_main()
        retry = self.prepare('v0.3.2')
        self.assertEqual(retry.returncode, 0, retry.stderr)
        self.assertIn('Reusing preparation PR', retry.stdout)
        self.assertEqual(self.git('rev-parse', 'HEAD').strip(), commit)
        self.assertEqual(len(json.loads(self.state.read_text())['bodies']), 1)

    def test_recovers_branch_push_when_pr_creation_was_interrupted(self):
        self.assertEqual(self.prepare().returncode, 0)
        data = json.loads(self.state.read_text())
        data['existing'] = []
        self.state.write_text(json.dumps(data))
        self.checkout_main()
        result = self.prepare()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(json.loads(self.state.read_text())['bodies']), 2)

    def test_conflicting_pr_and_published_tag_fail_before_branch_creation(self):
        data = json.loads(self.state.read_text())
        data['open'] = [{'headRefName':'chore/release-v0.4.0','url':'https://example.test/pr/2'}]
        self.state.write_text(json.dumps(data))
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(self.git('branch', '--show-current').strip(), 'main')
        data['open'] = []
        self.state.write_text(json.dumps(data))
        self.git('tag', 'v0.3.2')
        self.git('push', 'origin', 'v0.3.2')
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(json.loads(self.state.read_text())['bodies'], [])

    def test_stale_branch_is_preserved(self):
        self.assertEqual(self.prepare().returncode, 0)
        original = self.git('rev-parse', 'HEAD').strip()
        self.checkout_main()
        (self.repo / 'new-file').write_text('new main work')
        self.commit('new main work')
        self.git('push', 'origin', 'main')
        self.assertNotEqual(self.prepare().returncode, 0)
        remote = self.git('ls-remote', 'origin', 'refs/heads/chore/release-v0.3.2').split()[0]
        self.assertEqual(remote, original)


    def test_custom_branch_and_closed_pr_are_not_rewritten(self):
        self.assertEqual(self.prepare().returncode, 0)
        (self.repo / 'custom.txt').write_text('preserve custom work')
        self.commit('custom release work')
        self.git('push', 'origin', 'HEAD:refs/heads/chore/release-v0.3.2')
        original = self.git('rev-parse', 'HEAD').strip()
        self.checkout_main()
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(self.git('ls-remote', 'origin', 'refs/heads/chore/release-v0.3.2').split()[0], original)
        self.checkout_main()
        data = json.loads(self.state.read_text())
        data['existing'][0]['state'] = 'CLOSED'
        self.state.write_text(json.dumps(data))
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(len(json.loads(self.state.read_text())['bodies']), 1)

    def test_already_aligned_source_does_not_open_a_pr_or_tag(self):
        for name in ['Cargo.toml', 'Cargo.lock', 'tools/pack-evaluation/Cargo.lock']:
            path = self.repo / name
            path.write_text(path.read_text().replace('0.3.1', '0.3.2'))
        self.commit('already aligned')
        self.git('push', 'origin', 'main')
        result = self.prepare()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('no release preparation PR is needed', result.stdout)
        self.assertEqual(json.loads(self.state.read_text())['bodies'], [])
        self.assertEqual(self.git('tag'), '')


    def test_amended_dependency_change_with_generated_subject_is_preserved(self):
        self.assertEqual(self.prepare().returncode, 0)
        manifest = self.repo / 'Cargo.toml'
        manifest.write_text(manifest.read_text() + '\n[dependencies]\ncustom = "99"\n')
        self.git('add', 'Cargo.toml')
        self.git('-c', 'core.hooksPath=/dev/null', 'commit', '--amend', '--no-edit')
        self.git('push', '--force-with-lease', 'origin', 'HEAD:refs/heads/chore/release-v0.3.2')
        original = self.git('rev-parse', 'HEAD').strip()
        data = json.loads(self.state.read_text())
        data['existing'] = []
        self.state.write_text(json.dumps(data))
        self.checkout_main()
        result = self.prepare()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.git('ls-remote', 'origin', 'refs/heads/chore/release-v0.3.2').split()[0], original)
        self.assertEqual(len(json.loads(self.state.read_text())['bodies']), 1)


if __name__ == '__main__':
    unittest.main()
