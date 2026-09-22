# Kedvio — V1 Implementation Plan

> **For agentic workers:** Use the executing-plans skill to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a local-first CLI tool manager that installs, configures, updates, repairs, and removes MCP servers, plugins, skills, and hooks for Claude and Codex — with zero runtime overhead.

**Architecture:** Rust single-binary control plane. Kedvio writes client configurations and manages tool binaries on disk. At runtime, clients launch tools directly — Kedvio is not running. Inspired by Headroom Desktop's architecture (validated the same 5-tool setup independently) but 10× lighter: no proxy, no billing, no telemetry, no GUI.

**Tech Stack:** Rust (stable), clap, serde/serde_json, toml/toml_edit, reqwest/rustls, sha2, semver, directories, fs2, tracing, thiserror, indicatif

**Spec:** This file is the spec. See also [ARCHITECTURE.md](ARCHITECTURE.md) and [SECURITY.md](SECURITY.md).

## Global Constraints

```text
Language:           Rust (stable)
Platform V1:        macOS 14+, Apple Silicon (aarch64-apple-darwin)
Binary:             single crate, single binary
License:            MIT OR Apache-2.0
State directory:    ~/Library/Application Support/Kedvio/
Config format:      Claude = JSON, Codex = TOML
No daemon:          0 background processes after setup
No proxy:           0 ms runtime overhead
No latest:          all versions pinned with SHA-256
No system runtimes: managed Python + managed Node only
No Docker:          no containers anywhere
```

## Code Quality & Documentation Rules

- **No Milestone/Phase Numbers in Code**: Never include implementation phase numbers or milestones (e.g., `//! Phase 7 tests:`, `// Added in Phase 3`) in source code, docstrings, or test headers. Code and tests are permanent project artifacts, while plan phases are temporary progress milestones. Focus comments and docstrings exclusively on component functionality, architecture, and behavior.
- **Strict Lint Compliance**: Zero warnings on `cargo clippy --all-targets` and `cargo fmt --check`. All public items must have comprehensive documentation comments (`missing_docs = "warn"`).


## Supported Clients

| Client | Config Location | Format | MCP Key |
|---|---|---|---|
| Claude Code | `~/.claude.json` | JSON | `mcpServers` |
| Claude Desktop | `~/Library/Application Support/Claude/claude_desktop_config.json` | JSON | `mcpServers` |
| Codex CLI | `~/.codex/config.toml` | TOML | `[mcp_servers]` |
| Codex App | Same as CLI | TOML | `[mcp_servers]` |
| OpenCode | `~/.config/opencode/opencode.json` | JSON | `mcp` |

## Managed Tools

| Tool | Runtime | Integration | Isolation |
|---|---|---|---|
| MarkItDown | Python (managed) | Hook / Skill / AGENTS.md | Own venv |
| Context7 | Node (managed) | MCP (stdio) | Own node_modules |
| Serena | Python (managed) | MCP (stdio) | Own venv (mandatory) |
| Codebase Memory | Native binary | MCP (stdio) | Own binary + cache |
| Ponytail | — | Plugin (native CLI) | Client-managed |
| RTK | Native binary | Hook / Shell wrapper | Own binary |

## Non-Goals for V1

```text
GUI / TUI beyond CLI
MCP gateway or proxy
LLM proxy or compression
Daemon or background process
Model routing or orchestration
Remote service or cloud
Marketplace or user-contributed catalog
Windows or Linux support
Telemetry (not even optional in V1)
```

---

# Phase 1 — Rust CLI Skeleton + Paths + Logging

**Goal:** Working CLI binary with subcommand routing, managed paths, and structured logging.

**Files:**

- Create: `src/main.rs`
- Create: `src/cli.rs`
- Create: `src/core/mod.rs`
- Create: `src/core/error.rs`
- Create: `src/core/paths.rs`
- Modify: `Cargo.toml` (add `indicatif`, `tracing-subscriber`)
- Test: `tests/cli_smoke.rs`

**Interfaces:**

- Produces: `KedvioPaths` struct (all managed directories), `KedvioError` enum, CLI subcommand dispatch

**Acceptance criteria:**

- [ ] `kedvio --version` prints version
- [ ] `kedvio --help` lists all subcommands
- [ ] `kedvio setup`, `status`, `doctor`, `repair`, `update`, `rollback`, `uninstall`, `clients`, `tools`, `plan` all parse (print placeholder messages)
- [ ] `KedvioPaths` resolves `~/Library/Application Support/Kedvio/` and creates subdirectories on first access
- [ ] Structured logging via `tracing` with `--verbose` flag
- [ ] `cargo fmt --check && cargo clippy -- -D warnings && cargo test` all pass

**Detail — Subcommands:**

```rust
// src/cli.rs
#[derive(clap::Parser)]
enum Command {
    Setup { dry_run: bool, yes: bool, json: bool },
    Status,
    Doctor,
    Repair,
    Update { tool: Option<String>, check: bool },
    Rollback { tool: Option<String> },
    Uninstall { keep_cache: bool },
    Clients,
    Tools,
    Plan,
}
```

**Detail — Paths:**

```rust
// src/core/paths.rs
pub struct KedvioPaths {
    pub root:     PathBuf, // ~/Library/Application Support/Kedvio/
    pub runtimes: PathBuf, // root/runtimes/
    pub tools:    PathBuf, // root/tools/
    pub cache:    PathBuf, // root/cache/
    pub staging:  PathBuf, // root/staging/
    pub receipts: PathBuf, // root/receipts/
    pub backups:  PathBuf, // root/backups/
    pub logs:     PathBuf, // root/logs/
    pub lock:     PathBuf, // root/lock
    pub state:    PathBuf, // root/state.json
}
```

**Detail — Error types:**

