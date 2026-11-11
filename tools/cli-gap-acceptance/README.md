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
