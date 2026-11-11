#!/usr/bin/env python3
"""Validate a fresh installed MCP binary using only isolated synthetic data and stdio."""
import argparse
import datetime
import hashlib
import json
import os
import pathlib
import select
import signal
import statistics
import subprocess
import tempfile
import time

from archive_install import install_archive
from snapshot_contract import check_snapshot_contract


class Session:
    def __init__(self, binary, root, state, artifact=None):
        command = [str(binary), '--verbose', 'serve', '--mcp', '--root', str(root)]
        if artifact:
            command += ['--artifact-id', artifact]
        self.process = subprocess.Popen(command, env={**os.environ, 'KEDVIO_ROOT': str(state)},
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, bufsize=0)
        self.buffer = bytearray()
        self.sequence = 0

    def send(self, message):
        self.process.stdin.write(json.dumps(message).encode() + b'\n')
        self.process.stdin.flush()

    def receive(self, timeout=4):
        deadline = time.monotonic() + timeout
        while b'\n' not in self.buffer:
            remaining = deadline - time.monotonic()
            assert remaining > 0 and select.select([self.process.stdout], [], [], remaining)[0], 'MCP response timeout'
            chunk = os.read(self.process.stdout.fileno(), 8192)
            assert chunk, 'unexpected MCP EOF'
            self.buffer.extend(chunk)
            assert len(self.buffer) <= 2 * 1024 * 1024, 'encoded MCP response exceeded cap'
        line, _, rest = self.buffer.partition(b'\n')
        self.buffer = bytearray(rest)
        return json.loads(line)

    def initialize(self):
        self.send({'jsonrpc': '2.0', 'id': 'init', 'method': 'initialize', 'params': {
            'protocolVersion': '2025-11-25', 'capabilities': {},
            'clientInfo': {'name': 'kedvio-local-acceptance', 'version': '1'}}})
        assert self.receive()['result']['protocolVersion'] == '2025-11-25'
        self.send({'jsonrpc': '2.0', 'method': 'notifications/initialized'})

    def request(self, method, params=None):
        self.sequence += 1
        request_id = self.sequence
        self.send({'jsonrpc': '2.0', 'id': request_id, 'method': method, 'params': params or {}})
        response = self.receive()
        assert response['id'] == request_id
        return response

    def tool(self, name, arguments):
        return self.request('tools/call', {'name': name, 'arguments': arguments})

    def close(self, keep_stdin=False):
        if not keep_stdin:
            self.process.stdin.close()
        assert self.process.wait(timeout=3) == 0
        if keep_stdin:
            self.process.stdin.close()
        self.process.stdout.close()
        self.process.stderr.close()

    def kill(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=3)
        for stream in [self.process.stdin, self.process.stdout, self.process.stderr]:
            if stream and not stream.closed:
                stream.close()


def run(binary, args, env):
    return subprocess.run([str(binary), *args], env=env, capture_output=True,
                          check=True, timeout=10).stdout


