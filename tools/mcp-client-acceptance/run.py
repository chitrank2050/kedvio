#!/usr/bin/env python3
"""Exercise a fresh candidate against isolated client homes; never touch real settings."""
import argparse
import datetime
import hashlib
import json
import os
import pathlib
import plistlib
import re
import shutil
import subprocess
import tempfile
import tomllib


def execute(command, env, cwd):
    result = subprocess.run(command, env=env, cwd=cwd, capture_output=True, timeout=15)
    assert result.returncode == 0, (command[1:3], result.stderr.decode(errors='replace')[:300])
    return result.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--install-prefix', type=pathlib.Path, required=True)
    parser.add_argument('--report', type=pathlib.Path, required=True)
    args = parser.parse_args()
    prefix = args.install_prefix.resolve(strict=True)
    binary = prefix / 'bin/kedvio'
    metadata = prefix / '.crates2.json'
    assert binary.is_file() and metadata.is_file()
    capture = pathlib.Path(tempfile.mkdtemp(prefix='kedvio-client-acceptance-', dir='/private/tmp'))
    report = {'schema': 1, 'date': datetime.datetime.now(datetime.timezone.utc).isoformat(),
              'binary': str(binary), 'binary_bytes': binary.stat().st_size, 'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'install_metadata_sha256': hashlib.sha256(metadata.read_bytes()).hexdigest(),
              'clients': {}, 'result': 'pending'}
    locations = {
        'cursor': '.cursor/mcp.json', 'windsurf': '.codeium/windsurf/mcp_config.json',
        'devin': '.config/devin/mcp_config.json',
        'antigravity': '.gemini/config/mcp_config.json',
        'vscode': 'Library/Application Support/Code/User/mcp.json',
        'claude-desktop': 'Library/Application Support/Claude/claude_desktop_config.json',
        'claude': '.claude.json', 'codex': '.codex/config.toml',
        'opencode': '.config/opencode/opencode.json',
    }
    report['editor_availability'] = {}
    for name, bundle in [('cursor', 'Cursor'), ('windsurf', 'Windsurf'),
                         ('devin', 'Devin'), ('antigravity', 'Antigravity IDE'), ('vscode', 'Visual Studio Code'), ('claude-desktop', 'Claude')]:
        info = pathlib.Path('/Applications') / (bundle + '.app') / 'Contents/Info.plist'
        if info.is_file():
            with info.open('rb') as stream:
                version = plistlib.load(stream).get('CFBundleShortVersionString', 'unknown')
            report['editor_availability'][name] = {'installed': True, 'version': version,
                                                   'interactive_acceptance': 'pending'}
        else:
            report['editor_availability'][name] = {'installed': False, 'interactive_acceptance': 'pending'}
    codex = shutil.which('codex')
    for client, location in locations.items():
        home = capture / client / 'home'
        home.mkdir(parents=True)
        state = capture / client / 'state'
        root = capture / client / 'workspace with spaces'
        root.mkdir()
        (root / 'lib.rs').write_text('pub fn synthetic() {}\n')
        env = {**os.environ, 'HOME': str(home), 'KEDVIO_ROOT': str(state),
               'CODEX_HOME': str(home / '.codex'), 'CLAUDE_CONFIG_DIR': str(home),
               'OPENCODE_CONFIG_DIR': str(home / '.config/opencode'), 'XDG_CONFIG_HOME': str(home / '.config'),
               'XDG_CACHE_HOME': str(home / '.cache'), 'XDG_DATA_HOME': str(home / '.local/share')}
        report['version'] = execute([str(binary), '--version'], env, root).decode().strip()
        def kedvio(*arguments):
            return execute([str(binary), *arguments], env, root)
        kedvio('mcp', 'connect', '--client', client, '--root', str(root))
        path = home / location
        raw = path.read_text()
        values = tomllib.loads(raw) if client == 'codex' else json.loads(raw)
        section = {'codex': 'mcp_servers', 'opencode': 'mcp', 'vscode': 'servers'}.get(client, 'mcpServers')
        entry = values[section]['kedvio']
        if client == 'opencode':
            assert entry['command'][0] == str(binary)
            assert '--root' in entry['command'] and str(root) in entry['command']
        else:
            assert entry['command'] == str(binary)
            assert '--root' in entry['args'] and str(root) in entry['args']
        kedvio('mcp', 'connect', '--client', client, '--root', str(root))
        assert path.read_text() == raw, 'repeat setup rewrote configuration'
        kedvio('mcp', 'check', 'kedvio', '--client', client)
        listed = json.loads(kedvio('mcp', 'list', '--json'))
        assert any(v['tool'] == 'kedvio' and v['status'] == 'configured' for v in listed)
        checks = {'configuration': 'pass', 'absolute_executable_explicit_roots': 'pass',
                  'idempotence': 'pass', 'local_initialize_tools_eof': 'pass',
                  'actual_editor_tool_invocation': 'pending'}
        if client == 'codex' and codex:
            native = json.loads(execute([codex, 'mcp', 'list', '--json'], env, root))
            assert any(item.get('name') == 'kedvio' for item in native)
            checks['native_cli_configuration_discovery'] = 'pass'
            checks['native_cli_version'] = execute([codex, '--version'], env, root).decode().strip()
        if client in ['claude', 'opencode']:
            native_binary = shutil.which(client)
            if native_binary:
                command = ([native_binary, '--setting-sources', 'user', 'mcp', 'list'] if client == 'claude'
                           else [native_binary, '--pure', 'mcp', 'list'])
                native = execute(command, env, root).decode(errors='replace')
                native = re.sub(r'\x1b\[[0-?]*[ -/]*[@-~]', '', native)
                assert 'kedvio' in native and re.search(r'\bconnected\b', native, re.IGNORECASE), client + ' native MCP health'
                assert 'failed' not in native.lower(), client + ' native tool discovery failure'
                checks['native_cli_mcp_health'] = 'pass'
                checks['native_cli_version'] = execute([native_binary, '--version'], env, root).decode().strip()
        kedvio('mcp', 'disconnect', '--client', client)
        values = tomllib.loads(path.read_text()) if client == 'codex' else json.loads(path.read_text())
        assert 'kedvio' not in values.get(section, {})
        checks['safe_disconnect'] = 'pass'
        assert not (state / 'metrics.jsonl').exists()
        assert not list(state.glob('*consent*'))
        checks['no_metrics_consent_or_observations'] = 'pass'
        report['clients'][client] = checks
    report['result'] = 'configuration_and_protocol_pass'
    report['limitations'] = ('Synthetic homes and local handshake probes; Codex native list is configuration discovery only; Claude Code/OpenCode native health is connection/discovery evidence, not model tool invocation. '
                             'No real-editor reload, trust approval, tool invocation or official release-artifact acceptance is claimed. '
                             'See editor_availability and the consolidated IDE matrix for current availability and separate native evidence.')
    args.report.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({'result': report['result'], 'report': str(args.report), 'capture_root': str(capture)}))


if __name__ == '__main__':
    main()