```rust
// src/core/error.rs
#[derive(thiserror::Error, Debug)]
pub enum KedvioError {
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("Smoke test failed for {tool}: {detail}")]
    SmokeTestFailed { tool: String, detail: String },
    #[error("Client config race: {client} config was modified during write")]
    ConfigRace { client: String },
    #[error("Permission denied: {path}")]
    PermissionDenied { path: PathBuf },
    #[error("Disk full")]
    DiskFull,
    #[error("Non-UTF-8 file: {path}")]
    NonUtf8 { path: PathBuf },
    #[error("Quarantine removal failed: {path}")]
    QuarantineFailed { path: PathBuf },
    #[error("{0}")]
    Other(String),
}
```

---

# Phase 2 — State, Locking, and Transaction Engine

**Goal:** File-based state management with process locking and transactional install/rollback.

**Files:**

- Create: `src/core/transaction.rs`
- Create: `src/state/mod.rs`
- Create: `src/state/lock.rs`
- Create: `src/state/receipt.rs`
- Create: `src/state/backup.rs`
- Test: `tests/transaction_test.rs`
- Test: `tests/state_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`, `KedvioError`
- Produces: `StateLock`, `Receipt`, `StateFile`, `Transaction`, `BackupManager`

**Acceptance criteria:**

- [ ] `StateLock` acquires exclusive file lock via `fs2`; second process fails with clear error
- [ ] `StateFile` reads/writes `state.json` with schema version field for future migrations
- [ ] `Receipt` records: tool id, version, checksum, installed paths, client config changes (exact content written), timestamp
- [ ] `Transaction` runs: plan → backup → execute → verify → commit (or rollback)
- [ ] On any step failure, rollback restores backups and cleans staging
- [ ] Staging directory is cleaned on process exit (even on panic, via `Drop`)
- [ ] All tests pass with `tempfile` fixtures

**Detail — state.json schema:**

```json
{
  "schema_version": 1,
  "installed_tools": {},
  "configured_clients": {},
  "last_setup": null
}
```

**Detail — Receipt (install ledger):**

```json
{
  "tool": "serena",
  "version": "1.7.0",
  "checksum": "sha256:...",
  "installed_at": "2026-09-19T08:00:00Z",
  "paths": ["tools/serena/versions/1.7.0/"],
  "clients": {
    "claude_code": {
      "type": "mcp",
      "entry_name": "serena",
      "entry_content": {
        "command": "/path/to/serena",
        "args": ["start-mcp-server", "--project-from-cwd", "--context", "claude-code", "--open-web-dashboard", "False"]
      }
    },
    "codex": {
      "type": "mcp",
      "entry_name": "serena",
      "entry_content": {
        "command": "/path/to/serena",
        "args": ["start-mcp-server", "--project-from-cwd", "--context", "codex", "--open-web-dashboard", "False"]
      }
    }
  }
}
```

The `entry_content` field is compared against the live config to detect user modifications. If the live entry differs from the receipt, the user modified it — leave it alone.

---

# Phase 3 — Download, Checksum, Staging, and Quarantine

**Goal:** Secure download pipeline with SHA-256 verification, staging, archive extraction, and macOS quarantine clearing.

**Files:**

- Create: `src/download/mod.rs`
- Create: `src/download/checksum.rs`
- Create: `src/download/staging.rs`
- Create: `src/download/archive.rs`
- Create: `src/platform/mod.rs`
- Create: `src/platform/macos.rs`
- Test: `tests/download_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`, `KedvioError`
- Produces: `download_and_verify(url, sha256, dest) -> Result<PathBuf>`, `extract_archive(archive, dest) -> Result<()>`, `clear_quarantine(path) -> Result<()>`, `atomic_rename(src, dest) -> Result<()>`

**Acceptance criteria:**

- [ ] Downloads over HTTPS only (reqwest with rustls)
- [ ] SHA-256 verified before moving out of staging; `ChecksumMismatch` error on failure
- [ ] Download size limit (500 MB) and timeout (5 min)
- [ ] Progress bar via `indicatif` showing download percentage and speed
- [ ] Archive extraction rejects paths containing `..` or absolute paths (archive traversal)
- [ ] Archive extraction rejects symlinks pointing outside staging root
- [ ] `clear_quarantine` runs `xattr -d com.apple.quarantine <path>` recursively; logs warning on failure but does not abort
- [ ] `atomic_rename` uses `std::fs::rename` (same filesystem guaranteed in staging)
- [ ] All tests pass with mock HTTP server (`tests/fixtures/`)

**Detail — macOS quarantine:**

```rust
// src/platform/macos.rs
pub fn clear_quarantine(path: &Path) -> Result<()> {
    let status = Command::new("xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(path)
        .stderr(Stdio::null())
        .status();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => { tracing::warn!("quarantine clear failed for {}", path.display()); Ok(()) }
        Err(e) => { tracing::warn!("xattr not available: {e}"); Ok(()) }
    }
}
```

---

# Phase 4 — Tool Catalog

**Goal:** Static catalog defining all managed tools with pinned versions, checksums, and install strategies.

**Files:**

- Create: `assets/catalog.toml`
- Create: `src/catalog/mod.rs`
- Create: `src/catalog/schema.rs`
- Test: `tests/catalog_test.rs`

**Interfaces:**

- Consumes: nothing
- Produces: `Catalog`, `ToolEntry`, `load_catalog() -> Result<Catalog>`

**Acceptance criteria:**

- [ ] `catalog.toml` is embedded in the binary via `include_str!`
- [ ] Every tool has: id, name, version (exact), type, source URL, sha256, runtime, install strategy, health check command, supported clients, MCP entry template
- [ ] No `latest` anywhere — linter test that greps for it
- [ ] `ToolEntry` enum covers: `Python { isolated: bool }`, `Node`, `Native { platform_checksums }`, `Plugin { marketplace, marketplace_name, plugin_ref }`
- [ ] All tests pass

**Detail — catalog.toml:**

