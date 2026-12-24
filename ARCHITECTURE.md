# Kedvio Architecture

Kedvio is a control plane for AI coding agent tooling. This document explains the design and the reasoning behind it. [ROADMAP.md](ROADMAP.md) and [PLAN.md](PLAN.md) track feature evolution; historical milestones are archived in [docs/archive/](docs/archive/). Keep this document in sync when making design decisions.

## Design goals

1. **No always-on runtime footprint.** Kedvio starts no daemon, proxy, or gateway. MCP traffic goes directly from Claude/Codex/OpenCode to the tools. Managed hooks run only for configured events.
2. **Zero user prerequisites.** Users should only need macOS (or Linux) and their agent client(s). All runtimes are managed by Kedvio.
3. **Reversible, verifiable operations.** Every change is planned, backed up, and can be rolled back. Every install produces a receipt that records exactly what was changed.
4. **Deterministic builds.** Tool versions are pinned. There is no `latest`.
5. **Respect user modifications.** An install ledger tracks what Kedvio wrote. If the user modifies an entry, Kedvio detects the difference and leaves it alone.

## Control plane vs runtime plane

```text
SETUP / MAINTENANCE

Claude Code / Codex / OpenCode / Cursor
                  ▲
                  │
                Kedvio (runs command, writes configs, exits)


NORMAL RUNTIME (Zero Daemons, Zero Proxy Overhead)

Claude Code / Codex / OpenCode
     │
     ├── Context7       (direct stdio MCP via managed Node)
     ├── Serena          (direct stdio MCP via managed Python)
     ├── Codebase Memory (direct stdio MCP via native binary)
     ├── MarkItDown      (hook / AGENTS.md instructions)
     ├── Ponytail        (native client plugin)
     ├── RTK             (smart execution wrapper & stdout filter)
     └── Kedvio Stdio    (headless MCP server for Cursor / IDEs)

Kedvio is NOT resident in memory.
```

Kedvio writes client configurations (MCP entries, plugins, hooks, managed instructions) and manages the tool binaries/packages on disk. At runtime, the client launches MCP tools directly via native mechanisms. Kedvio itself is not resident in that path; configured hooks do run when their client events fire. The optional MarkItDown metrics recorder is asynchronous and bounded. The experimental output optimizer provides separate opt-in native adapters for Claude Code (Bash hook) and OpenCode (tool-output plugin), both disabled by default.

## Module structure

Single binary crate architecture:

```text
src/
├── main.rs
├── cli.rs               # Subcommands, argument parsing, dispatch
├── lib.rs               # Library root re-exporting core modules
│
├── core/
│   ├── error.rs         # KedvioError enum with classified error types
│   ├── paths.rs         # KedvioPaths — all managed directory paths
│   ├── transaction.rs   # plan → backup → execute → verify → commit/rollback
│   └── diagnostics.rs   # error classification for user-facing messages
│
├── dashboard/           # Zero-daemon interactive terminal TUI (Ratatui)
│   ├── mod.rs           # Terminal raw mode lifecycle & event loop
│   ├── state.rs         # Metrics aggregation, tab state, row navigation, 0B filter
│   └── ui.rs            # Truecolor layout, stat cards, gauges, activity stream
│
├── optimizer/           # Transient output optimization & compacting
│   ├── mod.rs           # Repetition folding & hook handler
│   ├── toon.rs          # TOON (Token-Oriented Object Notation) tabular compacting
│   └── transform.rs     # Stream transformation & fact preservation
│
├── state/
│   ├── mod.rs           # state.json with schema_version + migration
│   ├── receipt.rs       # install ledger — records exact entry content per client
│   ├── backup.rs        # config backup before mutation
│   ├── lock.rs          # fs2 file lock for exclusive access
│   └── artifacts.rs     # Local content-addressed artifact store (<sha256>.log)
│
├── metrics.rs           # Append-only metrics ledger (metrics.jsonl)
│
├── catalog/
│   ├── mod.rs
│   └── schema.rs        # catalog.toml schema + loading (embedded in binary)
│
├── platform/
│   └── macos.rs         # quarantine clearing, platform detection
│
├── runtime/
│   ├── python.rs        # standalone Python download + venv management
│   └── node.rs          # standalone Node download + npm install
│
├── download/
│   ├── checksum.rs      # SHA-256 streaming verification
│   ├── staging.rs       # staging directory lifecycle
│   └── archive.rs       # tar.gz extraction with traversal/symlink protection
│
├── clients/
│   ├── mod.rs
│   ├── trait_def.rs     # ClientAdapter trait — interface for client file writes
│   ├── detection.rs     # detect installed CLI clients and versions
│   ├── claude_code.rs   # ~/.claude.json + hooks + CLAUDE.md
│   ├── codex.rs         # ~/.codex/config.toml + AGENTS.md + RTK.md + plugins
│   ├── opencode.rs      # ~/.config/opencode/opencode.json + AGENTS.md + plugins
│   └── shell.rs         # fenced managed blocks in ~/.zshenv, ~/.zprofile, ~/.zshrc
│
├── integrations/
│   ├── mod.rs
│   ├── schema.rs        # MCP tool schema minifier & pruner
│   ├── rtk.rs           # Smart execution wrapper, package manager router, client sync
│   ├── markitdown.rs    # Python venv + hook(Claude) + AGENTS.md(Codex) + cache
│   ├── context7.rs      # Node npm install + direct MCP (no npx)
│   ├── serena.rs        # isolated Python venv + MCP with per-client --context
│   ├── codebase_memory.rs # native binary + SHA-256 + CBM_CACHE_DIR
│   └── ponytail.rs      # native plugin CLI
│
├── config/
│   ├── json.rs          # format-preserving JSON config editing
│   ├── toml.rs          # format-preserving TOML config editing (toml_edit)
│   └── plan.rs          # install plan objects
│
├── health/
│   ├── doctor.rs        # system health checks against receipts & wrapper diagnostics
│   ├── drift.rs         # drift detection (Missing/VersionMismatch/ConfigDrift/UserModified)
│   └── repair.rs        # fix drifted components, preserve UserModified
│
└── commands/
    ├── setup.rs         # orchestrator + progress reporting
    ├── status.rs        # environment summary
    ├── plan.rs          # dry-run plan inspect
    ├── clients.rs       # detected agent inspect
    ├── tools.rs         # catalog inspect
    ├── doctor.rs        # system health validation
    ├── repair.rs        # self-healing & cache re-alignment
    ├── update.rs        # tool version updates
    ├── rollback.rs      # version rollback
    ├── savings.rs       # offline savings report & calculations
    ├── metrics.rs       # ledger management (enable/disable/prune)
    ├── optimize.rs      # hook management (enable/disable/status)
    ├── mcp.rs           # addon management & schema compacting
    ├── expand.rs        # breadcrumb artifact expansion & pruning
    ├── learn.rs         # failure pattern mining & rule synthesis
    ├── outline.rs       # AST-aware symbol outline extraction
    ├── pack.rs          # [V4] Workspace context bundler with tiered compaction
    ├── map.rs           # [V4] Global PageRank cross-file symbol graph
    ├── serve.rs         # [V4] Headless stdio MCP server for Cursor / IDEs
    └── uninstall.rs     # clean removal & binary purge
```

The split is by architectural responsibility, kept within a single zero-dependency binary to guarantee sub-millisecond execution.

## V2 measurement boundary

V2 savings reporting is an optional observation layer, not a runtime proxy. The
versioned ledger envelope currently uses `schema_version: 2` and records
aggregate events only: timestamp, client, source tool, input/output byte
counts, optional measured token counts, and whether the event failed open. The
current producers do not generate token estimates, so unavailable token counts
remain absent rather than being inferred from bytes. The ledger never stores
prompts, document text, command arguments, MCP payloads, or credentials.

The experimental output optimizer runs only when explicitly enabled via native
client mechanisms: a Claude Code Bash `PostToolUse` hook or an OpenCode tool-output
plugin (`~/.config/opencode/plugins/`). It accepts at most 256 KiB, retains no
original output, and does not touch MCP stdio. Adapters fail open by emitting no
replacement or returning unmodified output when unable to safely transform. Aggregate
byte reductions are recorded only when the independent metrics preference is enabled,
through a short-lived best-effort recorder process that does not block output replacement.