def rss(pid):
    return int(subprocess.check_output(['ps', '-o', 'rss=', '-p', str(pid)]).strip()) * 1024


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('--install-prefix', type=pathlib.Path)
    source.add_argument('--archive', type=pathlib.Path, help='Trusted release archive; installs into a fresh temporary prefix')
    parser.add_argument('--archive-checksum', type=pathlib.Path)
    parser.add_argument('--expected-version', help='Required for archives, for example 0.3.2')
    parser.add_argument('--stable-kedvio', type=pathlib.Path, required=True)
    parser.add_argument('--report', type=pathlib.Path, required=True)
    args = parser.parse_args()
    if args.archive:
        if not args.archive_checksum or not args.expected_version:
            parser.error('--archive requires --archive-checksum and --expected-version')
        prefix, installation = install_archive(args.archive, args.archive_checksum)
    else:
        if args.archive_checksum or args.expected_version:
            parser.error('Archive verification flags require --archive')
        prefix = args.install_prefix.resolve(strict=True)
        assert (prefix / '.crates2.json').is_file()
        installation = {'kind': 'cargo_install', 'metadata_sha256': hashlib.sha256(
            (prefix / '.crates2.json').read_bytes()).hexdigest()}
    binary = prefix / 'bin' / 'kedvio'
    assert binary.is_file()
    stable = args.stable_kedvio.resolve(strict=True)
    capture = pathlib.Path(tempfile.mkdtemp(prefix='kedvio-mcp-acceptance-', dir='/private/tmp'))
    root = capture / 'workspace'
    root.mkdir()
    state = capture / 'fresh-state'
    env = {**os.environ, 'KEDVIO_ROOT': str(state)}
    token = 'sk-ant-' + 'q' * 80
    (root / 'lib.rs').write_text('pub fn core() {}\nconst API_KEY: &str = "' + token + '";\n')
    (root / 'main.rs').write_text('use crate::lib::core;\npub fn main() { core(); }\n')
    (root / 'data.json').write_text('[{"nested":{"value":null},"text":"true"}]\n')
    report = {'schema': 1, 'date': datetime.datetime.now(datetime.timezone.utc).isoformat(),
              'binary': str(binary), 'version': run(binary, ['--version'], env).decode().strip(),
              'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'installation': installation,
              'installation_metadata_sha256': installation.get('metadata_sha256'),
              'binary_bytes': binary.stat().st_size, 'stable_binary_bytes': stable.stat().st_size,
              'stable_binary_sha256': hashlib.sha256(stable.read_bytes()).hexdigest(),
              'checks': {}, 'limits': {'input_bytes': 65536, 'encoded_output_bytes': 2097152,
                                      'pending_requests': 8, 'active_workers': 1}}
    if args.expected_version:
        assert report['version'] == 'kedvio ' + args.expected_version, 'packaged executable version mismatch'
    report['companion_snapshot_contract'] = check_snapshot_contract(binary, capture / 'snapshot-contract')
    # Compare unchanged behavior on ordinary source; credential syntax has an
    # intentional preservation correction covered by the scoped MCP checks.
    credential_source = (root / 'lib.rs').read_text()
    (root / 'lib.rs').write_text('pub fn core() {}\n')
    for name, command in [
        ('outline', ['outline', str(root / 'main.rs')]),
        ('pack', ['pack', str(root), '--format', 'json']),
        ('map', ['map', str(root), '--max-tokens', '500']),
        ('savings', ['savings', '--json']),
    ]:
        comparison_env = {**env, 'KEDVIO_ROOT': str(capture / 'baseline-state')}
        assert run(binary, command, comparison_env) == run(stable, command, comparison_env), name + ' stable regression'
        report['checks']['stable_' + name] = 'pass'
    (root / 'lib.rs').write_text(credential_source)
    samples = []
    parent_rss = []
    for _ in range(5):
        session = Session(binary, root, state)
        try:
            start = time.monotonic()
            session.initialize()
            samples.append(time.monotonic() - start)
            parent_rss.append(rss(session.process.pid))
            tools = session.request('tools/list')['result']['tools']
            assert {t['name'] for t in tools} == {'kedvio_outline', 'kedvio_pack', 'kedvio_map'}
            for name, arguments in [('kedvio_outline', {'path': 'lib.rs'}),
                                    ('kedvio_pack', {'format': 'json'}), ('kedvio_map', {})]:
                response = session.tool(name, arguments)
                assert not response['result'].get('isError'), response
                text = response['result']['content'][0]['text']
                assert token not in text and 'lib.rs' in text
                if name == 'kedvio_pack':
                    files = json.loads(text)
                    data = next(f['content'] for f in files if f['path'] == 'data.json')
                    assert data == (root / 'data.json').read_text(), 'data format was transformed'
            denied = session.tool('kedvio_outline', {'path': '../outside.rs'})
            assert denied['result']['isError']
            budget = session.tool('kedvio_pack', {'max_tokens': 1})
            assert budget['result']['isError']
            session.process.stdin.write(b'not-json\n')
            session.process.stdin.flush()
            assert session.receive()['error']['code'] == -32700
            session.process.stdin.write(b'x' * 70000 + b'\n')
            session.process.stdin.flush()
            assert session.receive()['error']['code'] == -32600
            assert session.request('ping')['result'] == {}
            assert not state.exists(), 'serve created application state or telemetry'
            session.close()
        finally:
            session.kill()
    report['initialize_seconds'] = {'samples': samples, 'median': statistics.median(samples)}
    report['parent_idle_rss_bytes'] = {'samples': parent_rss, 'maximum': max(parent_rss)}
    report['checks']['tools_redaction_original_data_errors_framing_stdout_purity'] = 'pass'
    report['checks']['no_implicit_expand_or_app_state'] = 'pass'
    artifact_store = state / 'artifacts'
    artifact_store.mkdir(parents=True, mode=0o755)
    content = 'api_key="' + token + '"\n'
    artifact_id = hashlib.sha256(content.encode()).hexdigest()
    artifact_path = artifact_store / (artifact_id + '.log')
    artifact_path.write_text(content)
    artifact_path.chmod(0o600)
    session = Session(binary, root, state, artifact_id)
    try:
        session.initialize()
        assert len(session.request('tools/list')['result']['tools']) == 4
        expanded = session.tool('kedvio_expand', {'artifact_id': artifact_id})
        assert not expanded['result'].get('isError') and token not in json.dumps(expanded)
        denied = session.tool('kedvio_expand', {'artifact_id': 'b' * 64})
        assert denied['result']['isError']
        artifact_path.write_text('PRIVATE_TAMPER_SENTINEL')
        tampered = session.tool('kedvio_expand', {'artifact_id': artifact_id})
        assert tampered['result']['isError'] and 'PRIVATE_TAMPER_SENTINEL' not in json.dumps(tampered)
        session.close()
    finally:
        session.kill()
    report['checks']['separate_artifact_grants_redaction_and_integrity'] = 'pass'
    heavy = 'pub fn repeated() { let x = 1; }\n' * 7000
    for index in range(16):
        (root / ('heavy' + str(index) + '.rs')).write_text(heavy)
    worker_samples = []
    for stop in ['cancel', 'eof', 'terminate']:
        session = Session(binary, root, state)
        try:
            session.initialize()
            session.send({'jsonrpc': '2.0', 'id': 'active', 'method': 'tools/call',
                          'params': {'name': 'kedvio_map', 'arguments': {}}})
            assert select.select([session.process.stderr], [], [], 3)[0]
            line = session.process.stderr.readline().decode().strip()
            pid = int(line.removeprefix('MCP worker started pid='))
            assert alive(pid)
            worker_samples.append(rss(pid))
            start = time.monotonic()
            if stop == 'cancel':
                session.send({'jsonrpc': '2.0', 'method': 'notifications/cancelled',
                              'params': {'requestId': 'active', 'reason': 'local acceptance'}})
            elif stop == 'terminate':
                session.process.send_signal(signal.SIGTERM)
            else:
                session.process.stdin.close()
            while alive(pid):
                assert time.monotonic() - start < 2, 'worker was not reaped'
                time.sleep(0.01)
            if stop == 'cancel':
                session.send({'jsonrpc': '2.0', 'id': 'after', 'method': 'ping'})
                while session.receive()['id'] != 'after':
                    pass
                session.close()
            elif stop == 'terminate':
                session.close(keep_stdin=True)
            else:
                assert session.process.wait(timeout=3) == 0
            report['checks']['active_worker_' + stop] = 'pass'
        finally:
            session.kill()
    report['worker_start_rss_bytes'] = {'samples': worker_samples, 'maximum': max(worker_samples),
                                        'scope': 'startup samples, not peak-memory bounds'}
    report['limitations'] = 'single Mac; synthetic stdio peer; editor configuration/permission/reload compatibility and real-provider billing are not claimed; OS RSS samples are not peak-memory guarantees'
    report['result'] = 'pass'
    args.report.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({'result': 'pass', 'report': str(args.report), 'capture_root': str(capture)}))


if __name__ == '__main__':
    main()
