#!/usr/bin/env python3
"""Exercise installed clients against a loopback fixture, then verify Kedvio CLI behavior.

Uses only fresh CODEX_HOME/CLAUDE_CONFIG_DIR/KEDVIO_ROOT paths. No forwarding,
real credentials, existing conversations or persistent client configuration.
"""
import argparse
import datetime
import hashlib
import json
import os
import pathlib
import platform
import shutil
import subprocess
import tempfile
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

def claude_response(body):
    message = {
        'id': 'msg_kedvio_acceptance', 'type': 'message', 'role': 'assistant',
        'model': body.get('model', 'claude-test'), 'stop_reason': 'end_turn',
        'stop_sequence': None,
        'content': [{'type': 'text', 'text': text} for text in
                    ['KEDVIO_ACCEPTANCE_OK', 'SECOND_ACCEPTANCE_BLOCK']],
        'usage': {'input_tokens': 100, 'cache_read_input_tokens': 60,
                  'cache_creation_input_tokens': 20, 'output_tokens': 10},
    }
    events = [('message_start', {
        'type': 'message_start', 'message': {
            **message, 'content': [], 'stop_reason': None,
            'usage': {**message['usage'], 'output_tokens': 0},
        },
    })]
    for index, block in enumerate(message['content']):
        events.extend([
            ('content_block_start', {'type': 'content_block_start', 'index': index,
                                     'content_block': {'type': 'text', 'text': ''}}),
            ('content_block_delta', {'type': 'content_block_delta', 'index': index,
                                     'delta': {'type': 'text_delta', 'text': block['text']}}),
            ('content_block_stop', {'type': 'content_block_stop', 'index': index}),
        ])
    events.extend([
        ('message_delta', {'type': 'message_delta', 'delta': {
            'stop_reason': 'end_turn', 'stop_sequence': None}, 'usage': {'output_tokens': 10}}),
        ('message_stop', {'type': 'message_stop'}),
    ])
    return message, events


def codex_response(body):
    message = {
        'id': 'msg_acceptance', 'type': 'message', 'status': 'completed', 'role': 'assistant',
        'content': [{'type': 'output_text', 'text': 'KEDVIO_ACCEPTANCE_OK', 'annotations': []}],
    }
    response = {
        'id': 'resp_kedvio_acceptance', 'object': 'response', 'status': 'completed',
        'model': body.get('model', 'test'), 'output': [message],
        'usage': {'input_tokens': 150, 'input_tokens_details': {'cached_tokens': 80},
                  'output_tokens': 10, 'output_tokens_details': {'reasoning_tokens': 0},
                  'total_tokens': 160},
    }
    events = [
        {'type': 'response.created', 'response': {**response, 'status': 'in_progress', 'output': []}},
        {'type': 'response.output_item.added', 'output_index': 0,
         'item': {**message, 'status': 'in_progress', 'content': []}},
        {'type': 'response.output_text.delta', 'item_id': message['id'], 'output_index': 0,
         'content_index': 0, 'delta': 'KEDVIO_ACCEPTANCE_OK'},
        {'type': 'response.output_item.done', 'output_index': 0, 'item': message},
        {'type': 'response.completed', 'response': response},
    ]
    return response, [(event['type'], event) for event in events]