```toml
[meta]
schema_version = 1

[tools.markitdown]
name = "MarkItDown"
version = "0.1.2"
type = "python"
isolated = true
pip_package = "markitdown"
runtime = "python"
health_check = ["markitdown", "--version"]
smoke_test_timeout_secs = 60
supported_clients = ["claude_code", "claude_desktop", "codex"]
integration = "hook_and_instructions"

[tools.context7]
name = "Context7"
version = "4.0.6"
type = "node"
npm_package = "@upstash/context7-mcp"
runtime = "node"
health_check_timeout_secs = 30
supported_clients = ["claude_code", "claude_desktop", "codex"]
integration = "mcp"

[tools.context7.mcp_entry]
# Exact entry written to client configs
# Paths are templated with {runtime_node} and {tool_dir}
command = "{runtime_node}"
args = ["{tool_dir}/node_modules/@upstash/context7-mcp/dist/index.js"]

[tools.serena]
name = "Serena"
version = "1.7.0"
type = "python"
isolated = true  # MANDATORY — LSP deps must not collide with MarkItDown
pip_package = "serena-agent"
runtime = "python"
health_check = ["serena", "--version"]
smoke_test_timeout_secs = 60
supported_clients = ["claude_code", "codex"]
integration = "mcp"

[tools.serena.mcp_entry]
command = "{tool_dir}/bin/serena"
# --context is per-client, handled by the adapter
base_args = ["start-mcp-server", "--project-from-cwd", "--open-web-dashboard", "False"]

[tools.serena.context_per_client]
claude_code = "claude-code"
codex = "codex"

[tools.codebase-memory]
name = "Codebase Memory"
version = "0.10.8"
type = "native"
runtime = "none"
health_check = ["codebase-memory-mcp", "--version"]
smoke_test_timeout_secs = 15
supported_clients = ["claude_code", "claude_desktop", "codex"]
integration = "mcp"
cache_env_var = "CBM_CACHE_DIR"

[tools.codebase-memory.mcp_entry]
command = "{tool_dir}/codebase-memory-mcp"
env = { CBM_CACHE_DIR = "{cache_dir}/codebase-memory" }

[tools.codebase-memory.checksums]
aarch64-apple-darwin = "sha256:9bd840dfb3ec7eaef4f310382057adaa5b0e904df883104d03ffcf39836afd07"

[tools.codebase-memory.download_urls]
aarch64-apple-darwin = "https://github.com/user/codebase-memory/releases/download/v0.10.8/codebase-memory-mcp-aarch64-apple-darwin.tar.gz"

[tools.ponytail]
name = "Ponytail"
type = "plugin"
version = "latest"  # plugins are marketplace-managed; no pinning
marketplace = "DietrichGebert/ponytail"
marketplace_name = "ponytail"
plugin_ref = "ponytail@ponytail"
supported_clients = ["claude_code", "codex"]
integration = "plugin"
```

---

# Phase 5 — Client Detection and Adapter Trait

**Goal:** Detect installed clients, their versions, and capabilities. Define the adapter trait that all client-specific code implements.

**Files:**

- Create: `src/clients/mod.rs`
- Create: `src/clients/trait_def.rs`
- Create: `src/clients/detection.rs`
- Test: `tests/client_detection_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`
- Produces: `ClientAdapter` trait, `DetectedClient`, `detect_all_clients() -> Vec<DetectedClient>`

**Acceptance criteria:**

- [ ] Detects Claude Code by checking `which claude` and `~/.claude.json` existence
- [ ] Detects Claude Desktop by checking `~/Library/Application Support/Claude/claude_desktop_config.json`
- [ ] Detects Codex by checking `which codex` and `~/.codex/config.toml` existence
- [ ] Reports version for each detected client
- [ ] `kedvio clients` prints detection results
- [ ] All tests pass

**Detail — ClientAdapter trait:**

```rust
pub trait ClientAdapter {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn detect(&self) -> Option<DetectedClient>;
    fn capabilities(&self) -> Vec<Capability>;

    // Config operations — these are the ONLY functions that touch client files
    fn read_mcp_entry(&self, name: &str) -> Result<Option<McpEntry>>;
    fn write_mcp_entry(&self, name: &str, entry: &McpEntry) -> Result<()>;
    fn remove_mcp_entry(&self, name: &str) -> Result<bool>;
    fn verify_mcp_entry(&self, name: &str, expected: &McpEntry) -> Result<bool>;

    fn install_plugin(&self, addon: &PluginAddon) -> Result<()>;
    fn remove_plugin(&self, addon: &PluginAddon) -> Result<()>;

    fn install_hook(&self, hook: &HookSpec) -> Result<()>;
    fn remove_hook(&self, hook: &HookSpec) -> Result<()>;

    fn write_managed_instructions(&self, tool: &str, content: &str) -> Result<()>;
    fn remove_managed_instructions(&self, tool: &str) -> Result<()>;

    // Config backup
    fn backup_config(&self, backup_dir: &Path) -> Result<PathBuf>;
}

pub enum Capability { Mcp, Plugin, Hook, Instructions, GlobalConfig, ProjectConfig }
```

---

# Phase 6 — Claude Code Adapter

**Goal:** Full adapter implementation for Claude Code.

**Files:**

- Create: `src/clients/claude_code.rs`
- Create: `src/config/mod.rs`
- Create: `src/config/json.rs`
- Test: `tests/claude_code_adapter_test.rs`

**Interfaces:**

- Consumes: `ClientAdapter` trait, `KedvioPaths`
- Produces: `ClaudeCodeAdapter` implementing `ClientAdapter`

**Acceptance criteria:**

- [ ] Reads/writes `~/.claude.json` preserving all user entries outside `mcpServers`
- [ ] Uses `serde_json` with format preservation (serialize with pretty-print matching original indent)
- [ ] Backs up config before any write
- [ ] `write_mcp_entry` + `verify_mcp_entry` pattern: write, then read back and verify; retry once on mismatch (handles race with Claude rewriting its own config)
- [ ] `install_hook` writes to `~/.claude/settings.json` under `hooks.PreToolUse`
- [ ] `write_managed_instructions` writes a fenced managed block to `.claude/CLAUDE.md`
- [ ] `remove_mcp_entry` only removes entries whose content matches the receipt (install ledger check)
- [ ] Tests cover: clean config, existing config with user MCPs, config modified after write, non-UTF-8 config (skip gracefully)

**Detail — Install Ledger Check (critical pattern from Headroom):**

