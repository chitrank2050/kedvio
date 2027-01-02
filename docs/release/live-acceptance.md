# Kedvio live acceptance

Test the CLI installation on a clean macOS Apple Silicon runner with no existing Kedvio state. Record exact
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

## If a release fails

See [If a release fails](maintainer-runbook.md#2-if-a-release-fails).
