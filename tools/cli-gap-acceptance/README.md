# Installed CLI gap acceptance

Install into a fresh disposable Cargo prefix, then run from the repository root:

```sh
python3 tools/cli-gap-acceptance/run.py --prefix /private/tmp/kedvio-cli-ready-20261111 --report /private/tmp/cli-result.json
```

The harness uses temporary homes and synthetic workspaces. It checks compaction ownership, restore/drift behavior, accounting, pack selection and explain output, focused maps and the shared table encoder. Existing client profiles are not used. These checks do not qualify every client lifecycle or provider behavior.

The expanded harness also checks synthetic installed CLI ownership/drift retry, output/transcript consent, local retained-version rollback, preview behavior and uninstall preservation. It does not download, update or repair a real tool installation. Node, when present, executes the actual installed generated OpenCode plugin with its production 250ms encoder deadline, validates unsupported-input fallback and verifies that a timed-out helper exits. Missing Node is recorded as unavailable rather than passed. Client-native acceptance remains separate.

Management recovery also runs through the installed executable: an invented native-plugin command fails, or the disposable CLI process group is terminated after that command starts. The harness verifies partial/running status, refusal to replay side effects, preservation of the ownership receipt and recovery through a newly reviewed plan. No real plugin service is contacted.

The separate real-tool harness requires explicit network opt-in and a previously downloaded RTK 0.48.0 macOS arm64 archive:

```sh
python3 tools/cli-gap-acceptance/real_tools.py --prefix /private/tmp/kedvio-cli-transition-20261111 --previous-archive /private/tmp/rtk-0.48.0.tar.gz --report /private/tmp/rtk-transitions.json --allow-network
```

Use `rtk-aarch64-apple-darwin.tar.gz` from the official `rtk-ai/rtk` v0.48.0 GitHub release. Its SHA-256 must equal `4fa025cc93a744b6963f4e53a008e5ba3f74b6a38061f4a47c639e1c3023e0db`, pinned in the harness from the release asset metadata. The harness installs catalog RTK 0.49.0, seeds the older executable and an explicitly synthetic ownership receipt, then exercises cancellation, real update, rollback, completed replay, re-update and removal retaining both binaries. This qualifies transitions from that seeded state, not Kedvio installation of the older version or arbitrary version/client compatibility. It uses and retains only its own disposable home, records each CLI result, and downloads the catalog pin during installation/update. It is not part of the default offline checks.

## Approved warm Mac latency acceptance

On November 12, 2026 the user explicitly approved a scoped replacement for the original sub-5ms target: passthrough p95 ≤10ms and durable-transform p95 ≤50ms, subject to fresh validation. Recovery, fail-open behavior and the production OpenCode 250ms helper deadline remain required. This approval does not authorize an app/PLAN.md edit, publication or weaker persistence.

```sh
python3 -m unittest discover -s tools/cli-gap-acceptance -p 'test_*.py'
python3 tools/cli-gap-acceptance/latency.py --prefix /private/tmp/kedvio-cli-approved-latency-20261112 --report /private/tmp/approved-latency.json
```

Run after other build/test jobs finish. Each of 12 rows uses three warm-ups and 50 timed core processes: disabled/passthrough, folding and scalar-table encoding, metrics off/on, with reused/distinct artifact IDs for transforms. The 95th percentile is nearest rank (48th of 50 samples), with inclusive limits. Every transformed invocation preserves the fixture's stderr/exit status and passes exact original retrieval outside the timed interval. The report retains all samples and records whether the old 5ms target was actually met; it exits nonzero when an approved bound fails. These fixed warm fixtures on the measured Mac do not establish cold-cache performance, every bounded input, other machines or native-client scheduling. Run the ordinary installed harness separately for fail-open behavior and the OpenCode production deadline.

## Published-stable installation and package lifecycle

The network-opt-in matrix uses the checksum-verified published v0.3.2 executable to perform genuine setup in a fresh temporary home, then uses the installed candidate to repair and remove Context7 4.0.6, MarkItDown 0.1.2 and RTK 0.49.0. No initial ownership receipts are seeded.

```sh
python3 tools/cli-gap-acceptance/lifecycle_matrix.py --prefix /private/tmp/kedvio-cli-candidate --stable /private/tmp/kedvio-cli-gap-bench/stable/kedvio --report /private/tmp/stable-lifecycle.json --allow-network
```

The stable executable must have SHA-256 `e1313ef9f762974e13c51161ec05dd1a9ec7683ea61440e5f8d99d9833b49ea0`; the candidate prefix must contain a Cargo installation receipt. This macOS arm64-only harness records binary/runtime/package provenance, checks offline Context7 MCP discovery, MarkItDown responsiveness and RTK versions before and after repair, rejects stale plans, and preserves unrelated settings during removal. Candidate setup with `--json --compact` must complete within 120 seconds and emit exactly one JSON object before removal begins. It retains its disposable state for inspection. Stable setup has no single-tool selector, so it installs the complete catalog; Claude is a clearly labeled fixture executable, making plugin/native-client behavior unqualified. Registry package integrity differs from archive checksum receipts. These same-version repairs do not qualify arbitrary package upgrades, rollback, real-provider access or billing. Published stable setup stdout contains smoke-test/log text before JSON; the captured historical output is not treated as a pure JSON contract.

Every harness child receives an explicit `RTK_DB_PATH` pointing to an invented private SQLite fixture inside the temporary home. No native RTK history, reset, dashboard or gain command is run. The fixture's bytes must remain unchanged. The RTK check observes the stable wrapper's shared-history fallback, then verifies that explicit candidate repair deploys a wrapper without that injection while preserving the native binary version and explicit storage.

Upgrading the CLI alone does not rewrite a previously installed RTK wrapper. Existing installations require a separately reviewed RTK repair to deploy the corrected wrapper; no personal installation is automatically modified by this harness. For example, review `kedvio manage plan --action repair-tool --tool-id rtk --managed-client claude --json`, then apply its returned plan ID through `kedvio manage apply --id <id> --json`. This repair does not authorize importing, deleting or resetting existing RTK history.
