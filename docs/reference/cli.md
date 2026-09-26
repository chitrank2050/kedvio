# Kedvio CLI Reference

Complete reference of all Kedvio commands, options, and flags.

## Global Options

- `--verbose`: Enable debug-level logging.
- `-h, --help`: Print command help.
- `-V, --version`: Print Kedvio version.

---

## Commands

### `kedvio setup`
Detect AI coding clients, download pinned tools, and configure integrations.
- `--client <CLIENT>`: Target a specific client (`claude`, `opencode`, `codex`).
- `--yes`, `-y`: Non-interactive mode (automatically answer yes to confirmation prompts).
- `--dry-run`: Preview planned actions without writing changes to disk.

### `kedvio doctor`
Inspect local environment, check tool installations, verify configuration integrity, and report drift.

### `kedvio repair`
Re-apply pinned configurations and restore corrupted or drifted tool files.

### `kedvio status`
Display the current status of installed tools, client configurations, and active hooks.

### `kedvio clients`
List detected AI coding clients on the host system.

### `kedvio tools`
List all tools available in the embedded catalog.

### `kedvio plan`
Preview configuration and tool installation actions that would be executed by `setup`.

---

### `kedvio mcp` (Alias: `kedvio addon`)
Manage dynamic MCP servers and tool integrations across clients.

- `kedvio mcp list [--json]`: List all registered MCP tools and their active/disabled status across detected clients.
- `kedvio mcp enable <TOOL> [--client <CLIENT>]`: Enable a managed MCP tool for one or all clients.
- `kedvio mcp disable <TOOL> [--client <CLIENT>]`: Disable a managed MCP tool to prune tool schemas and conserve context tokens.

---

### `kedvio savings`
Display local aggregate token-savings and byte-reduction metrics.
- `--json`: Output machine-readable JSON.
- `--include-rtk`: Include RTK's global aggregate command reduction summary.
- `--client <CLIENT>`: Filter by client name.
- `--tool <TOOL>`: Filter by tool identifier.
- `--since <ISO8601>` / `--until <ISO8601>`: Filter by timestamp range.

---

### `kedvio metrics`
Manage the opt-in local metrics recording ledger.
- `kedvio metrics enable`: Turn on local aggregate event recording.
- `kedvio metrics disable`: Stop future event writes while preserving existing data.
- `kedvio metrics status`: Show ledger event counts and recording state.
- `kedvio metrics reset [--yes]`: Clear all stored aggregate events.
- `kedvio metrics prune --before <ISO8601>`: Remove events older than a given date.

---

### `kedvio optimize`
Manage experimental native tool-output repetition folding.
- `kedvio optimize enable --client <claude|opencode>`: Enable native output folding.
- `kedvio optimize disable --client <claude|opencode>`: Disable native output folding.
- `kedvio optimize status`: Check optimizer activation status.

---

### `kedvio benchmark`
Run opt-in offline micro-benchmarks measuring status latency, plan latency, synthetic hook overhead, and ledger write performance.

---

### `kedvio update`
Update installed tools to newly pinned catalog versions.

### `kedvio rollback`
Revert a tool to its previous installed version.
- `--tool <TOOL>`: Specify tool to roll back.

### `kedvio uninstall`
Revert all Kedvio-managed configurations and remove installed tool packages. Does not delete client application binaries or user-created files.

---

## Environment Variables

- `KEDVIO_HOME`: Custom base directory for Kedvio state and tools (defaults to `~/.kedvio`).
- `KEDVIO_INSTALL_DIR`: Custom installation target directory for binaries (defaults to `~/.local/bin`).
- `KEDVIO_METRICS_BIN`: Explicit path to `kedvio` binary for asynchronous hook recording.
