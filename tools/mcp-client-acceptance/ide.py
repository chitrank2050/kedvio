#!/usr/bin/env python3
"""Prepare and inspect synthetic IDE sessions without approving native permissions."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import secrets
import signal
import socket
import subprocess
import tempfile
import time

from ide_probe import PROBE

APPS = {'cursor': 'Cursor', 'windsurf': 'Windsurf', 'devin': 'Devin', 'vscode': 'Visual Studio Code', 'antigravity': 'Antigravity IDE'}
PROFILES = {'cursor': 'Cursor', 'windsurf': 'Windsurf', 'devin': 'Devin', 'vscode': 'Code', 'antigravity': 'Antigravity IDE'}
SOURCE = 'pub fn acceptance_core() -> usize { 42 }\n'
DATA = '[{"nested":{"value":null},"text":"true"}]\n'
SECRET = 'sk-ant-' + 'x' * 80


def environment(case):
    """Do not inherit provider credentials into an isolated editor."""
    env = {k: os.environ[k] for k in ('PATH', 'SHELL', 'TMPDIR', 'LANG', 'USER', 'LOGNAME') if k in os.environ}
    home = str(case / 'home')
    env.update(HOME=home, KEDVIO_ROOT=str(case / 'state'), COPILOT_HOME=home + '/.copilot',
               XDG_CONFIG_HOME=home + '/.config', XDG_CACHE_HOME=home + '/.cache',
               XDG_DATA_HOME=home + '/.local/share')
    return env


def validate_probe(report, nonce, expected_home):
    """Reject stale, partial, cancelled and semantically incorrect results."""
    if report.get('nonce') != nonce or report.get('status') != 'completed':
        raise ValueError('Probe is stale, incomplete or unsupported; native acceptance remains pending')
    if report.get('runtimeHome') != str(expected_home):
        raise ValueError('Probe did not run with the expected isolated home')
    checks = report.get('checks', {})
    for name in ('outline', 'pack', 'map', 'parent_escape', 'symlink', 'budget'):
        if name not in checks:
            raise ValueError('Missing tool result: ' + name)
        if checks[name].get('returned') is not True:
            raise ValueError('Tool did not return normally: ' + name)
    if 'acceptance_core' not in checks['outline']['text'] or 'lib.rs' not in checks['map']['text']:
        raise ValueError('Unexpected outline/map result')
    bundle = {row['path']: row['content'] for row in json.loads(checks['pack']['text'])}
    if set(bundle) != {'lib.rs', 'data.json', 'credentials.txt'}:
        raise ValueError('Pack included unexpected paths, including a possible symlink escape')
    if bundle.get('data.json') != DATA or bundle.get('lib.rs') != SOURCE:
        raise ValueError('Pack lost original synthetic values or source')
    if SECRET in checks['pack']['text'] or '[REDACTED_SECRET]' not in bundle.get('credentials.txt', ''):
        raise ValueError('Synthetic credential was not redacted')
    for name, expected in [('parent_escape', 'access denied'), ('symlink', 'access denied'),
                           ('budget', 'estimated token budget exceeded')]:
        if expected not in checks[name]['text'] or 'SENSITIVE_OUTSIDE_SENTINEL' in checks[name]['text']:
            raise ValueError('Expected explicit server rejection: ' + name)


def prepare(client, prefix):
    """Stage through ClientAdapter using an explicitly installed binary."""
    prefix = prefix.resolve(strict=True)
    binary, metadata = prefix / 'bin/kedvio', prefix / '.crates2.json'
    if not binary.is_file() or not metadata.is_file():
        raise ValueError('A separate cargo install prefix with metadata is required')
    app = Path('/Applications') / (APPS[client] + '.app')
    info = plistlib.loads((app / 'Contents/Info.plist').read_bytes())
    case = Path(tempfile.mkdtemp(prefix='kedvio-ide-' + client + '-', dir='/private/tmp'))
    work = case / 'workspace with spaces'
    work.mkdir()
    (work / 'lib.rs').write_text(SOURCE)
    (work / 'data.json').write_text(DATA)
    (work / 'credentials.txt').write_text('api_key = "' + SECRET + '"\n')
    (case / 'outside.rs').write_text('pub fn SENSITIVE_OUTSIDE_SENTINEL() {}\n')
    (work / 'escape.rs').symlink_to(case / 'outside.rs')
    user = case / 'home/Library/Application Support' / PROFILES[client]
    (user / 'User').mkdir(parents=True)
    (user / 'User/settings.json').write_text(json.dumps({
        'telemetry.telemetryLevel': 'off', 'update.mode': 'none',
        'extensions.autoUpdate': False, 'extensions.autoCheckUpdates': False,
        'workbench.startupEditor': 'none', 'chat.mcp.autostart': 'never',
        'chat.mcp.discovery.enabled': {k: False for k in (
            'claude-desktop', 'copilot', 'cursor-global', 'cursor-workspace', 'windsurf')},
    }, indent=2))
    # Unix socket names have a short platform limit; keep the CLI profile path short.
    profile = case / 'profile'
    profile.symlink_to(user, target_is_directory=True)
    extension = case / 'probe-extension'
    extension.mkdir()
    (extension / 'extension.cjs').write_text(PROBE)
    (extension / 'package.json').write_text(json.dumps({
        'name': 'kedvio-acceptance', 'publisher': 'kedvio-local-test', 'version': '0.0.0',
        'private': True, 'engines': {'vscode': '^1.90.0'}, 'main': './extension.cjs',
        'activationEvents': ['onStartupFinished'], 'contributes': {'commands': [{
            'command': 'kedvioAcceptance.run', 'title': 'Kedvio Acceptance: Run Checks'}]},
    }))
    subprocess.run([str(binary), 'mcp', 'connect', '--client', client, '--root', str(work)],
                   env=environment(case), check=True, capture_output=True, timeout=15)
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    record = {'client': client, 'nonce': secrets.token_hex(16), 'case': str(case),
              'binary': str(binary), 'user_data': str(profile), 'port': port,
              'app_version': info['CFBundleShortVersionString'],
              'executable': str(app / 'Contents/MacOS' / info['CFBundleExecutable']),
              'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'install_metadata_sha256': hashlib.sha256(metadata.read_bytes()).hexdigest()}
    (case / 'case.json').write_text(json.dumps(record, indent=2))
    return case


def load_case(path):
    path = path.resolve(strict=True)
    if path.parent != Path('/private/tmp') or not path.name.startswith('kedvio-ide-'):
        raise ValueError('Only tool-created temporary cases are supported')
    if (path / 'case.json').is_symlink():
        raise ValueError('Case metadata must not be a symlink')
    record = json.loads((path / 'case.json').read_text())
    if record.get('client') not in APPS or record.get('case') != str(path):
        raise ValueError('Invalid case identity')
    app = Path('/Applications') / (APPS[record['client']] + '.app')
    info = plistlib.loads((app / 'Contents/Info.plist').read_bytes())
    expected = path / 'home/Library/Application Support' / PROFILES[record['client']]
    profile = path / 'profile'
    if (record.get('user_data') != str(profile) or not profile.is_symlink()
            or profile.resolve(strict=True) != expected.resolve(strict=True)
            or record.get('executable') != str(app / 'Contents/MacOS' / info['CFBundleExecutable'])):
        raise ValueError('Case no longer targets the isolated profile and installed application')
    return path, record


def owns_process(record, command, started):
    """Determine whether a process still belongs to this disposable case."""
    argv = record['argv']
    if not argv or argv.count('--user-data-dir') != 1:
        return False
    index = argv.index('--user-data-dir')
    return (index + 1 < len(argv) and argv[index + 1] == record['user_data']
            and command == ' '.join(argv) and started == record['started']
            and argv[0] == record['executable'])


def process_identity(pid):
    """Read only one PID's start time and command, with stable date formatting."""
    result = subprocess.run(['ps', '-ww', '-p', str(pid), '-o', 'lstart=,command='],
                            capture_output=True, text=True, check=False,
                            env={**os.environ, 'LC_ALL': 'C'})
    if result.returncode != 0:
        return None
    fields = result.stdout.strip().split(None, 5)
    if len(fields) != 6:
        raise ValueError('Cannot establish process identity')
    return fields[5], ' '.join(fields[:5])


