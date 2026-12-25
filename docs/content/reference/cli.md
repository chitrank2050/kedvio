---
title: 'Commands'
seoTitle: 'Kedvio CLI reference'
description: 'Every Kedvio command and option, with its default and its limits.'
slug: 'reference/cli'
---

This page covers Kedvio 0.5.5. `kedvio <command> --help` shows the options of the version you have.

## Global options

- `--verbose`: Enable debug logging to stderr.
- `-h, --help`: Print command usage and help.
- `-V, --version`: Print current Kedvio version.

## Setup and health

### `kedvio setup`

Installs explicitly selected catalog-pinned tools into isolated directories and configures only selected clients. In a terminal it asks which tools and agents you want, lists what it will install with sizes, and changes nothing until you confirm. Space selects, Enter continues and Esc cancels. Tools and agents start unchecked, and the confirmation starts on No. Existing unselected installations are retained. If the Claude Code hook of a selected, installed RTK or MarkItDown is missing, setup puts it back; `--dry-run` lists it, and `--json` has it in `hook_steps`.

- `--client <CLIENT>`: Target a specific client (`claude`, `opencode`, or `codex`).
- `--tools <ID,...>`: Exact catalogue IDs; accepts comma lists and repeated options. Unknown or incompatible selections are rejected.
- Presets target Claude Code, Codex and OpenCode by default, applying each compatible integration. Use `--client` to scope the setup.
- `--preset full`: Install and enable every compatible catalogue tool, including Codebase Memory and its detached local daemon. Metrics recording, transcript ingestion and experimental optimizer modes keep their independent settings.
- `--preset focused`: Install the catalogue, keep Codebase Memory as the only active catalogue MCP server, enable Codex steering when Codex is targeted, and turn on local aggregate metrics. Existing transcript and other optimizer settings are preserved. Its earlier name, `conservative`, still works for now and prints a notice.
- `--preset recommended`: Explicitly select the compatible recommended bundle; mutually exclusive with `--tools`. It excludes Codebase Memory, which requires explicit selection and starts its own detached local daemon.
- `--yes`, `-y`: Confirm unattended setup after an explicit tool/bundle selection. Empty input or EOF never supplies confirmation.
- `--dry-run`: Preview planned setup actions without applying installation or client-configuration changes.
- `--json`: Emit one setup result document after requested work succeeds; diagnostics go to stderr. It never implies `--yes`. The `full` and `focused` presets accept it only with `--dry-run`.
- `--compact`: Compact supported embedded metadata for the selected clients under the setup lock, including an already-installed setup. If compaction fails after installation, setup returns an error and retains completed installations; it does not claim rollback.

```bash
kedvio setup --tools context7,rtk --client claude --yes --json
kedvio setup --preset recommended --client codex --dry-run --json
```

### `kedvio doctor`

Intentionally disabled Claude/Codex MCP registrations are tracked separately from missing registrations. Doctor skips MCP and guidance checks for explicitly disabled servers, and repair rechecks disablement before restoring either. Existing installations must repeat `kedvio mcp disable <tool> --client <client>` once with the updated binary to record prior disablement; absence alone does not establish intent. Enabling or setting up a registration clears its disablement record. `mcp disable` records nothing for a server that is not installed.

Checks installed tools, hook scripts and agent settings. It changes nothing.

Tools with a disabled MCP server are listed as `○ <tool> (<version>, off in <agents>)`, and `--json` gives them a `disabled_clients` list. OpenCode servers count as disabled when OpenCode's own config sets `enabled: false`. A scoped Kedvio server that Kedvio connected is reported when its client config can no longer be read, when its entry was removed or changed, or when Kedvio's record of it is damaged; these need a manual fix and are never repaired.

A Claude Code hook for RTK, MarkItDown or the optimizer that is gone from the settings is an issue, and `repair` puts it back. A hook, OpenCode optimizer plugin or Codex optimizer block you edited is an advisory and is left alone. If `jq`, which the RTK and MarkItDown hooks need, isn't on doctor's own `PATH`, that is an advisory too.

Doctor and `kedvio clients` ask each agent for its version and stop waiting after 5 seconds. The version is then shown as unknown.