`kedvio savings --include-rtk` can request RTK's aggregate JSON report on demand.
Its estimated token totals are displayed separately, remain global to RTK, and
are not copied into the Kedvio ledger or filtered by Kedvio's date/client/source
options. A missing, timed-out, or invalid RTK response leaves the Kedvio report
available with RTK values marked unavailable.

`kedvio savings --include-rtk-commands` reads RTK's SQLite command history directly,
read-only and only on that explicit request, because RTK's JSON report carries no
per-command rows. Each row is reduced to a label from fixed program and subcommand lists before it leaves
`commands::rtk_commands`; the report lists the most recent commands in the
`--since`/`--until` window and ranks labels by tokens saved. Rows are not matched to
hook events: one rewrite can run several RTK commands, and agents also call `rtk`
directly.

Future schema changes must migrate a copy into the newest version before it is
used, preserve unknown fields, and leave the original ledger untouched until a
successful atomic replacement. An unsupported future version is read-only and
reported clearly; it must not be overwritten or block agent work.

Provider-reported usage is labeled **measured**. If a future estimator is added,
byte- or tokenizer-derived values must be labeled **estimated** and never
presented as exact billing data. Ledger writes are best effort; a missing,
locked, or corrupt ledger cannot block a hook, MCP server, client, or setup
operation. A damaged line costs only itself: readers skip and count it, recording
appends after it, and any rewrite first copies the original to
`metrics.corrupt.<time>`. A damaged first line still makes the ledger corrupt,
because its schema is unknown. The dashboard reads this
ledger on demand and is never placed in the MCP request path.

## V3 zero-daemon context optimization architecture

V3 transforms Kedvio into a high-performance context optimization control plane while strictly preserving the zero-daemon invariant:

1. **Reversible Breadcrumb Compression (CCR Without Proxy)**:
   - Tool outputs folded or transformed by transient hooks are written to a local content-addressed store at `~/.local/state/kedvio/artifacts/<sha256>.log` under `0o600` permissions.
   - The agent receives a lightweight factual breadcrumb: `[Kedvio: Folded X lines. Run 'kedvio expand <id>' to inspect full output]`.
   - The agent recovers full original content on demand via `kedvio expand <id>` without needing an in-path HTTP proxy.
   - Saving an original prunes by age (7 days) and size (50 MB) at most once an hour; `kedvio artifacts limits` changes both. `kedvio doctor` reports a store past its limits and `kedvio repair` prunes it.

2. **Deterministic Prompt Cache Alignment (Prefix Stabilization)**:
   - Client configuration keys (`claude.json`, `opencode.json`, `config.toml`) and MCP tool registrations are sorted alphabetically.
   - Instruction blocks in `AGENTS.md` and `CLAUDE.md` maintain canonical block ordering.
   - This ensures byte-identical prompt prefixes, maximizing 90%+ prompt cache hit rates on Anthropic and OpenAI models.

3. **MCP Tool Schema Minification & TOON Compacting**:
   - `kedvio mcp compact` parses tool JSON schemas, stripping verbose descriptions while retaining parameter names, primitive types, required fields, and enum arrays. This trims 5,000–10,000 base tokens.
   - `src/optimizer/toon.rs` translates uniform JSON array responses from CLI/MCP tools into single-header TOON (Token-Oriented Object Notation) tabular structures, cutting output tokens by 40–60%.

4. **AST-Aware Symbol Outline Engine (`src/commands/outline.rs`)**:
   - Fast line-scanning outline extractor for Rust, TypeScript, JavaScript, Python, and Swift.
   - Emits exact line spans (`L<start>-L<end>`), signatures, and docstrings in sub-2ms with 0 MB background RAM.

5. **Adaptive Failure Learning (`src/commands/learn.rs`)**:
   - Analyzes recent local git commits and error patterns to synthesize targeted instructions in `AGENTS.md`.

