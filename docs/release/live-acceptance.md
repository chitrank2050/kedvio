# Kedvio live acceptance

This procedure is intentionally separate from fixture and integration tests. It
must be run on a clean macOS 14+ Apple Silicon machine with Claude Code and/or
Codex installed, network access, and no existing Kedvio state.

1. Build or install the exact candidate binary and record its version and SHA-256.
2. Run `kedvio clients` and record detected clients.
3. Run `kedvio setup --yes --json`, retaining the JSON output and the command log.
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
criteria in `PLAN.md` complete until this evidence exists.