The report ends with two lists. **Issues** are faults, each followed by the command that fixes it or a note that it needs a manual fix. Component names are in `--json`. **Advisories** (`ℹ`) are things you changed, or that could not be confirmed, such as a client version whose transcript records stopped passing Kedvio's checks, or a Codex tool-call hook that Codex hasn't approved; they need no repair. In `--json` output, advisories have `"kind": "UserModified"` or `"Unverified"`.

```bash
kedvio doctor
```

### `kedvio repair`

Puts back missing links, hook scripts, agent settings and shell `PATH` entries. It can't bring back a tool's lost files; for those, `doctor` points to `kedvio update <tool>`. Managed hook scripts (RTK, MarkItDown) written by an older Kedvio are regenerated from the current CLI. Hooks missing from Claude Code's settings are put back; hooks you edited are not changed. Repair does not guarantee prompt-cache ordering or provider cache hits.

- `--yes`, `-y`: Automatically apply all repairs without interactive prompts. Needed when there is no terminal; without it, repair stops and changes nothing.
- `--dry-run`: Preview repair steps without applying repairs.
- `--tool <id>`: Repair only this tool. Other tools, including MCP registrations you removed on purpose, are left untouched.

```bash
kedvio repair --yes
kedvio repair --tool rtk --dry-run
```

### `kedvio inspect`

Inspect core identity, schemas, client mechanism configuration and independent collection consent without launching clients or creating state directories. Configuration is not proof of execution. See [the machine contract](management.md).

```bash
kedvio inspect
kedvio inspect --json
```

### `kedvio status`

Lists installed catalogue tools and the clients each one is configured for. For MCP servers on Claude Code and Codex, each client is shown as one of:

- **on in**: registered and active.
- **off in**: you ran `kedvio mcp disable` for that client.
- **missing from**: the entry is gone without a recorded disablement. Run `kedvio doctor` to review it.
- **settings unreadable for**: the client configuration or disablement record could not be read. The rest of the report is still shown.

A tool disabled for every client is marked `○`; one with a missing registration or unreadable config is marked `!`. `--json` reports the same lists as `configured_clients`, `disabled_clients`, `unregistered_clients` and `unreadable_clients`, with `status` set to `ok`, `disabled`, `degraded` or `missing`.

```bash
kedvio status
kedvio status --json
```

### `kedvio clients`

Lists known CLI clients (`Claude Code`, `OpenCode`, `Codex`) and probes their versions. An unknown version does not establish that a client is installed. Setup previews do not launch these version probes.

```bash
kedvio clients
```

### `kedvio tools`

Lists the tools Kedvio can install, with their pinned versions and what each one does. Use `--json` for client support and the version selected by each managed installation (or `null` if no version is selected). This works offline and does not check upstream releases or verify installation health.

```bash
kedvio tools
kedvio tools --json
```

### `kedvio plan`

Displays a read-only preview of a preset. It does not apply setup or create Kedvio state directories. Use `setup --tools ... --dry-run` to preview an exact selection.

- `--preset <recommended|full|focused>`: Preset to preview (default: `recommended`).
- `--client <CLIENT>`: Target a specific client (`claude`, `codex`, or `opencode`).
- `--json`: Emit machine-readable output.

```bash
kedvio plan --preset full --client codex
```

### `kedvio manage`

Plans, reviews and applies changes through a versioned JSON interface. The Mac app uses it, and scripts can too.

- `manage plan`, `apply`, `operation`, `cancel`: Prepare a change, apply it by ID, read its result or stop it.
- `manage query --kind <KIND>`: Read a report without changing anything.
- `manage release`: Look up the latest official Kedvio release, without installing it.

See [Reviewed changes](management.md) for every action and report.

## Reading code and saved output

### `kedvio dashboard`

Opens a terminal dashboard with estimated token savings, their list price, and recent events.

- `--interval-ms <MS>`: Polling interval in milliseconds for live watch mode (default: `1000`).
- `--cost-per-million <USD>`: List price per million input tokens (default: `$3.00`).