class Handler(BaseHTTPRequestHandler):
    """Non-forwarding loopback fixture; never retain request bodies or headers."""
    def log_message(self, *args):
        pass

    def do_POST(self):
        size = int(self.headers.get('Content-Length', '0'))
        if size < 0 or size > 1024 * 1024:
            self.send_error(413)
            return
        body = json.loads(self.rfile.read(size))
        if 'messages' in self.path:
            data, events = claude_response(body)
        elif 'responses' in self.path:
            data, events = codex_response(body)
        else:
            self.send_error(404)
            return
        streaming = body.get('stream', False)
        if streaming:
            payload = ''.join('event: '+name+'\ndata: '+json.dumps(event)+'\n\n'
                              for name, event in events).encode()
        else:
            payload = json.dumps(data).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'text/event-stream' if streaming else 'application/json')
        self.send_header('Content-Length', str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


def run(command, work, env, timeout=45, success=True):
    result = subprocess.run(command, cwd=work, env=env, capture_output=True, timeout=timeout)
    if success and result.returncode:
        raise RuntimeError(f"{pathlib.Path(command[0]).name} failed (exit {result.returncode}); inspect fresh capture directory")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--kedvio', type=pathlib.Path, required=True, help='Binary from the fresh installation prefix')
    parser.add_argument('--clean-install-prefix', type=pathlib.Path, required=True, help='Fresh cargo install prefix used for this acceptance run')
    parser.add_argument('--report', type=pathlib.Path, required=True)
    parser.add_argument('--stable-kedvio', type=pathlib.Path, required=True, help='Checksum-verified published v0.3.2 binary')
    args = parser.parse_args()
    kedvio = str(args.kedvio.resolve(strict=True))
    prefix = args.clean_install_prefix.resolve(strict=True)
    assert pathlib.Path(kedvio) == prefix/'bin'/'kedvio', 'test the freshly installed binary, not target/debug'
    assert (prefix/'.crates2.json').is_file(), 'expected cargo installation provenance in the fresh prefix'
    stable = str(args.stable_kedvio.resolve(strict=True))
    root = pathlib.Path(tempfile.mkdtemp(prefix='kedvio-client-acceptance-', dir='/private/tmp'))
    base = {k: v for k, v in os.environ.items() if k in ['PATH','HOME','TMPDIR','SHELL','USER','LOGNAME','LANG','TERM']}
    state = root / 'kedvio-state'
    base['KEDVIO_ROOT'] = str(state)
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f'http://127.0.0.1:{server.server_port}'
    report = {'schema': 1, 'backend': 'loopback_synthetic_usage_no_forwarding',
              'machine': f'{platform.system()} {platform.machine()}', 'os_version': platform.mac_ver()[0], 'date': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'clients': {}, 'regressions': {}}
    try:
        # Regression smoke tests run in scratch space, not in the repository or user's state.
        project = root / 'project'; project.mkdir()
        (project / 'main.rs').write_text('pub fn main() { println!("acceptance"); }\n')
        report['candidate_install'] = {
            'version': run([kedvio,'--version'],project,base).stdout.decode().strip(),
            'binary_path': kedvio,
            'binary_sha256': hashlib.sha256(pathlib.Path(kedvio).read_bytes()).hexdigest(),
            'installation_metadata_sha256': hashlib.sha256((prefix/'.crates2.json').read_bytes()).hexdigest(),
            'fresh_state': not state.exists(),
        }
        stable_version=run([stable,'--version'],project,base).stdout.decode().strip()
        assert stable_version=='kedvio 0.3.2','expected the published v0.3.2 baseline'
        report['stable_baseline']={'version':stable_version,'binary_sha256':hashlib.sha256(pathlib.Path(stable).read_bytes()).hexdigest()}
        for name, command in [
            ('outline', [kedvio,'outline',str(project/'main.rs')]),
            ('map', [kedvio,'map',str(project),'--max-tokens','500']),
            ('pack', [kedvio,'pack',str(project),'--format','json']),
        ]:
            result = run(command, project, base)
            assert result.stdout, f'{name} returned no output'
            baseline=run([stable,*command[1:]],project,base)
            assert result.stdout==baseline.stdout, f'{name} differs from published v0.3.2'
            if name == 'pack':
                assert json.loads(result.stdout), 'pack returned an empty bundle'
            report['regressions'][name] = 'pass'
        output = root/'preserved.xml'; output.write_text('PRESERVE_EXISTING_OUTPUT')
        failed = run([kedvio,'pack',str(project),'--max-tokens','1','--output',str(output)], project, base, success=False)
        assert failed.returncode and not failed.stdout and output.read_text()=='PRESERVE_EXISTING_OUTPUT'
        report['regressions']['pack_fail_closed_output_preserved'] = 'pass'
        ordinary = run([kedvio,'savings','--json'],project,base)
        assert ordinary.stdout == run([stable,'savings','--json'],project,base).stdout
        report['regressions']['ordinary_savings'] = 'pass'
        run([kedvio,'metrics','enable'], project, base)
        for client in ['codex','claude']:
            def cli(action, *extra, success=True):
                result=run([kedvio,'metrics','transcripts','--client',client,action,*map(str,extra)],project,base,success=success)
                return json.loads(result.stdout) if success and '--json' in extra else result
            assert not cli('status','--json')['enabled'], 'ordinary consent enabled transcript reads'
            home=root/client;home.mkdir();work=home/'work';work.mkdir()
            env={**base,'DISABLE_TELEMETRY':'1','DISABLE_ERROR_REPORTING':'1',
                 'CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC':'1','CLAUDE_CONFIG_DIR':str(home),
                 'ANTHROPIC_API_KEY':'acceptance-test-placeholder','ANTHROPIC_BASE_URL':url,'CODEX_HOME':str(home)}
            version=run([client,'--version'],work,env).stdout.decode().strip()
            expected_version={'codex':'codex-cli 0.160.0','claude':'2.1.285 (Claude Code)'}[client]
            assert version==expected_version, 'installed client version changed; requalify the adapter'
            if client=='claude':
                command=['claude','--bare','-p','Reply KEDVIO_ACCEPTANCE_OK','--tools','','--strict-mcp-config','--mcp-config','{"mcpServers":{}}','--setting-sources','','--session-id',str(uuid.uuid4()),'--output-format','stream-json','--verbose','--model','claude-sonnet-4-6']
                source=home/'projects'
                expected={'input':180,'read':60,'write':20,'output':10}
            else:
                command=['codex','exec','--ignore-user-config','--ignore-rules','--skip-git-repo-check','--sandbox','read-only','--json','-c','model="acceptance-test"','-c','model_provider="acceptance"','-c','model_providers.acceptance.name="acceptance"','-c',f'model_providers.acceptance.base_url="{url}/v1"','-c','model_providers.acceptance.wire_api="responses"','-c','model_providers.acceptance.requires_openai_auth=false','Reply KEDVIO_ACCEPTANCE_OK']
                source=home/'sessions'
                expected={'input':150,'read':80,'write':0,'output':10}
            result=run(command,work,env)
            (home/'stdout.jsonl').write_bytes(result.stdout)
            (home/'stderr.txt').write_bytes(result.stderr)
            files=list(source.rglob('*.jsonl'));assert len(files)==1, 'unexpected transcript count'
            (home/'native-capture.jsonl').write_bytes(files[0].read_bytes())
            records=[json.loads(line) for line in files[0].read_text().splitlines()]
            observed=[r for r in records if r.get('type')==('assistant' if client=='claude' else 'token_usage_record')]
            assert len(observed)==(2 if client=='claude' else 1), 'requalify changed transcript multiplicity'
            if client=='claude':assert len({r['message']['id'] for r in observed})==1, 'fixture should repeat a single message across blocks'
            cli('enable','--root',source,'--history','existing')
            counts=cli('refresh','--root',source,'--json')
            assert counts['counts']==expected and counts['accepted']==1, 'recorded usage normalization mismatch'
            assert cli('refresh','--root',source,'--json')['accepted']==1, 'replay double count'
            copied=source/'acceptance-copy.jsonl';shutil.copyfile(files[0],copied)
            assert cli('refresh','--root',source,'--json')['accepted']==1, 'copy double count'
            exported=json.dumps(counts)
            snapshot=state/('transcripts' if client=='codex' else 'transcripts-claude')/'snapshot.json'
            stored=snapshot.read_text()
            before = snapshot.read_bytes()
            cache_args = [kedvio,'savings','--cache','--client',client,'--json']
            cache = json.loads(run(cache_args,project,base).stdout)['clients'][0]
            assert cache['observations']['counts']==expected
            assert abs(cache['cache_read_share_percent']-{'codex':53.333333333333336,'claude':33.333333333333336}[client]) < 0.000001
            assert cache['estimated_net_usd'] is None and cache['observation_interval'] is None
            assert snapshot.read_bytes()==before, 'snapshot report changed ingestion state'
            profile = root/f'{client}-pricing.json'
            assumptions = {'provider':'fixture','model':'explicitly-assumed', 'currency':'USD',
                'effective_date':'2026-10-22','scope':'all_selected_observations',
                'ordinary_input_usd_per_million':'3','cache_read_usd_per_million':'0.3',
                'cache_write_usd_per_million':'3.75','cache_write_assumption':'Fixture-only 5-minute TTL, standard tier',
                'assume_missing_cache_writes_zero':False}
            profile.write_text(json.dumps(assumptions))
            priced = json.loads(run([*cache_args,'--cache-pricing',str(profile)],project,base).stdout)
            assert priced['pricing_assumptions']==assumptions
            assert priced['clients'][0]['estimated_net_usd']==('0.000216000000' if client=='codex' else '0.000147000000')
            assert priced['clients'][0]['observations']['counts']==expected
            cache_text = run([kedvio,'savings','--cache','--client',client],project,base).stdout.decode()
            assert 'best effort' in cache_text
            identity=observed[0]['message']['id'] if client=='claude' else observed[0]['payload']['response_id']
            assert identity not in exported+stored and 'KEDVIO_ACCEPTANCE_OK' not in exported+stored
            cli('disable')
            held=home/'held-transcripts';source.rename(held)
            assert cli('status','--json')['counts']==expected, 'disabled status touched source'
            disabled=json.loads(run([*cache_args,'--cache-root',str(source)],project,base).stdout)['clients'][0]
            assert disabled['refresh_status']=='skipped_no_consent' and disabled['observations']['counts']==expected
            unavailable=cli('refresh','--root',source,'--json',success=False)
            assert unavailable.returncode and not unavailable.stdout and b'disabled' in unavailable.stderr
            held.rename(source)
            cli('reset','--yes')
            cli('enable','--root',source,'--history','new')
            assert cli('refresh','--root',source,'--json')['accepted']==0, 'new-history imported old records'
            shutil.copyfile(files[0],source/'baseline-copy.jsonl')
            assert cli('refresh','--root',source,'--json')['accepted']==0, 'baseline copy reimported history'
            fresh=json.loads(json.dumps(observed[0]))
            fresh['timestamp']=datetime.datetime.now(datetime.timezone.utc).isoformat()
            if client=='claude':fresh['message']['id']='msg_new_acceptance'
            else:fresh['payload']['response_id']='resp_new_acceptance'
            with files[0].open('a') as stream:stream.write(json.dumps(fresh)+'\n')
            assert cli('refresh','--root',source,'--json')['counts']==expected, 'new complete record not ingested'
            cli('reset','--yes')
            report['clients'][client]={'version':version,'binary_sha256':hashlib.sha256(pathlib.Path(shutil.which(client)).resolve().read_bytes()).hexdigest(),'recorded_counts':counts['counts'],'checks':['native_envelope','normalization','replay','copy','content_free_state','disable_without_source','independent_reset','new_history','baseline_copy','new_record_after_consent','cache_json_share','snapshot_unchanged','explicit_pricing','disabled_cache_report']}
        report['regressions']['ordinary_metrics_consent_isolation']='pass'
        fixture_root=pathlib.Path(__file__).resolve().parents[2]/'tests/fixtures/transcripts/qualified'
        report['qualified_fixture_sha256']={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(fixture_root.glob('*.jsonl'))}
        report['result']='pass'
        args.report.write_text(json.dumps(report,indent=2)+'\n')
        print(json.dumps({'result':'pass','capture_root':str(root),'report':str(args.report)}))
    finally:
        server.shutdown();server.server_close();thread.join(timeout=5)


if __name__=='__main__':
    main()
