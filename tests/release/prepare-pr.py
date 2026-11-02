"""Exercise preparation against a local bare remote and a fake GitHub CLI, without network."""
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import textwrap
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
    existing = data['existing']
    if '--base' in args:
        existing = [pr for pr in existing if pr.get('baseRefName') == args[args.index('--base')+1]]
    print(json.dumps(existing))
elif args[:2] == ['pr', 'create']:
    print('GraphQL: Resource not accessible by integration (repository.defaultBranchRef)', file=sys.stderr)
    sys.exit(1)
elif args[:3] == ['api', '--method', 'POST']:
    assert 'repos/{owner}/{repo}/pulls' in args
    if data.get('deny_create'):
        print('fixture PR permission failure', file=sys.stderr)
        sys.exit(23)
    fields = [args[i+1] for i, arg in enumerate(args[:-1]) if arg == '-f']
    assert 'base=main' in fields and 'head=chore/release-v0.3.2' in fields
    body_arg = args[args.index('-F')+1]
    assert body_arg.startswith('body=@')
    body = pathlib.Path(body_arg[len('body=@'):]).read_text()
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
        self.state.write_text(json.dumps({'existing': [], 'bodies': []}))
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

    def test_creates_pr_and_refuses_to_touch_an_existing_branch(self):
        result = self.prepare()
        self.assertEqual(result.returncode, 0, result.stderr)
        commit = self.git('rev-parse', 'HEAD').strip()
        self.assertEqual(self.git('diff', '--name-only', 'origin/main', 'HEAD').splitlines(),
                         ['Cargo.lock', 'Cargo.toml', 'tools/pack-evaluation/Cargo.lock'])
        self.assertIn('Generated release notes preview', json.loads(self.state.read_text())['bodies'][0])
        self.git('switch', 'main')
        retry = self.prepare()
        self.assertNotEqual(retry.returncode, 0)
        self.assertIn('already exists', retry.stderr)
        self.assertEqual(self.git('ls-remote', 'origin', 'refs/heads/chore/release-v0.3.2').split()[0], commit)
        self.assertEqual(len(json.loads(self.state.read_text())['bodies']), 1)
        self.assertEqual(self.git('tag'), '')

    def test_rest_failure_is_reported_without_losing_the_prepared_branch(self):
        data = json.loads(self.state.read_text())
        data['deny_create'] = True
        self.state.write_text(json.dumps(data))
        result = self.prepare()
        self.assertEqual(result.returncode, 23, result.stderr)
        self.assertIn('fixture PR permission failure', result.stderr)
        head = self.git('rev-parse', 'HEAD').strip()
        self.assertEqual(self.git('ls-remote', 'origin', 'refs/heads/chore/release-v0.3.2').split()[0], head)
        self.assertEqual(json.loads(self.state.read_text())['bodies'], [])
        self.assertEqual(self.git('tag'), '')

    def test_existing_pr_or_published_tag_aborts_before_branch_creation(self):
        data = json.loads(self.state.read_text())
        data['existing'] = [{'url': 'https://example.test/pr/1', 'baseRefName': 'maintenance'}]
        self.state.write_text(json.dumps(data))
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(self.git('branch', '--show-current').strip(), 'main')
        data['existing'] = []
        self.state.write_text(json.dumps(data))
        self.git('tag', 'v0.3.2')
        self.git('push', 'origin', 'v0.3.2')
        self.assertNotEqual(self.prepare().returncode, 0)
        self.assertEqual(json.loads(self.state.read_text())['bodies'], [])

    def test_workflow_preserves_preparation_failure_through_summary_tee(self):
        workflow = (ROOT / '.github/workflows/prepare-release.yml').read_text()
        step = workflow.split('      - name: Create preparation PR\n', 1)[1]
        script = textwrap.dedent(step.split('        run: |\n', 1)[1])
        script = script.replace('GH_TOKEN="$RELEASE_GIT_TOKEN" gh auth setup-git', ':')
        command = 'bash scripts/release/prepare-pr.sh "$INPUT_VERSION" "$RUNNER_TEMP/release-preview.md"'
        self.assertIn(command, script)
        script = script.replace(command, 'bash -c "exit 7"')
        env = dict(self.env, GITHUB_STEP_SUMMARY=str(self.directory / 'summary'))
        result = subprocess.run(['bash', '-e', '-c', script], env=env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 7, result.stderr)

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


if __name__ == '__main__':
    unittest.main()
