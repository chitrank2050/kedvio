# Offline context comparison

This harness runs explicit executables on six hashed public synthetic files. It does not download tools, load normal client settings, call models or evaluate private workspaces. Install competitor dependencies only into a disposable prefix and pin their versions first.

Run `python3 -m unittest discover -s tools/context-comparison -p 'test_*.py'`, then `python3 tools/context-comparison/run.py --kedvio /absolute/test-prefix/bin/kedvio --repomix /absolute/disposable-prefix/node_modules/.bin/repomix --node-bin /absolute/node/bin --output /private/tmp/context-results.json`.

Optional token counts use the existing evaluation environment's pinned tiktoken 0.12.0 and cl100k_base/o200k_base encodings. Missing tooling is unavailable, not zero. Runs use one warm-up and five process measurements; no cold-cache or representative repository claim is made. XML escaping is enabled for Repomix so preservation can be checked independently. Default document metadata remains part of each tool's measured envelope.

Wall time, per-process peak RSS, complete serialized tokens, data preservation and explicitly required source facts are recorded separately. Exact data comparison preserves number spellings, member order, duplicate keys and scalar types. Source substring controls are only declared facts, not a semantic-equivalence proof. Neither a small corpus nor a token reduction proves downstream answer quality.

Headroom request optimization, ExtraHeadroom desktop UX and Aider's agent-specific selection are documented as different tasks rather than assigned invented bundling results. Installed footprint must include Node/dependencies for Repomix and the full CLI for Kedvio; executable script sizes alone are not comparable.

For a larger language-specific source comparison, run `python3 tools/context-comparison/public_corpus.py --download --output /absolute/disposable/corpora`, then pass each generated language `manifest.json` using `run.py --manifest`. The helper pins public GitHub commits, records archive/file hashes, and downloads only bounded source subsets. It does not install or execute those projects. The source-relative manifests can be regenerated in a new directory. `src/` or `source/` subsets are not whole-repository or answer-quality benchmarks. The runner validates destination paths and creates nested fixture directories.

## Command-output controls

Replay fixed synthetic command output through the exact managed RTK pin, then through that filter plus an installed Kedvio hook:

```sh
python3 tools/context-comparison/output.py --kedvio /path/to/installed/kedvio --rtk /path/to/rtk-bin --output /private/tmp/output-comparison.json
```

The runner uses temporary HOME/XDG/state directories and fixture executables; it performs no real build/test workload or model request. Results include exit status, required diagnostic facts, full serialized output bytes, approximate bytes/4 tokens and warm timings. A missing fact remains a miss even when output is shorter. Retrieval, when applicable, recovers the RTK-filtered input to Kedvio, not information discarded upstream. This is not a measured Headroom/LLMLingua or model-answer-quality comparison.
