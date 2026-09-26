# CLI reference

Reference guide for all Kedvio subcommands, flags, and environment variables.

## Global options

- `--verbose`: Print debug log messages to stderr.
- `-h, --help`: Print usage instructions.
- `-V, --version`: Print the current Kedvio version.

---

## Commands

### `kedvio setup`

Detects AI coding clients, downloads catalog-pinned tools, and configures integrations.

- `--client <CLIENT>`: Configure a specific client (`claude`, `opencode`, or `codex`).
- `--yes`, `-y`: Non-interactive mode (answers yes to confirmation prompts).
- `--dry-run`: Preview planned actions without writing changes to disk.

### `kedvio doctor`

Checks tool binaries, verifies file integrity, tests hook commands, and detects configuration drift.

### `kedvio repair`

Restores missing symlinks, fixes drifted configurations, and repairs damaged tool installations back to catalog state.

### `kedvio status`

Displays the current status of installed tools, client configurations, and active hooks.

### `kedvio clients`

Lists detected AI coding clients installed on the system.

### `kedvio tools`

Lists all tools available in the catalog along with their pinned versions.

### `kedvio plan`

Displays the actions `kedvio setup` would execute without making changes to disk.

---

### `kedvio mcp` (alias: `kedvio addon`)

Inspects and toggles managed MCP servers across clients.

- `kedvio mcp list [--json]`: Lists all registered MCP tools and their active/disabled status per client.
- `kedvio mcp enable <TOOL> [--client <CLIENT>]`: Turns on a managed MCP tool for one or all clients.
- `kedvio mcp disable <TOOL> [--client <CLIENT>]`: Turns off an MCP tool to save prompt tokens.

---

### `kedvio savings`

Displays aggregate local token and byte savings.

- `--json`: Formats output as machine-readable JSON.
- `--include-rtk`: Queries RTK's global command reduction summary.
- `--client <CLIENT>`: Filters events by client name.
- `--tool <TOOL>`: Filters events by tool identifier.
- `--since <ISO8601>` / `--until <ISO8601>`: Restricts output to a date range.

---

### `kedvio metrics`

Manages the local aggregate savings ledger.

- `kedvio metrics enable`: Turns on local event recording.
- `kedvio metrics disable`: Stops future writes while preserving existing events.
- `kedvio metrics status`: Displays current recording state and event count.
- `kedvio metrics reset [--yes]`: Deletes all stored aggregate events.
- `kedvio metrics prune --before <ISO8601>`: Deletes events recorded before the specified timestamp.

---

### `kedvio optimize`

Controls native shell output repetition folding.

- `kedvio optimize enable --client <claude|opencode>`: Installs native output folding for the specified client.
- `kedvio optimize disable --client <claude|opencode>`: Removes output folding.
- `kedvio optimize status`: Shows whether output folding is active.

---

### `kedvio benchmark`

Runs opt-in offline micro-benchmarks for status, plan, synthetic hook latency, and ledger write throughput.

---

### `kedvio update`

Updates installed tools and runtimes to newly pinned catalog versions.

### `kedvio rollback`

Rolls back a tool to its previously retained version.

- `--tool <TOOL>`: The identifier of the tool to roll back.

### `kedvio uninstall`

Reverts all Kedvio-managed client configurations and removes tool packages from disk.

- `--purge`: Also deletes the `kedvio` executable binary itself from disk.
- `--keep-cache`: Preserves the download cache directory under `~/.kedvio/cache`.
- `--dry-run`: Previews the uninstallation steps without making changes.
- `--yes`, `-y`: Skips confirmation prompts.

---

## Environment variables

- `KEDVIO_HOME`: Base directory for Kedvio state and tools (defaults to `~/.kedvio`).
- `KEDVIO_INSTALL_DIR`: Target directory for CLI binaries (defaults to `~/.local/bin`).
- `KEDVIO_METRICS_BIN`: Path to the `kedvio` executable used by asynchronous hook accounting.