```rust
fn remove_mcp_entry(&self, name: &str) -> Result<bool> {
    let live = self.read_mcp_entry(name)?;
    let receipt = self.load_receipt(name)?;
    match (live, receipt) {
        (Some(live_entry), Some(receipt_entry)) => {
            if live_entry == receipt_entry.entry_content {
                // We wrote this, safe to remove
                self.do_remove(name)
            } else {
                // User modified it, leave it
                tracing::info!("{name}: entry was user-modified, leaving it");
                Ok(false)
            }
        }
        (Some(_), None) => {
            // No receipt = we didn't install this
            tracing::info!("{name}: not installed by Kedvio, leaving it");
            Ok(false)
        }
        (None, _) => Ok(false), // Already gone
    }
}
```

---

# Phase 7 — Claude Desktop + Codex + OpenCode Adapters

**Goal:** Adapters for Claude Desktop, Codex (CLI + App share the same config), and OpenCode.

**Files:**

- Create: `src/clients/claude_desktop.rs`
- Create: `src/clients/codex.rs`
- Create: `src/clients/opencode.rs`
- Create: `src/config/toml.rs`
- Test: `tests/claude_desktop_adapter_test.rs`
- Test: `tests/codex_adapter_test.rs`
- Test: `tests/opencode_adapter_test.rs`

**Interfaces:**

- Consumes: `ClientAdapter` trait, `KedvioPaths`
- Produces: `ClaudeDesktopAdapter`, `CodexAdapter`, `OpenCodeAdapter`

**Acceptance criteria:**

