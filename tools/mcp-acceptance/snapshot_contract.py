"""Exercise prospective companion report inputs with isolated invented state."""
import hashlib
import json
import subprocess


def check_snapshot_contract(binary, root):
    """Check exported report semantics; no real client logs or configuration are read."""
    root.mkdir()
    home, state = root / 'home', root / 'state'
    home.mkdir()
    state.mkdir()
    env = {'HOME': str(home), 'KEDVIO_ROOT': str(state), 'PATH': '/usr/bin:/bin', 'LC_ALL': 'C'}

    def cli(*args):
        return subprocess.run([str(binary), *map(str, args)], env=env, capture_output=True,
                              check=True, timeout=10).stdout

    def savings():
        return json.loads(cli('savings', '--json'))

    def cache():
        report = json.loads(cli('savings', '--cache', '--json'))
        assert report['schema'] == 1
        assert report['metric'] == 'covered_cache_read_input_token_share'
        assert report['pricing_assumptions'] is None
        for client in report['clients']:
            assert client['estimated_net_usd'] is None
            assert client['observation_interval'] is None
        return {client['client']: client for client in report['clients']}

    missing = savings()
    assert missing['ledger_status'] == 'missing'
    assert missing['estimated_tokens_saved'] is None
    for client in cache().values():
        assert client['status'] == 'not_enabled'
        assert client['cache_read_share_percent'] is None
        assert client['observations']['counts']['input'] is None
    checks = ['missing_is_not_zero', 'cache_schema_and_metric', 'independent_consent_defaults']

    legacy = state / 'metrics.json'
    original = json.dumps({'schema_version': 2, 'events': [{
        'timestamp': '2026-10-01T00:00:00Z', 'source': 'schema_compaction', 'client': 'codex',
        'input_bytes': 100, 'output_bytes': 40, 'failed_open': False}]}).encode()
    legacy.write_bytes(original)
    for _ in range(2):
        report = savings()
        assert report['ledger_status'] == 'available' and report['event_count'] == 1
        assert report['estimated_tokens_saved'] == 15
        assert report['measured_input_tokens'] is None and report['bytes_saved'] is None
        assert legacy.read_bytes() == original and not (state / 'metrics.jsonl').exists()
    checks.append('legacy_reports_preserve_bytes_and_estimate_labels')
    legacy.unlink()
    ledger = state / 'metrics.jsonl'
    for content, status in [('', 'empty'), ('invalid\n', 'corrupt'),
                            ('{"header":{"schema_version":99}}\n', 'incompatible')]:
        ledger.write_text(content)
        report = savings()
        assert report['ledger_status'] == status
        assert report['estimated_tokens_saved'] is None
        assert ledger.read_text() == content
    checks.append('empty_corrupt_and_future_ledger_are_distinct')

    source = root / 'invented-transcripts'
    source.mkdir()
    record = source / 'invented.jsonl'

    def observation(identity, reads):
        usage = {'input_tokens': 100, 'cache_creation_input_tokens': 20, 'output_tokens': 10}
        if reads is not None:
            usage['cache_read_input_tokens'] = reads
        return json.dumps({'type': 'assistant', 'version': '2.1.285', 'message': {
            'id': identity, 'stop_reason': 'end_turn', 'usage': usage}}) + '\n'

    record.write_text(observation('INVENTED_ZERO', 0))
    transcript = ['metrics', 'transcripts', '--client', 'claude']
    cli(*transcript, 'enable', '--root', source, '--history', 'existing')
    cli(*transcript, 'refresh', '--root', source, '--json')
    reports = cache()
    assert reports['claude']['cache_read_share_percent'] == 0
    assert reports['codex']['status'] == 'not_enabled'
    record.write_text(record.read_text() + observation('INVENTED_UNKNOWN', None)
                      + observation('INVENTED_READ', 60))
    cli(*transcript, 'refresh', '--root', source, '--json')
    reports = cache()
    claude = reports['claude']
    assert claude['partial_denominator'] is True
    assert claude['observations']['counts']['input'] is None
    assert claude['cache_read_share_percent'] == 20
    assert claude['observations']['covered_input'] == 300
    assert claude['observations']['covered_read'] == 60
    assert 'INVENTED_' not in json.dumps(reports)
    checks += ['zero_share_has_known_denominator', 'partial_share_uses_only_paired_counts',
               'counts_are_client_separated_and_identity_free', 'pricing_and_event_interval_remain_unknown']

    snapshot = state / 'transcripts-claude/snapshot.json'
    before = hashlib.sha256(snapshot.read_bytes()).hexdigest()
    record.unlink()
    source.rmdir()
    assert cache()['claude'] == claude
    assert hashlib.sha256(snapshot.read_bytes()).hexdigest() == before
    cli(*transcript, 'disable')
    disabled = cache()['claude']
    assert disabled['status'] == 'disabled'
    assert disabled['observations']['counts'] == claude['observations']['counts']
    snapshot.write_text('{"schema":99}')
    unavailable = cache()
    assert unavailable['claude']['status'] == 'unavailable'
    assert unavailable['claude']['observations'] is None
    assert unavailable['codex']['status'] == 'not_enabled'
    checks += ['snapshot_only_without_source_or_mutation', 'disable_preserves_counts',
               'bad_snapshot_is_unavailable_not_zero']
    return {'result': 'pass', 'checks': checks,
            'scope': 'invented local state; no native app, filesystem watcher or real-provider billing acceptance'}
