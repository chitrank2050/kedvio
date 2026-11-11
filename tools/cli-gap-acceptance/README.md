# Installed CLI gap acceptance

Install into a fresh disposable Cargo prefix, then run from the repository root:

```sh
python3 tools/cli-gap-acceptance/run.py --prefix /private/tmp/kedvio-cli-ready-20261111 --report /private/tmp/cli-result.json
```

The harness uses temporary homes and synthetic workspaces. It checks compaction ownership, restore/drift behavior, accounting, pack selection and explain output, focused maps and the shared table encoder. Existing client profiles are not used. These checks do not qualify every client lifecycle or provider behavior.

The expanded harness also checks synthetic installed CLI ownership/drift retry, output/transcript consent, local retained-version rollback, preview behavior and uninstall preservation. It does not download, update or repair a real tool installation. Node, when present, executes the actual installed generated OpenCode plugin with its production 250ms encoder deadline, validates unsupported-input fallback and verifies that a timed-out helper exits. Missing Node is recorded as unavailable rather than passed. Client-native acceptance remains separate.