- [x] `ClaudeDesktopAdapter` reads/writes `~/Library/Application Support/Claude/claude_desktop_config.json`
- [x] `CodexAdapter` reads/writes `~/.codex/config.toml` using `toml_edit` for format-preserving edits
- [x] Codex adapter handles TOML MCP format (different from Claude's JSON)
- [x] Codex `write_managed_instructions` writes fenced block to `~/.codex/AGENTS.md` (for MarkItDown fallback since Codex lacks PreToolUse hooks)
- [x] `OpenCodeAdapter` reads/writes `~/.config/opencode/opencode.json` preserving formatting
- [x] OpenCode adapter handles OpenCode MCP schema (`mcp.<id>` with `type = "local"`, `command = [...]`, `enabled = true`)
- [x] All implement verify-after-write with retry
- [x] All implement install ledger check on remove

**Detail — OpenCode JSON MCP entry:**

```json
{
  "mcp": {
    "serena": {
      "type": "local",
      "command": ["/path/to/serena", "start-mcp-server", "--project-from-cwd", "--context", "opencode", "--open-web-dashboard", "False"],
      "enabled": true
    }
  }
}
```

**Detail — Codex TOML MCP entry:**

```toml
[mcp_servers.serena]
command = "/path/to/serena"
args = ["start-mcp-server", "--project-from-cwd", "--context", "codex", "--open-web-dashboard", "False"]
```

**Detail — Codex Plugin CLI commands:**

```rust
// Install: codex plugin add DietrichGebert/ponytail
// The exact CLI commands for plugins differ from Claude:
//   Claude: claude plugin marketplace add → plugin install → plugin enable
//   Codex:  codex plugin add (auto-enabled)
// Uninstall:
//   Claude: claude plugin disable → plugin uninstall → plugin marketplace remove
//   Codex:  codex plugin remove
```

**Detail — Fenced managed block for AGENTS.md:**

```markdown
<!-- BEGIN KEDVIO MANAGED: markitdown -->
## Document Conversion (Kedvio-managed)
For PDF, DOCX, PPTX, XLSX files: run `markitdown <path>` to convert to
Markdown before reading. The `markitdown` command is on PATH.
<!-- END KEDVIO MANAGED: markitdown -->
```

---

# Phase 8 — Shell Profile Manager

**Goal:** Write and remove fenced managed blocks in shell profiles for PATH exports.

**Files:**

- Create: `src/clients/shell.rs`
- Test: `tests/shell_profile_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`
- Produces: `ShellManager { ensure_path_block, remove_path_block, targets }`

**Acceptance criteria:**

- [x] Targets: `~/.zprofile`, `~/.zshrc` (macOS default shell is zsh)
- [x] Writes fenced blocks with `# BEGIN KEDVIO MANAGED` / `# END KEDVIO MANAGED` markers
- [x] Never modifies content outside fenced blocks
- [x] Best-effort: tolerates read-only profiles (log warning, continue) and non-UTF-8 profiles (skip, log warning)
- [x] `remove_path_block` only removes blocks with Kedvio markers
- [x] Tests cover: no profile exists, existing profile with user content, non-UTF-8 profile, read-only profile

**Detail — PATH export block:**

```bash
# BEGIN KEDVIO MANAGED — do not edit
export PATH="$HOME/Library/Application Support/Kedvio/tools/markitdown/current/bin:$PATH"
# END KEDVIO MANAGED
```

---

# Phase 9 — Managed Python Runtime

**Goal:** Download and manage a standalone Python distribution for MarkItDown and Serena.

**Files:**

- Create: `src/runtime/mod.rs`
- Create: `src/runtime/python.rs`
- Test: `tests/runtime_python_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`, download pipeline, staging, quarantine
- Produces: `PythonRuntime { ensure_installed, create_venv, python_path, pip_path }`

**Acceptance criteria:**

- [x] Downloads python-build-standalone release for aarch64-apple-darwin
- [x] SHA-256 verified
- [x] Extracted to `runtimes/python/`
- [x] Quarantine cleared after extraction
- [x] `create_venv(name)` creates isolated venv under `tools/<name>/versions/<version>/venv/`
- [x] Smoke test: `python3 --version` succeeds
- [x] First-run timeout: 30 seconds (Gatekeeper scanning)
- [x] Progress bar during download
- [x] Lazy download: Python only downloaded if a Python tool is being installed

**Detail — Standalone Python source:**

```text
Source: https://github.com/indygreg/python-build-standalone/releases
Release: 20251014
Archive: cpython-3.12.*-aarch64-apple-darwin-install_only.tar.gz
Size: ~40 MB compressed
```

---

# Phase 10 — Managed Node Runtime

**Goal:** Download and manage a standalone Node.js distribution for Context7.

**Files:**

- Create: `src/runtime/node.rs`
- Test: `tests/runtime_node_test.rs`

**Interfaces:**

- Consumes: `KedvioPaths`, download pipeline
- Produces: `NodeRuntime { ensure_installed, npm_install, node_path, npm_path }`

**Acceptance criteria:**

- [x] Downloads official Node.js LTS binary for darwin-arm64
- [x] SHA-256 verified
- [x] Extracted to `runtimes/node/`
- [x] Quarantine cleared
- [x] `npm_install(package, version, dest)` runs `npm install <package>@<version>` into target dir
- [x] Smoke test: `node --version` succeeds
- [x] Lazy download: Node only downloaded if Context7 is being installed
- [x] Progress bar during download

---

# Phase 11 — Integration: Context7

**Goal:** Install Context7 as pinned Node package with direct MCP registration (no runtime npx).

**Files:**

- Create: `src/integrations/mod.rs`
- Create: `src/integrations/context7.rs`
- Test: `tests/integration_context7_test.rs`

**Interfaces:**

- Consumes: `NodeRuntime`, `ClientAdapter`, `Transaction`, `Catalog`
- Produces: `Context7Integration { install, uninstall, health_check, update }`

**Acceptance criteria:**

- [x] Installs `@upstash/context7-mcp@4.0.6` into `tools/context7/versions/4.0.6/`
- [x] Creates `tools/context7/current` symlink
- [x] Registers MCP entry with all detected clients pointing to managed Node + installed package:
  ```json
  {
    "command": "~/Library/.../runtimes/node/bin/node",
    "args": ["~/Library/.../tools/context7/current/node_modules/@upstash/context7-mcp/dist/index.js"]
  }
  ```
- [x] Smoke test: MCP handshake via stdio
- [x] Receipt created with exact entry content per client
- [x] Uninstall removes MCP entries (only if receipt matches) and tool directory
- [x] Update: install new version, smoke test, atomic symlink swap

---

# Phase 12 — Integration: MarkItDown

**Goal:** Install MarkItDown with hook integration for Claude and AGENTS.md instructions for Codex.

**Files:**

- Create: `src/integrations/markitdown.rs`
- Create: `assets/hooks/markitdown-pretooluse.sh`
- Test: `tests/integration_markitdown_test.rs`

**Interfaces:**

- Consumes: `PythonRuntime`, `ClientAdapter`, `Transaction`, `Catalog`
- Produces: `MarkItDownIntegration { install, uninstall, health_check }`

**Acceptance criteria:**

- [x] Creates isolated venv at `tools/markitdown/versions/0.1.2/venv/`
- [x] Installs `markitdown` via pip into the venv
- [x] Smoke test: `markitdown --version` succeeds (60s timeout for first-run Gatekeeper)
- [x] Claude Code: installs PreToolUse hook that intercepts PDF/DOCX/PPTX/XLSX reads
- [x] Codex: writes managed instruction block to `~/.codex/AGENTS.md`
- [x] Claude Desktop: registers as needed based on capabilities
- [x] Shell profile: adds markitdown to PATH via managed block
- [x] Hook fast path: non-document files exit in <5ms (extension check only)
- [x] Hook cache: keyed on (absolute_path, size, mtime, markitdown_version)
- [x] Fail open: conversion errors log warning and pass original file through
- [x] Receipt records per-client integration type (hook vs instructions)

**Detail — PreToolUse hook:**

```bash
#!/bin/bash
# BEGIN KEDVIO MANAGED: markitdown
MARKITDOWN="$HOME/Library/Application Support/Kedvio/tools/markitdown/current/venv/bin/markitdown"
EXT="${1##*.}"
case "$EXT" in
  pdf|docx|pptx|xlsx|PDF|DOCX|PPTX|XLSX)
    "$MARKITDOWN" "$1" 2>/dev/null || cat "$1"
    ;;
  *)
    cat "$1"
    ;;
esac
# END KEDVIO MANAGED: markitdown
```

---

# Phase 13 — Integration: Serena

**Goal:** Install Serena in a dedicated isolated Python environment with per-client `--context` profiles.

**Files:**

- Create: `src/integrations/serena.rs`
- Test: `tests/integration_serena_test.rs`

**Interfaces:**

- Consumes: `PythonRuntime`, `ClientAdapter`, `Transaction`, `Catalog`
- Produces: `SerenaIntegration { install, uninstall, health_check }`

**Acceptance criteria:**

- [x] Creates **dedicated** venv at `tools/serena/versions/1.7.0/venv/` (never shares with MarkItDown)
- [x] Installs `serena-agent==1.7.0` via pip
- [x] Smoke test: `serena --version` succeeds (60s timeout for cold LSP import)
- [x] Registers MCP with **per-client `--context`** values:
  - Claude Code: `--context claude-code`
  - Codex: `--context codex`
- [x] All MCP entries include `--open-web-dashboard False` (prevent browser launch)
- [x] All MCP entries include `--project-from-cwd`
- [x] Receipt records per-client args (they differ)
- [x] Uninstall uses install ledger: only removes entries matching receipt

**Detail — Claude MCP entry:**

```json
{
  "command": "~/Library/.../tools/serena/current/venv/bin/serena",
  "args": ["start-mcp-server", "--project-from-cwd", "--context", "claude-code", "--open-web-dashboard", "False"]
}
```

**Detail — Codex MCP entry:**

```toml
[mcp_servers.serena]
command = "~/Library/.../tools/serena/current/venv/bin/serena"
args = ["start-mcp-server", "--project-from-cwd", "--context", "codex", "--open-web-dashboard", "False"]
```

---

# Phase 14 — Integration: Codebase Memory

**Goal:** Install native binary with SHA-256 verification, atomic staging, and cache isolation.

**Files:**

- Create: `src/integrations/codebase_memory.rs`
- Test: `tests/integration_codebase_memory_test.rs`

**Interfaces:**

- Consumes: `ClientAdapter`, `Transaction`, `Catalog`, download pipeline
- Produces: `CodebaseMemoryIntegration { install, uninstall, health_check }`

**Acceptance criteria:**

- [x] Downloads platform-specific binary for aarch64-apple-darwin
- [x] SHA-256 verified against catalog checksum
- [x] Staged to `staging/codebase-memory/`, then atomic rename to `tools/codebase-memory/versions/0.10.8/`
- [x] `chmod +x` on binary
- [x] Quarantine cleared before smoke test
- [x] Smoke test: `codebase-memory-mcp --version` succeeds (15s timeout)
- [x] Creates `tools/codebase-memory/current` symlink
- [x] MCP entry includes `CBM_CACHE_DIR` env pointing to `cache/codebase-memory/`
- [x] Cache directory created but never deleted on tool update (persistent graph data)
- [x] Receipt records binary checksum and cache path
- [x] Uninstall removes binary but optionally preserves cache (user's indexed data)

---

# Phase 15 — Integration: Ponytail

**Goal:** Install Ponytail using native client plugin CLI commands.

**Files:**

- Create: `src/integrations/ponytail.rs`
- Test: `tests/integration_ponytail_test.rs`

**Interfaces:**

- Consumes: `ClientAdapter`, `Transaction`, `Catalog`
- Produces: `PonytailIntegration { install, uninstall }`

**Acceptance criteria:**

- [x] Uses client-native plugin CLI — never wraps in MCP
- [x] Claude Code install sequence:
  1. `claude plugin marketplace add DietrichGebert/ponytail`
  2. `claude plugin install ponytail@ponytail`
  3. `claude plugin enable ponytail@ponytail`
- [x] Claude Code uninstall sequence:
  1. `claude plugin disable ponytail@ponytail`
  2. `claude plugin uninstall ponytail@ponytail`
  3. `claude plugin marketplace remove ponytail`
- [x] Codex install: `codex plugin add DietrichGebert/ponytail`
- [x] Codex uninstall: `codex plugin remove ponytail`
- [x] Captures stderr from CLI commands for diagnostics
- [x] Receipt records which clients had plugin installed
- [x] Graceful handling if CLI commands are unavailable (client version too old)

---

# Phase 16 — Integration: RTK (Rust Token Killer)

**Goal:** Install native RTK binary with SHA-256 verification, configure Claude Code PreToolUse hook for bash output filtering, configure shell profile PATH via ShellManager, and provide AGENTS.md instructions for Codex/OpenCode.

**Files:**

- Create: `src/integrations/rtk.rs`
- Create: `assets/hooks/rtk-bash-filter.sh`
- Test: `tests/integration_rtk_test.rs`
- Modify: `assets/catalog.toml`
- Modify: `src/integrations/mod.rs`

**Interfaces:**

- Consumes: `ClientAdapter`, `ShellManager`, `Transaction`, `Catalog`, download pipeline
- Produces: `RtkIntegration { install, uninstall, health_check }`

**Acceptance criteria:**

- [x] Downloads native prebuilt binary for `aarch64-apple-darwin` with SHA-256 verification
- [x] Staged to `staging/rtk/`, then atomic rename to `tools/rtk/versions/0.2.2/`
- [x] `chmod +x` on binary and quarantine cleared
- [x] Creates `tools/rtk/current` symlink
- [x] Smoke test: `rtk --version` succeeds (15s timeout)
- [x] Claude Code: installs PreToolUse hook that pipes bash output through `rtk`
- [x] Codex / OpenCode: writes managed instructions block to `AGENTS.md` recommending `rtk` for commands
- [x] Shell profile: adds `tools/rtk/current` to PATH via `ShellManager` managed block
- [x] Hook fast path: non-matching commands pass through with <5ms overhead
- [x] Fail open: if `rtk` encounters an error, original output passes through untouched
- [x] Receipt records installation across clients and shell profiles
- [x] Safe uninstall: removes hooks, managed instructions, shell PATH block, binary, and receipt

---

# Phase 17 — Setup Orchestrator + Progress Reporting

**Goal:** `kedvio setup` — the main user command that detects, plans, and installs everything.

**Files:**

- Create: `src/commands/setup.rs`
- Create: `src/commands/plan.rs`
- Create: `src/commands/status.rs`
- Create: `src/commands/clients.rs`
- Create: `src/commands/tools.rs`
- Test: `tests/setup_test.rs`

**Interfaces:**

- Consumes: all adapters, all integrations, `Transaction`, `Catalog`
- Produces: setup orchestrator, plan generator, status reporter

**Acceptance criteria:**

- [x] `kedvio setup` flow: detect clients → detect existing tools → build plan → show changes → confirm → install → configure → verify
- [x] Progress reporting with step names and progress bars:
  ```text
  Kedvio Setup

  Clients
    ✓ Claude Code v1.x
    ✓ Codex CLI v1.x

  Plan
    ⬡ Download Python runtime       (~40 MB)
    ⬡ Download Node runtime          (~30 MB)
    ⬡ Install MarkItDown             (venv + pip)
    ⬡ Install Context7               (npm install)
    ⬡ Install Serena                  (venv + pip)
    ⬡ Download Codebase Memory        (~15 MB)
    ⬡ Install Ponytail               (plugin CLI)
    ⬡ Download RTK                    (~5 MB)

  Apply? [Y/n]
  ```
- [x] `--dry-run` shows plan without writing anything
- [x] `--yes` skips confirmation
- [x] `--json` outputs plan as JSON (for scripting)
- [x] Downloads show progress bars with speed and ETA
- [x] Each tool install shows step-by-step progress
- [x] Final verification summary:
  ```text
  ✓ MarkItDown    hook(claude) + instructions(codex)
  ✓ Context7      mcp(claude, codex)
  ✓ Serena        mcp(claude, codex)
  ✓ Codebase Memory  mcp(claude, codex)
  ✓ Ponytail      plugin(claude, codex)
  ✓ RTK           hook(claude) + instructions(codex)
  ```
- [x] Total time reported

---

# Phase 18 — Doctor, Drift Detection, and Repair

**Goal:** `kedvio doctor` checks system health; `kedvio repair` fixes drifted components.

**Files:**

- Create: `src/health/mod.rs`
- Create: `src/health/doctor.rs`
- Create: `src/health/drift.rs`
- Create: `src/health/repair.rs`
- Create: `src/commands/doctor.rs`
- Create: `src/commands/repair.rs`
- Test: `tests/doctor_test.rs`

**Interfaces:**

- Consumes: `Receipt`, `ClientAdapter`, all integrations
- Produces: `DoctorReport`, `RepairPlan`

**Acceptance criteria:**

- [x] Doctor checks (all work offline):
  - Client still installed and detectable
  - Client version recognized
  - Runtime exists at expected path
  - Tool exists at expected path
  - Tool version matches receipt
  - Tool checksum matches receipt
  - MCP entry present in client config
  - MCP entry content matches receipt (detects user modifications vs drift)
  - Plugin installed
  - Hook present
  - Symlink `current` points to valid version
  - MCP stdio handshake succeeds (if tool is alive)
- [x] Drift categories: `Missing`, `VersionMismatch`, `ChecksumMismatch`, `ConfigDrift`, `UserModified`, `Healthy`
- [x] `UserModified` is NOT treated as drift — it's an intentional user change
- [x] Repair only fixes `Missing`, `VersionMismatch`, `ChecksumMismatch`, `ConfigDrift`
- [x] Repair never touches `UserModified` entries
- [x] `kedvio repair` shows what it will fix and asks for confirmation

---

# Phase 19 — Updates, Rollback, and Self-Update Check

**Goal:** Update tools to newer pinned versions and roll back to previous versions.

**Files:**

- Create: `src/commands/update.rs`
- Create: `src/commands/rollback.rs`
- Test: `tests/update_test.rs`

**Interfaces:**

- Consumes: `Transaction`, `Catalog`, all integrations
- Produces: update and rollback commands

**Acceptance criteria:**

- [x] `kedvio update` per tool: check catalog → download → verify → stage → smoke test → swap `current` symlink → verify client configs
- [x] Previous version directory kept until next successful update
- [x] `kedvio rollback [tool]` swaps `current` back to previous version; no re-download needed
- [x] `kedvio update --check` hits GitHub API to check for newer Kedvio releases (not tool updates — those come with new Kedvio versions)
- [x] All operations are transactional with rollback on failure

---

# Phase 20 — Uninstall

**Goal:** Clean removal of all Kedvio-managed components.

**Files:**

- Create: `src/commands/uninstall.rs`
- Test: `tests/uninstall_test.rs`

**Interfaces:**

- Consumes: `Receipt`, `ClientAdapter`, `ShellManager`, all integrations

**Acceptance criteria:**

- [x] `kedvio uninstall` performs (in order):
  1. Remove all MCP entries from client configs (only Kedvio-installed, per receipt)
  2. Remove all hooks from client configs
  3. Remove all managed instruction blocks (AGENTS.md, CLAUDE.md)
  4. Uninstall all plugins via client CLI
  5. Remove shell profile managed blocks
  6. Remove tool directories
  7. Remove runtime directories
  8. Remove staging directory
  9. Optionally preserve cache (`--keep-cache` flag for Codebase Memory graph data)
  10. Remove state.json, receipts, backups, logs
  11. Remove the Kedvio application support directory itself
- [x] Confirmation required (unless `--yes`)
- [x] `--dry-run` shows what would be removed
- [x] Never removes user-modified config entries (per install ledger)
- [x] Idempotent: running twice is safe

---

# Phase 21 — Error Classification

**Goal:** Categorize errors so user-facing messages are actionable, not generic.

**Files:**

- Create: `src/core/diagnostics.rs`
- Modify: `src/core/error.rs`
- Test: `tests/diagnostics_test.rs`

**Interfaces:**

- Consumes: `KedvioError`
- Produces: `ErrorClass { Network, Permission, DiskFull, NonUtf8, VersionConflict, Quarantine, ClientMissing, Unknown }`, `classify_error(e) -> (ErrorClass, user_message, suggestion)`

**Acceptance criteria:**

- [x] Network errors → "Check your internet connection. Kedvio needs network access during install."
- [x] Permission errors → "Cannot write to {path}. Check file permissions."
- [x] Disk full → "Not enough disk space. Kedvio needs approximately {size} for this operation."
- [x] Non-UTF-8 config → "Skipped {path}: file contains non-UTF-8 characters. Core functionality works; fix the file encoding to enable shell integration."
- [x] Quarantine failure → "macOS quarantine attribute could not be cleared for {path}. Try: xattr -d com.apple.quarantine {path}"
- [x] All error messages include a suggested fix action
- [x] `kedvio doctor` uses these classifications for its output

---

# Phase 22 — State Migration

**Goal:** Forward-compatible state schema so Kedvio upgrades don't break existing installs.

**Files:**

- Modify: `src/state/mod.rs`
- Test: `tests/state_migration_test.rs`

**Acceptance criteria:**

- [x] `state.json` has `schema_version` field (set in Phase 2)
- [x] On load, if `schema_version < CURRENT_SCHEMA`, run migration functions in sequence
- [x] Unknown fields in state.json are preserved (forward compatibility via `serde(flatten)` or `Value`)
- [x] Unknown fields in receipts are preserved
- [x] V1 only needs migration from schema 1 → 1 (identity), but the framework must exist
- [x] Test: state.json from "future Kedvio" with unknown fields loads without error

---

# Phase 23 — Testing and Fixtures

**Goal:** Comprehensive test coverage with realistic fixtures.

**Files:**

- Create: `tests/fixtures/clean_claude_config.json`
- Create: `tests/fixtures/existing_claude_config.json`
- Create: `tests/fixtures/existing_codex_config.toml`
- Create: `tests/fixtures/existing_mcp_tools.json`
- Create: `tests/fixtures/corrupt_state.json`
- Create: `tests/fixtures/modified_config.json`

**Acceptance criteria:**

- [ ] Fixture categories: clean config, existing config with user MCPs, partial install, corrupt state, user-modified config, missing client, offline mode, bad checksum, upgrade scenario, rollback scenario, uninstall scenario
- [ ] Unit tests for every module
- [ ] Integration tests for each tool installation flow
- [ ] Snapshot tests for CLI output (`kedvio status`, `kedvio doctor`, `kedvio plan`)
- [ ] Transaction failure tests (simulate crash at each step, verify rollback)
- [ ] Config mutation tests (verify user entries preserved)
- [ ] Install ledger tests (verify user-modified entries left alone)
- [ ] `cargo test` passes with no network access (offline fixtures)

---

# Phase 24 — Packaging and Distribution

**Goal:** Release pipeline producing a single binary via Homebrew and install script.

**Files:**

- Create: `.github/workflows/release.yml`
- Create: `scripts/install.sh`
- Create: `Formula/kedvio.rb` (Homebrew formula, separate repo or tap)

**Acceptance criteria:**

- [ ] CI runs: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, `cargo build --release`
- [ ] GitHub Release produces: `kedvio-aarch64-apple-darwin.tar.gz` with SHA-256 checksum
- [ ] `brew install <org>/tap/kedvio` works
- [ ] `curl -fsSL <url>/install.sh | sh` downloads binary to `~/.local/bin/kedvio`
- [ ] Install script verifies SHA-256 of downloaded binary
- [ ] Install script does NOT run `kedvio setup` — only installs the binary

---

# Phase 25 — E2E Validation

**Goal:** Full end-to-end test on a clean machine.

**Acceptance criteria:**

- [ ] On a clean macOS VM with only Claude Code + Codex installed:
  1. `brew install kedvio` → binary works
  2. `kedvio setup --yes` → all 5 tools installed + configured
  3. Open Claude Code → MCP tools visible, Serena/Context7/Codebase Memory respond
  4. Open Codex → same verification
  5. `kedvio doctor` → all healthy
  6. `kedvio update` → no-op if versions match
  7. `kedvio rollback serena` → reverts to previous
  8. `kedvio rollback serena` → restores current
  9. `kedvio uninstall --yes` → clean removal
  10. `kedvio doctor` → nothing found (Kedvio itself still exists but no state)
  11. Client configs have zero Kedvio artifacts remaining

---

# Release Order

```text
v0.1 — Phases 1-4
  CLI skeleton + state + transactions + catalog
  Deliverable: `kedvio --help` works, state management tested

v0.2 — Phases 5-7
  Client detection + all adapters
  Deliverable: `kedvio clients` detects installed clients

v0.3 — Phases 8-10
  Shell profiles + Python runtime + Node runtime
  Deliverable: managed runtimes downloadable and smoke-tested

v0.4 — Phase 11
  Context7 integration
  Deliverable: `kedvio setup` installs Context7 end-to-end

v0.5 — Phase 12
  MarkItDown integration
  Deliverable: hooks + AGENTS.md working on Claude + Codex

v0.6 — Phase 13
  Serena integration
  Deliverable: isolated venv, per-client --context, MCP working

v0.7 — Phase 14
  Codebase Memory integration
  Deliverable: native binary with CBM_CACHE_DIR, MCP working

v0.8 — Phase 15
  Ponytail integration
  Deliverable: native plugin install on both clients

v0.9 — Phases 16-17
  Setup orchestrator + doctor + repair
  Deliverable: `kedvio setup` is the one-command experience

v0.10 — Phases 18-21
  Updates + rollback + uninstall + error classification + migrations
  Deliverable: full lifecycle management

v0.11 — Phases 22-23
  Testing + packaging
  Deliverable: CI green, Homebrew tap, install script

v1.0 — Phase 24
  E2E validation + stable release
  Deliverable: production-ready macOS arm64 binary
```

---

# V1 Definition of Done

- [ ] `kedvio setup` configures a fresh macOS machine
- [ ] Claude Code integration works (MCP + hooks + instructions)
- [ ] Claude Desktop integration works where applicable
- [ ] Codex CLI integration works (MCP + AGENTS.md + plugins)
- [ ] Codex App integration works
- [ ] MarkItDown works (hook on Claude, instructions on Codex)
- [ ] Context7 works (direct MCP, no npx)
- [ ] Serena works (isolated venv, per-client --context)
- [ ] Codebase Memory works (native binary, CBM_CACHE_DIR)
- [ ] Ponytail works (native plugin CLI)
- [ ] No system Python required
- [ ] No system Node required
- [ ] No Docker required
- [ ] MCP tools connect directly via stdio
- [ ] No Kedvio daemon exists
- [ ] No Kedvio MCP gateway exists
- [ ] Tool versions pinned with SHA-256
- [ ] Downloads verified
- [ ] Installs are atomic with rollback
- [ ] Updates are atomic with rollback
- [ ] Doctor detects drift vs user modifications
- [ ] Repair fixes drift, never touches user modifications
- [ ] Install ledger prevents removing user-modified entries
- [ ] Uninstall removes only Kedvio-owned changes
- [ ] Shell profiles cleaned on uninstall
- [ ] macOS quarantine handled for all downloaded binaries
- [ ] Non-UTF-8 configs handled gracefully
- [ ] Config write races handled with verify+retry
- [ ] Runtime performance matches manual setup
- [ ] Error messages include suggested fix actions
- [ ] Progress bars during downloads and installs
- [ ] Fresh-machine E2E passes
- [ ] `cargo fmt && cargo clippy && cargo test` all green

---

# Core Rule

```text
SETUP / MAINTENANCE

Claude/Codex
     ▲
     │
   Kedvio


NORMAL RUNTIME

Claude/Codex
     │
     ├── Context7     (direct stdio MCP)
     ├── Serena        (direct stdio MCP)
     ├── Codebase Memory (direct stdio MCP)
     ├── MarkItDown    (hook / instructions)
     └── Ponytail      (native plugin)

Kedvio is not running.
```

> **Kedvio manages the intelligence layer, then gets out of the way.**