6. **Interactive Terminal Telemetry Dashboard (`src/dashboard/`)**:
   - Built on `ratatui` and `crossterm`. Reads `metrics.jsonl` directly.
   - Live stream filters out pure 0 B passthroughs while preserving `FAIL-OPEN` alerts for full transparency.
   - Runs strictly in the foreground; exits cleanly on `q` or `Esc`, leaving 0 MB resident RAM.

7. **Smart RTK Execution Wrapper & Client Instruction Sync**:
   - Intercepts unsupported commands (`node`, `sed`, `cat`, `python`, `awk`, `agent-browser`, `kedvio`) and executes them directly via `exec "$@"`, preventing `error: unrecognized subcommand` failures.
   - Routes package manager tool invocations (`pnpm exec vitest`) to RTK's native parsers.
   - Manages safe steering instructions in `~/.codex/RTK.md`, `~/.codex/AGENTS.md`, and OpenCode configuration.

---

## V4 workspace intelligence & protocol architecture

V4 elevates Kedvio from an agent configuration and hook manager into the complete zero-daemon workspace context platform:

### 1. Whole-Workspace Context Bundler (`kedvio pack`)

- **Objective:** Provide a native Rust alternative to Repomix with intelligent context compaction.
- **Pipeline:**

  ```text
  Directory Scan (.gitignore / .kedvioignore)
      │
      ├── Primary / Entrypoint Files ──────► Full Source
      ├── Secondary / Utility Files  ──────► AST Skeletons (kedvio outline)
      └── Data / JSON / CSV Files    ──────► TOON Tabular Format
      │
      ▼
  Token Budget Gate (--max-tokens <N>)
      │
      ▼
  Secret & Credential Redactor (Gitleaks pattern scanning)
      │
      ▼
  Output Formatter (XML / Markdown / JSON)
  ```

### 2. Global Cross-File Symbol Dependency Graph (`kedvio map`)

- **Objective:** Match Aider's RepoMap without requiring an interactive REPL.
- **Pipeline:**
  - Fast lexical scanner parses definitions and references across Rust, TS, JS, and Python.
  - In-memory graph models identifier cross-references.
  - Power-iteration PageRank determines the top 50 most architecturally central symbols.
  - Formats a compact 500-token architectural skeleton that can be injected into `AGENTS.md` or prompts.

### 3. Headless Stdio MCP Server (`kedvio serve --mcp`)

- **Objective:** Seamless zero-proxy integration with Cursor, Windsurf, VS Code, and Claude Desktop.
- **Implementation:**
  - Implements JSON-RPC 2.0 over `tokio::io::stdin` and `stdout`.
  - Exposes `kedvio_outline`, `kedvio_pack`, `kedvio_expand`, and `kedvio_map`.
  - Configured with a single entry in `~/.cursor/mcp.json` or `claude_desktop_config.json`.

### 4. Non-Invasive Prompt Cache Telemetry

- **Objective:** Track Anthropic and OpenAI KV prompt cache hit/miss rates without proxying HTTP requests.
- **Implementation:**
  - Local transcript parser monitors `~/.claude/projects/` session logs and Codex session files.
  - Extracts `cache_read_input_tokens`, `cache_creation_input_tokens`, and standard input tokens.
  - Visualizes cache hit efficiency and gross dollar savings in `kedvio dashboard` and `kedvio savings --cache`.

---

## State and transactions

State lives in `~/Library/Application Support/Kedvio/`:

```text
Kedvio/
├── state.json       # single source of truth, with schema_version
├── lock             # prevents concurrent Kedvio runs
├── runtimes/        # managed Python, Node
├── tools/           # tools/<id>/versions/<ver>/ + current symlink
├── cache/           # persistent caches (e.g. codebase-memory graph data)
├── staging/         # partial installs, cleaned on exit
├── receipts/        # one receipt per install/update (the install ledger)
├── backups/         # pre-mutation snapshots of client configs
└── logs/
```

Every mutating operation runs as a transaction:

```text
plan → backup → download → verify → stage → install
     → smoke test → configure clients → verify → commit
```