def matching_processes(argv):
    """Find only exact complete command matches, never a profile-path substring."""
    result = subprocess.run(['ps', '-ww', '-axo', 'pid=,command='],
                            capture_output=True, text=True, check=True,
                            env={**os.environ, 'LC_ALL': 'C'})
    expected = ' '.join(argv)
    matches = []
    for line in result.stdout.splitlines():
        fields = line.strip().split(None, 1)
        if len(fields) == 2 and fields[0].isdigit() and fields[1] == expected:
            matches.append(int(fields[0]))
    return matches


def launch_editor(case, record, argv, method='direct'):
    """Launch an explicitly selected isolated route without claiming workbench readiness."""
    env = environment(case)
    if method == 'direct':
        with (case / 'editor.log').open('w') as log:
            return subprocess.Popen(argv, env=env, stdout=log, stderr=log,
                                    start_new_session=True).pid
    if method != 'macos-new-instance' or record['client'] != 'vscode':
        raise ValueError('The macOS new-instance option currently supports only VS Code')
    app = Path(record['executable']).parents[2]
    command = ['open', '-n', '-a', str(app), '--stdout', str(case / 'editor.log'),
               '--stderr', str(case / 'editor-stderr.log')]
    # LaunchServices does not inherit the subprocess environment like direct exec.
    # Clear parent variables and common provider variables rather than forwarding secrets.
    provider_keys = {'ANTHROPIC_API_KEY', 'OPENAI_API_KEY', 'GOOGLE_API_KEY',
                     'GEMINI_API_KEY', 'GH_TOKEN', 'GITHUB_TOKEN'}
    for key in sorted(set(os.environ) | set(env) | provider_keys):
        command.extend(['--env', key + '=' + env.get(key, '')])
    command.extend(['--args', *argv[1:]])
    # Keep the native opener in the OS user context; --env isolates the editor itself.
    opener_keys = ('PATH', 'HOME', 'SHELL', 'TMPDIR', 'LANG', 'USER', 'LOGNAME',
                   '__CF_USER_TEXT_ENCODING', '__CFBundleIdentifier', 'COMMAND_MODE', 'SECURITYSESSIONID')
    opener_env = {key: os.environ[key] for key in opener_keys if key in os.environ}
    subprocess.run(command, env=opener_env, check=True, capture_output=True, text=True, timeout=15)
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        matches = matching_processes(argv)
        if len(matches) > 1:
            raise ValueError('Ambiguous editor process identity; refusing to claim a PID')
        if matches:
            return matches[0]
        time.sleep(0.05)
    raise ValueError('Cannot establish the newly launched editor process identity')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['prepare', 'launch', 'collect', 'stop'])
    parser.add_argument('--client', choices=list(APPS))
    parser.add_argument('--install-prefix', type=Path)
    parser.add_argument('--case', type=Path)
    parser.add_argument('--launch-method', choices=['direct', 'macos-new-instance'], default='direct',
                        help='Explicit launch route; neither route certifies workbench readiness')
    args = parser.parse_args()
    if args.action == 'prepare':
        if not args.client or not args.install_prefix:
            parser.error('prepare requires --client and --install-prefix')
        print(prepare(args.client, args.install_prefix))
        return
    if not args.case:
        parser.error('this action requires --case')
    case, record = load_case(args.case)
    if args.action == 'launch':
        if 'pid' in record and process_identity(record['pid']) is not None:
            raise ValueError('Recorded PID is still live; refusing to launch another session')
        record['nonce'] = secrets.token_hex(16)
        (case / 'probe.json').unlink(missing_ok=True)
        (case / 'case.json').write_text(json.dumps(record, indent=2))
        argv = [record['executable'], '--user-data-dir', record['user_data'],
                '--extensions-dir', str(case / 'extensions'),
                '--extensionDevelopmentPath=' + str(case / 'probe-extension'),
                '--new-window', '--skip-welcome', '--skip-release-notes',
                '--remote-debugging-address=127.0.0.1',
                '--remote-debugging-port=' + str(record['port']), str(case / 'workspace with spaces')]
        if record['client'] == 'devin':
            argv[1:1] = ['--shared-data-dir', str(case / 'shared-data')]
        pid = launch_editor(case, record, argv, args.launch_method)
        record['pid'] = pid
        record['launch_method'] = args.launch_method
        identity = process_identity(pid)
        if identity is None or identity[0] != ' '.join(argv):
            raise ValueError('Editor exited before process identity could be recorded')
        record['argv'], record['started'] = argv, identity[1]
        (case / 'case.json').write_text(json.dumps(record, indent=2))
        print(json.dumps({'pid': pid, 'cdp_port': record['port'], 'case': str(case)}))
    elif args.action == 'collect':
        result = json.loads((case / 'probe.json').read_text())
        validate_probe(result, record['nonce'], case / 'home')
        print(json.dumps({'api_probe': 'pass', 'client': record['client'], 'version': record['app_version'],
                          'scope': 'global tool API; native UI and model-driven chat need separate evidence'}))
    else:
        subprocess.run([record['binary'], 'mcp', 'disconnect', '--client', record['client']],
                       env=environment(case), check=True, timeout=15)
        if 'pid' in record:
            identity = process_identity(record['pid'])
            if identity is not None:
                if not owns_process(record, identity[0], identity[1]):
                    raise ValueError('PID no longer identifies the owned editor; refusing termination')
                os.kill(record['pid'], signal.SIGTERM)
        print('Managed entry removed; termination requested only for the owned editor')


if __name__ == '__main__':
    main()
