# Installed CLI gap acceptance

Install into a fresh disposable Cargo prefix, then run from the repository root:

```sh
python3 tools/cli-gap-acceptance/run.py --prefix /private/tmp/kedvio-cli-ready-20261111 --report /private/tmp/cli-result.json
```

The harness uses temporary homes and synthetic workspaces. It checks compaction ownership, restore/drift behavior, accounting, pack selection and explain output, focused maps and the shared table encoder. Existing client profiles are not used. These checks do not qualify every client lifecycle or provider behavior.