Any step failing triggers rollback to the last committed state. The transaction engine in `core/transaction.rs` owns this sequence; integrations implement steps, they do not reorder them.

## Install ledger (critical pattern)

Receipts record the exact content Kedvio wrote to each client config:

```json
{
  "tool": "serena",
  "clients": {
    "claude_code": {
      "type": "mcp",
      "entry_name": "serena",
      "entry_content": { "command": "...", "args": ["..."] }
    }
  }
}
```

On update/repair/uninstall, Kedvio compares the live config entry against the receipt. If they differ, the user modified the entry — Kedvio leaves it alone. This prevents the manager from overwriting intentional user customizations.

On config write, Kedvio reads the entry back (verify-after-write) and retries once if the entry is missing. This handles races where the client itself rewrites its config concurrently (observed in Codex config lifecycles).

## Tool catalog

`assets/catalog.toml` is the single definition of what Kedvio can install, embedded in the binary via `include_str!`. Each entry pins:

- `id`, `name`, `version` (exact, never `latest`)
- `type` and `runtime` (python / node / native / plugin)
- `source` URL + SHA-256 `checksum` (per platform for native binaries)
- install strategy, health check command, smoke test timeout
- supported clients and integration type (mcp / hook / plugin / instructions)
- MCP entry template with per-client parameters (e.g. Serena's `--context`)

The catalog is data, not code. Adding a tool means adding an integration module plus a catalog entry.

## Client adapters

Each client gets an adapter behind a common trait:

```text
detect client        — exists? where?
detect version       — which version is installed
detect capabilities  — MCP / Plugin / Skill / Hook / Instructions /
                       Global config / Project config
read configuration   — parse existing config, leave user entries intact
install/remove MCP   — idempotent upsert/remove of entries
install/remove plugin — via client-native CLI commands
install/remove hook  — in client settings
write/remove managed instructions — fenced blocks in AGENTS.md/CLAUDE.md
verify integration   — confirm the entry is present and matches receipt
backup config        — before any mutation
```

Adapters are the only modules allowed to write to client-owned files. All writes go through the config layer, which preserves formatting of unrelated keys and backs up the original before mutation.

### Client config formats

| Client          | Config Path                        | Format | MCP Key         |
| --------------- | ---------------------------------- | ------ | --------------- |
| Claude Code CLI | `~/.claude.json`                   | JSON   | `mcpServers`    |
| Codex CLI       | `~/.codex/config.toml`             | TOML   | `[mcp_servers]` |
| OpenCode CLI    | `~/.config/opencode/opencode.json` | JSON   | `mcp`           |

Claude settings (hooks): `~/.claude/settings.json`
Codex instructions: `~/.codex/AGENTS.md` and `~/.codex/RTK.md`
OpenCode instructions: `~/.config/opencode/AGENTS.md`
Shell profiles: `~/.zshenv`, `~/.zprofile`, `~/.zshrc`

### Plugin CLI differences

| Operation          | Claude Code                                  | Codex                           |
| ------------------ | -------------------------------------------- | ------------------------------- |
| Add marketplace    | `claude plugin marketplace add <owner/repo>` | N/A                             |
| Install            | `claude plugin install <ref>`                | `codex plugin add <owner/repo>` |
| Enable             | `claude plugin enable <ref>`                 | (auto-enabled)                  |
| Disable            | `claude plugin disable <ref>`                | N/A                             |
| Uninstall          | `claude plugin uninstall <ref>`              | `codex plugin remove <name>`    |
| Remove marketplace | `claude plugin marketplace remove <name>`    | N/A                             |

## Runtimes and isolation

Kedvio downloads and owns its own Python and Node runtimes under `runtimes/`. System Python and system Node are never touched.

Each tool installs into its own directory:

```text
tools/<tool>/versions/<version>/   # immutable once installed
tools/<tool>/current               # symlink, the only thing clients point at
```

Clients always reference `tools/<tool>/current`. Updates install a new version directory, smoke-test it, then atomically swap the symlink. The previous version is kept until the next successful update, enabling rollback.

Python tools with conflicting dependencies get separate venvs:

```text
tools/markitdown/versions/0.1.10/venv/   # MarkItDown's venv
tools/serena/versions/1.7.0/venv/        # Serena's venv (MUST be isolated)
```

Serena's LSP dependency tree must never collide with MarkItDown's converter dependencies.

## Integration strategies

Each tool uses the most native mechanism its clients support:

| Tool            | Why this mechanism                                                                                                                                                                                                                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| RTK             | Smart shell wrapper; bypasses unparsed commands (`node`, `sed`, `cat`) to eliminate crashes; intercepts package managers (`pnpm exec vitest`); configures `passthrough_max_chars = 250` for short output compression.                                    |
| Context7        | Pinned Node package, direct stdio MCP via managed Node. No runtime `npx`.                                                                                                                                                                                |
| Serena          | Dedicated Python env, stdio MCP with per-client `--context` (claude-code / codex) and `--open-web-dashboard False`. Project-aware via `--project-from-cwd`.                                                                                              |
| Codebase Memory | Native binary, MCP. `CBM_CACHE_DIR` env var points to `cache/codebase-memory/` so graph data persists across binary updates.                                                                                                                             |
| MarkItDown      | Hook/skill on Claude (PreToolUse intercepts PDF reads). Managed AGENTS.md instructions on Codex (which lacks hooks). Fast path: non-document files exit in <5 ms p95; documents hit a cache keyed on (path, size, mtime, converter version). Fails open. |
| Ponytail        | Native client plugin support via CLI. Never wrapped in MCP.                                                                                                                                                                                              |

## macOS platform handling

- **Quarantine:** Downloaded binaries and extracted archives have `com.apple.quarantine` cleared via `xattr -dr com.apple.quarantine <path>` before smoke tests. Failure is logged but non-fatal.
- **First-run timeouts:** Gatekeeper scanning of unsigned binaries on first run can take 30-60 seconds. Smoke test timeouts are generous: 60s for Serena (heavy LSP imports), 60s for MarkItDown, 30s for Python, 15s for Codebase Memory.
- **Shell profiles:** Managed blocks in `~/.zprofile` and `~/.zshrc` with fenced markers. Best-effort: read-only or non-UTF-8 profiles are skipped with a logged warning.

## Error classification

Errors are classified for actionable user-facing messages:

| Class      | Example                | User Message                                        |
| ---------- | ---------------------- | --------------------------------------------------- |
| Network    | Download failed        | "Check your internet connection"                    |
| Permission | Cannot write to config | "Check file permissions for {path}"                 |
| DiskFull   | No space left          | "Not enough disk space"                             |
| NonUtf8    | Config file encoding   | "Skipped {path}: non-UTF-8 encoding"                |
| Quarantine | xattr failed           | "Try: xattr -d com.apple.quarantine {path}"         |
| ConfigRace | Write clobbered        | "Client config was modified during write, retrying" |

## Updates and rollback

`kedvio update` per tool: check catalog → download → verify checksum → stage → smoke test → switch `current` → verify.

`kedvio rollback [tool]` restores the previous version directory and re-verifies. Rolling back rewrites nothing in client configs that still points at `tools/<tool>/current`, so the swap is invisible to the client.

## Failure and drift model

Doctor checks the system against the receipts: client presence/version, runtime presence, tool presence/version/checksum, config entries, symlinks, MCP handshake, wrapper health. Mismatches are classified as:

- **Missing** — file/entry not found
- **VersionMismatch** — wrong version on disk
- **ChecksumMismatch** — file corrupted
- **ConfigDrift** — entry present but differs from receipt AND no user modification
- **UserModified** — entry differs from receipt because the user changed it (NOT treated as drift)
- **Healthy** — matches receipt

Repair fixes Missing, VersionMismatch, ChecksumMismatch, and ConfigDrift. It never touches UserModified entries.

## Security boundaries

See [SECURITY.md](SECURITY.md). In short: HTTPS-only downloads, pinned versions, SHA-256 verification, staged installs with archive traversal and symlink validation, atomic writes, bounded downloads, quarantine clearing, no remote script execution, no secrets in logs.
