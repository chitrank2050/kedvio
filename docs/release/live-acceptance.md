# Kedvio live acceptance

Follow the supported scope in [PLAN.md](../../PLAN.md). Qualify CLI installation
on a clean macOS Apple Silicon runner with no existing Kedvio state. Record exact
OS, tool and client versions. Pinned native-client execution remains a separate
qualification; an isolated home on a populated Mac is not a clean-machine run.

The manually triggered GitHub workflow runs the macOS host validation suite and
reports its runner, commit, Kedvio version, and result. It does not install
third-party clients or execute this procedure; that acceptance evidence must be
collected separately and labelled with its actual environment.

1. Build or install the exact candidate binary and record its version and SHA-256.
2. Run `kedvio clients` and record detected clients.
3. Run `kedvio setup --preset full --yes` and keep the command log. The `full` and
   `focused` presets accept `--json` only with `--dry-run`.
4. Confirm the managed Python and Node executables run from Kedvio-owned paths.
5. Open each detected client and verify Context7, Serena, and Codebase Memory
   respond to a real MCP request.
6. Exercise MarkItDown with a document read and RTK with a verbose shell command.
7. Run `kedvio doctor --json` and retain the report.
8. Run `kedvio update` and confirm already-current tools are not reinstalled.
9. Install a second tool version in an isolated test fixture, run rollback twice,
   and retain the active-version output.
10. Run `kedvio uninstall --yes`, then confirm `kedvio doctor --json` reports no
    managed state and each client config has no Kedvio-owned entries.

Record the machine OS/build, binary digest, client versions, tool versions,
network date, command outputs, and any deviation. Do not mark the clean-machine
criteria in the release checklist complete until this evidence exists.

## Release recovery and rollback

Run the repository's **Release** workflow with the semantic version and `create`
mode. Save the **Candidate workflow run** ID from its summary with the release
record. If publication fails after the tag is created, rerun the workflow with
the same version, select `recover`, and provide that original run ID. Recovery
accepts only an artifact from this Release workflow for the tag's exact source
commit, verifies its digest and checksum, and cryptographically verifies the
original provenance attestation when one was created. Private-repository
candidates without an attestation are explicitly reported as unattested. The
workflow then verifies or uploads each release asset without replacing
mismatched assets. Candidate artifacts are retained for 90 days.

If recovery rejects the run ID, tag, commit, digest, or an existing asset, stop
and inspect the failed workflow and GitHub Release. Do not force-move or delete
the tag, and do not replace a mismatched asset. If a published release is
incorrect, mark it as superseded in its release notes and publish the correction
under a new patch version so the original tag and assets remain auditable.
