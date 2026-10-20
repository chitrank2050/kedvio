#!/usr/bin/env python3
"""Optional release probe-size/RSS and production-pack baseline measurements."""
import json
import hashlib
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / 'tools/pack-evaluation/Cargo.toml'
BINARY = ROOT / 'tools/pack-evaluation/target/release/kedvio-pack-evaluation'
CORPUS = ROOT / 'tests/fixtures/pack-evaluation'


def run():
    output = {'platform': platform.platform(), 'rustc': subprocess.check_output(['rustc', '--version'], text=True).strip(),
              'probe_profiles': {}, 'warning': 'Probe binary deltas are not integrated production CLI deltas.'}
    for name, features in [('baseline', ''), ('syn', 'syntax-syn'), ('tree-sitter', 'syntax-tree-sitter'), ('toon', 'codec-toon'), ('all', 'syntax-syn,syntax-tree-sitter,codec-toon')]:
        command = ['cargo', 'build', '--manifest-path', str(MANIFEST), '--release', '--locked']
        if features:
            command += ['--features', features]
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=300)
        record = {'stripped_bytes': BINARY.stat().st_size}
        # Darwin time reports maximum resident set size in bytes. Other targets are deliberately unmeasured.
        if platform.system() == 'Darwin':
            mode = 'data' if name == 'toon' else 'source'
            fixture = CORPUS / ('data/21-large-table.json' if mode == 'data' else 'source/21-macro-call.rs')
            record["workload"] = str(fixture.relative_to(CORPUS))
            env = dict(os.environ, EVALUATION_ENGINE=name if name in ('syn', 'tree-sitter') else 'lexical')
            result = subprocess.run(['/usr/bin/time', '-l', str(BINARY), mode, str(fixture)], env=env,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=30, check=True)
            record['peak_rss_bytes'] = int(re.search(r'(\d+)\s+maximum resident set size', result.stderr)[1])
        output['probe_profiles'][name] = record
    production = ROOT / 'target/release/kedvio'
    args = [str(production), 'pack', str(CORPUS), '--format', 'json']
    durations = []
    for iteration in range(35):
        start = time.perf_counter_ns()
        result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=10, check=True)
        if iteration >= 5:
            durations.append(time.perf_counter_ns() - start)
    # A full bundle is transient and contains only public synthetic fixtures.
    bundle_bytes = len(result.stdout)
    output['production_baseline'] = {'stripped_bytes': production.stat().st_size, 'bundle_bytes': bundle_bytes, 'bundle_files': len(json.loads(result.stdout)),
                                    'bundle_sha256': hashlib.sha256(result.stdout).hexdigest(),
                                    'estimated_tokens': (bundle_bytes + 3) // 4,
                                    'median_ns': statistics.median(durations), 'p95_ns': sorted(durations)[28],
                                    'measured_runs': 30, 'warmups': 5, 'includes_process_startup': True}
    dest = ROOT / 'docs/evaluations/pack-compaction/resources.json'
    dest.write_text(json.dumps(output, indent=2) + '\n')
    print(json.dumps(output, indent=2))


if __name__ == '__main__':
    run()