See the [dashboard guide](../guides/dashboard.md#open-the-dashboard) for controls, tool filters, and reset behavior.

```bash
kedvio dashboard
```

### `kedvio map [DIR]`

Ranks workspace source files by uniquely resolved static import dependencies (for Swift, by which files use the types others declare) and emits an approximate architectural digest.

- `--max-tokens <N>`: Positive estimated budget for the complete digest; default 500, using ceil(UTF-8 bytes / 4).
- `--json`: Bounded JSON digest with module/declaration/import omission counts.
- `--max-file-size <BYTES>`: Positive per-source-file cap; default 1,048,576. Larger source files are omitted.

```bash
kedvio map . --max-tokens 500
```

Repeat `--focus <FILE>` to prioritize eligible workspace files and their immediate verified import neighbors before the remaining graph. PageRank scores remain unchanged. Ambiguous and unsupported imports remain unlinked. PageRank ranks files, not symbol calls. See [Module Maps](../guides/module-maps.md) for language scope, ranking and budgets.

### `kedvio pack [DIR]`

Bundles workspace text in deterministic path order with targeted credential masking.

- `--output`, `-o <FILE>`: Atomic destination replacement; default stdout.
- `--format <xml|markdown|json>`: Serialization; default XML.
- `--max-tokens <N>`: Positive estimated budget for the entire document, using ceil(UTF-8 bytes / 4).
- `--max-file-size <BYTES>`: Positive per-file cap; default 1,048,576. Larger files get skip markers.
- `--include <PATTERN>`, `--exclude <PATTERN>`: Repeatable positive gitignore-style selection; existing ignores and hard safety exclusions still apply.
- `--changed-since <COMMIT>`: Select tracked current-worktree changes against a local commit; Git workspace root required, untracked/deleted files omitted.
- `--explain`: Print a schema-1 final selection/mode/estimate manifest without source bodies or writing the destination.
- `--no-redact`: Disable credential masking and verification.

```bash
kedvio pack src/api --format xml --max-tokens 32000 -o context.xml
```

Over-budget bundles fail before writing stdout or changing the destination. Only source files become lexical outlines; data stays in its original format. See [Workspace Packing](../guides/workspace-packing.md) for ignore precedence, formats and redaction coverage.

### `kedvio outline <PATH>`

Extracts a lexical symbol outline (types, structs, enums, interfaces, classes, functions, and signatures) with approximate line number ranges (`L<start>-L<end>`). Supports Rust, TypeScript, JavaScript, Python, and Swift.

- `--types-only`: Filter output to only show types, structs, enums, and interfaces.
- `--json`: Emit machine-readable JSON output.

```bash
# View symbol outline with line numbers
kedvio outline src/service.rs

# Extract only data structures and types
kedvio outline --types-only src/api.ts

# Machine-readable output
kedvio outline --json src/worker.py
```

### `kedvio learn`

Looks for repeated fixes in recent commit subjects and saved outputs, and suggests fixed guidelines for `AGENTS.md` or `CLAUDE.md`. See [Suggest project guidelines](../guides/adaptive-learning.md).

- `--commits <N>`: Number of recent git commits to analyze (default: `20`).
- `--target <PATH>`: Target instruction file to update (default: `AGENTS.md`, else `CLAUDE.md`, else a new `AGENTS.md`). It must be a regular file of at most 1 MiB; a pipe is refused.
- `--yes`, `-y`: Add the rules without asking.
- `--dry-run`: Print the rules without changing any file.

```bash
# Suggest rules, then ask before adding them
kedvio learn

# Preview without applying
kedvio learn --dry-run
```

### `kedvio expand <ID>`

Retrieves and prints the full original tool output associated with a folded breadcrumb handle. Full outputs are preserved in `<Kedvio root>/artifacts/`. On macOS the default root is `~/Library/Application Support/Kedvio`; `KEDVIO_ROOT` overrides it. See [storage and privacy](../concepts/storage-and-privacy.md).

- `--head <N>`: Only display the first N lines of the output.
- `--tail <N>`: Only display the last N lines of the output.
- `--meta`: Display artifact metadata (generating client, timestamp, size) instead of raw text.

```bash
# Retrieve full output from breadcrumb
kedvio expand 7a9f1c2d

# View only the first 25 lines
kedvio expand 7a9f1c2d --head 25
```

### `kedvio artifacts`

Inspects and manages stored tool output artifacts.

- `kedvio artifacts list [--json]`: Lists stored output artifacts, generation timestamps, and sizes.
- `kedvio artifacts prune [--days <N>] [--max-mb <MB>]`: Prunes artifacts older than the specified age (default: 7 days) or exceeding directory disk quotas (default: 50 MB). Without options it uses your own limits. `--days 0` deletes every saved output.
- `kedvio artifacts limits [--days <1-90>] [--max-mb <10-500>]`: Shows or changes your limits. Saving a new original deletes anything past them automatically.

```bash
kedvio artifacts list
kedvio artifacts prune --days 7 --max-mb 50
```

### `kedvio serve --mcp --root <DIR>`

Launch a scoped, client-owned Unix stdio MCP session. Repeat `--root` for additional workspace grants and `--artifact-id <ID>` for independent exact-artifact access. See [Scoped stdio MCP server](mcp-server.md) for tools, protocol, limits and acceptance status.

## MCP servers

### `kedvio mcp` (alias: `kedvio addon`)

Scoped Kedvio setup: `kedvio mcp connect --client <CLIENT> --root <DIR>...`, `kedvio mcp check kedvio --client <CLIENT>` and `kedvio mcp disconnect --client <CLIENT>`. See [client setup and acceptance](mcp-clients.md); configuration status is separate from actual editor approval.

Context7 onboarding: `kedvio mcp check context7 --client <claude|codex|opencode> [--online]` distinguishes MCP discovery from an explicit public documentation lookup. `kedvio mcp auth context7 --client <claude|codex|opencode> [--api-key-stdin]` configures a private API key for a matching managed entry; external/customized entries are preserved. See the [Context7 guide](../addons/context7.md).

Inspects, toggles, and compacts managed MCP servers across clients.

- `kedvio mcp list [--json]`: Lists registered MCP tools and their active/disabled status per client.
- `kedvio mcp enable <TOOL> [--client <CLIENT>]`: Turns on a managed MCP tool for one or all clients.
- `kedvio mcp disable <TOOL> [--client <CLIENT>]`: Turns off a managed MCP tool for one or all clients. It stays installed.
- `kedvio mcp compact [--client <CLIENT>] [--aggressive]`: Experimentally removes parameter descriptions, and with `--aggressive` also tool descriptions, from tool definitions explicitly embedded in JSON/JSONC configuration while preserving surrounding syntax. Normal server registrations and Codex TOML remain unchanged. Reports configuration bytes only; dynamically advertised schemas and model-context savings are unverified.
- `kedvio mcp uncompact [--client <CLIENT>]`: Restores an unchanged compacted configuration using a private backup and path/hash-bound receipt. Subsequent edits, incomplete snapshots and old backups without a receipt cause an error and retain recovery data for manual inspection. Repeated compaction does not replace the original backup; changing aggressiveness requires restoration first. Backup/write failures return an error. A multi-client command can finish earlier clients before another client fails; inspect each client before retrying. Displaced `.kedvio-compact-recovery-*` files remain beside the configuration to preserve edits made through existing client file descriptors; they contain full configuration and require deliberate manual cleanup after writers stop. Historical `schema_compact` ledger entries remain on disk but are excluded from output-savings reports.

```bash
# Inspect explicitly embedded metadata across supported clients
kedvio mcp compact

# Turn Serena off everywhere
kedvio mcp disable serena

# Turn it back on for Claude Code
kedvio mcp enable serena --client claude
```

## Recording and reports

### `kedvio savings`

Displays aggregate local token and byte savings.

- `--watch`, `-w`: Continuously watch savings in the interactive terminal dashboard.
- `--json`: Formats output as machine-readable JSON. `ledger_skipped_lines` counts damaged ledger lines left out of the report, whatever its filters; it is absent when there are none. A ledger with readable events keeps its usual `ledger_status`; `corrupt` means no event could be read.
- `--include-rtk`: Queries RTK's global command reduction summary.
- `--include-rtk-commands`: Reads RTK's local command history read-only and lists commands within `--since`/`--until`, labelled from fixed lists of programs and subcommands only (for example `cargo test`; unknown programs show as `other`), with a ranking by tokens saved. RTK 1.0.0 and later leave commands with more than 7,500 input tokens out of their totals. Those commands stay in the list with their recorded sizes, marked `excluded_from_totals` in JSON. They count as commands, but the ranking's token sums leave them out, as `--include-rtk` does. Arguments, script names and paths are never shown or stored.
- `--client <CLIENT>`: Filters events by client name.
- `--source <SOURCE>`: Filters events by the Kedvio component that recorded them.
- `--tool <TOOL>`: Filters events by tool identifier.
- `--category <CAT>`: Filters events by command category (`cargo`, `git`, `python`, etc.).
- `--since <ISO8601>` / `--until <ISO8601>`: Restricts output to an RFC-3339 date range.
- `--cost-per-million <USD>`: List price per million input tokens (default: `$3.00`).
- `--cache`: Reports prompt-cache use from transcripts instead of savings. `--cache-root <DIR>` refreshes one client's counts first, and `--cache-pricing <FILE>` applies your own prices. See [cache reports](transcripts.md#cache-reports).

```bash
# View text summary
kedvio savings

# Watch in interactive dashboard
kedvio savings --watch

# Filter by client and output JSON
kedvio savings --client claude --json
```

### `kedvio metrics`

Manages the local aggregate savings ledger (`metrics.jsonl` in the [Kedvio data directory](directory-structure.md)). Recording is best effort. On macOS, Kedvio can [stage events in private temporary storage](../concepts/storage-and-privacy.md) when the ledger is unwritable. If neither location is writable, Kedvio skips the observation. Legacy shared `/tmp` files are left untouched.

- `kedvio metrics enable`: Turns on local aggregate event recording.
- `kedvio metrics disable`: Stops future writes while preserving existing events.
- `kedvio metrics status`: Displays current recording state and event count, and any damaged ledger lines skipped.
- `kedvio metrics reset [--yes] [--all]`: Deletes stored aggregate events; external RTK statistics are reset only with the explicit `--all` option. An unavailable, failed or timed-out RTK reset returns an error explaining that the local reset already completed; legacy shared `/tmp` databases are untouched.
- `kedvio metrics prune --before <ISO8601> [--yes]`: Deletes events recorded before the specified timestamp. If the ledger has damaged lines, the original is kept first as `metrics.corrupt.<time>`.
- `kedvio metrics transcripts`: Controls transcript reading, which has its own consent. See [Transcripts](transcripts.md).
- `kedvio metrics tool-calls enable --client <claude|codex>`: Adds a `PostToolUse` hook for MCP tools (`mcp__*`) that records the server, tool, response size, duration (Claude Code reports it; Codex does not) and failures. Arguments and response content are never stored. Requires `kedvio metrics enable`. Codex runs a new hook only after you approve it (Review hooks in the Codex app's message box, or `/hooks` in the Codex CLI), and again after Kedvio rewrites it (for example after an upgrade moves the executable). `kedvio doctor` shows an advisory until Codex runs it.
- `kedvio metrics tool-calls disable [--client <client>]`: Removes the hook from one client, or from both. Recorded events are kept.
- `kedvio metrics tool-calls status [--json]`: Shows which clients record tool calls and whether metrics recording is on; installed hooks record nothing while it is off. When Kedvio's Codex hook is installed, it asks Codex whether it runs the hook and says so when it is waiting for approval, changed since approval, turned off or not listed. `--json` then adds `codex_hook`: `approved`, `not_approved`, `changed_since_approval`, `turned_off` or `not_listed`. It is left out when Codex can't be asked. Asking starts `codex app-server` briefly and waits at most 5 seconds.

```bash
kedvio metrics enable
kedvio metrics status
```

## Optimization, updates and removal

### `kedvio optimize`

Shortens command output for Claude Code and OpenCode, and adds reading guidance for Codex. See [Output optimization](../guides/token-optimization.md).

- `kedvio optimize enable --client <claude|opencode|codex>`: Adds the Claude Code hook, the OpenCode plugin, or the block in Codex's `AGENTS.md`.
- `kedvio optimize disable [--client <claude|opencode|codex>]`: Disables all optimization, or only the selected client, and removes unchanged managed configuration. Existing output artifacts are retained.
- `kedvio optimize status`: Shows whether output optimization is active across all supported clients.

```bash
kedvio optimize enable --client codex
kedvio optimize status
```

### `kedvio benchmark`

Runs opt-in offline micro-benchmarks measuring status checks, plan generation, transient hook execution latency, and ledger write throughput.

```bash
kedvio benchmark
```

### `kedvio update`

Updates installed tools and runtimes to newly pinned catalog versions.

Only clients that a tool is already set up for are changed. If Kedvio's install records for a tool are missing, unreadable or list no client, the update stops before changing anything and asks you to run `kedvio setup` for the clients you want.

An MCP tool that you switched off for a client stays off there, with no change to that client's registration or guidance files. `kedvio mcp enable <tool>` then registers the updated version. OpenCode keeps a switched-off server in its own config, so its entry is updated but stays `enabled: false`. If Kedvio cannot read whether a tool is switched off, the update stops before changing anything.

- `[TOOL]`: Target a specific tool for update (default: all).
- `-c`, `--check`: Check for a newer **Kedvio CLI release**, without installing. This does not check individual tools; a tool argument does not scope this release check.

For an explicit preview and per-tool results, see [reviewed tool updates](management.md#update-installed-tools). That interface requires a build advertising the corresponding management action.

```bash
# Update all installed tools
kedvio update

# Update a specific tool
kedvio update serena
```

### `kedvio rollback`

Rolls back a tool to its previously retained version.

- `[TOOL]`: The identifier of the tool to roll back (default: most recently updated tool).

```bash
# Roll back a specific tool
kedvio rollback serena

# Roll back the most recently updated tool
kedvio rollback
```

### `kedvio uninstall`

Removes the tools and their settings in each agent, and entries added by `kedvio mcp connect`. Content you edited, and hooks you moved or copied, are kept and named; an edited OpenCode optimizer plugin keeps running until you delete its file. A linked `CLAUDE.md` or `AGENTS.md` is edited at its target and the link stays. Removing a block leaves the rest of the file byte for byte. Instructions files without a Kedvio block are not touched. `*.kedvio-backup` files are kept and listed. In the data folder it deletes the files and folders that have Kedvio's own names. Folders such as `tools/rtk` and `runtimes/node` go with everything inside them. If there is anything else in the data folder, it stays, and so does the folder. If part of the clean-up fails, the command exits with an error that says which part, and keeps the program and its records, so you can run it again. For a damaged hook record, it names the hook to remove by hand first. A damaged `mcp connect` record is reported and its entry kept.

- `--purge`: Also deletes the `kedvio` program that is running. Without it, Kedvio asks, or keeps the program if you passed `--yes`.
- `--keep-cache`: Keeps the `cache` folder, and also recorded sizes, transcript counts, saved outputs, your Context7 key and the settings copies in `management/`.
- `--dry-run`: Previews uninstallation steps without removing installed tools or client configuration.
- `--yes`, `-y`: Skips confirmation prompts.

```bash
# Remove tools, settings and history
kedvio uninstall

# Also remove the program
kedvio uninstall --purge --yes
```

## Environment variables

| Variable                 | What it does                                                        | Default                                |
| :----------------------- | :------------------------------------------------------------------ | :------------------------------------- |
| `KEDVIO_ROOT`            | The folder for everything Kedvio stores. Must be a full path        | `~/Library/Application Support/Kedvio` |
| `KEDVIO_INSTALL_DIR`     | Where the install and uninstall scripts put or look for the program | `~/.local/bin`                         |
| `KEDVIO_VERSION`         | The release the install script downloads                            | The latest                             |
| `KEDVIO_NON_INTERACTIVE` | Set to stop `kedvio metrics` from asking questions                  | Unset                                  |
| `KEDVIO_METRICS_BIN`     | The `kedvio` program that hooks use to record sizes                 | Found automatically                    |
| `KEDVIO_RTK_BIN`         | The `rtk` program that RTK's Claude Code hook uses                  | Kedvio's own copy                      |
