# Kedvio — Master Plan & Strategic Roadmap

> **Current Release Target:** `v0.2.0` (Feature-Complete Baseline)  
> **Next Strategic Release:** `v0.3.0` – `v0.5.0` (Kedvio V4: The Zero-Daemon Context & Workspace Intelligence Platform)  
> **Archived Historical Plans:**
> - [V1 Completed Plan](docs/archive/PLAN-v1-completed.md)
> - [V2 Completed Plan](docs/archive/PLAN-v2-completed.md)
> - [V3 Completed Plan](docs/archive/PLAN-v3-completed.md)

**Goal:** Transform Kedvio from a local tool manager into the definitive zero-daemon, privacy-first context optimization and workspace intelligence control plane for AI coding agents across macOS Apple Silicon and Linux — delivering superior token savings, zero proxy latency, zero background RAM, and absolute fail-open safety.

---

## Architectural Principles & Global Constraints

1. **Zero Always-On Daemons / 0 MB RAM:** Never run an in-path HTTP proxy or background daemon on `localhost` (rejecting the Headroom/Extra Headroom proxy architecture). Kedvio executes commands, mutates configurations, runs transient hooks, and exits immediately.
2. **Sub-5ms Transient Hook Latency:** Hooks (Claude Code `PostToolUse`, OpenCode plugin, shell wrappers) must execute in sub-5ms with strict bounds.
3. **100% Fail-Open Safety:** Any internal hook timeout, payload corruption, or unexpected exit code must fail open, returning unmodified stdout/stderr so coding agent sessions never crash.
4. **Zero-Trust Telemetry & Strict Privacy:** Prompts, code snippets, tool arguments, and API keys are never stored or transmitted. Metrics are saved strictly on disk as local aggregate byte counters (`metrics.jsonl`).
5. **Reversible & Format-Preserving Operations:** Every mutation must be planned, backed up, and reversible (`kedvio rollback`, `kedvio mcp uncompact`, `kedvio expand`). Configurations preserve comments, formatting, and user-customized keys.
6. **Rigorous Quality Gates:** All code must pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and 100% of the unit/integration test suite. `#![forbid(unsafe_code)]` is strictly enforced.

---

## Part 1: What We HAVE (v0.2.0 Feature-Complete Baseline)

The following capabilities are fully implemented, verified, and passing 370+ unit and integration tests in the `v0.2.0` codebase:

### 1. Multi-Client Control Plane & Tool Discovery
- **Native Client Adapters:**
  - **Claude Code CLI:** Format-preserving edits to `~/.claude.json`, `CLAUDE.md`, and native `PostToolUse` Bash hooks.
  - **OpenAI Codex CLI:** Format-preserving edits to `~/.codex/config.toml`, steering instructions in `~/.codex/RTK.md` and `~/.codex/AGENTS.md`.
  - **OpenCode CLI:** Integration via `~/.config/opencode/opencode.json`, `~/.config/opencode/plugins/rtk.ts`, and `AGENTS.md`.
  - **Claude Desktop:** Configuration management in `claude_desktop_config.json`.
- **Core Orchestration Commands:** `kedvio setup`, `kedvio clients`, `kedvio tools`, `kedvio plan --dry-run`, `kedvio status`.

### 2. Diagnostics, Health & Automated Self-Healing
- **`kedvio doctor`:** Comprehensive offline diagnostic engine verifying runtime installations (Python, Node), managed tool integrity, symlink validity, format-preserving JSON/TOML configs, and configuration drift against installation receipts.
- **`kedvio repair`:** Self-healing engine that repairs missing symlinks, restores drifted hooks, reconciles outdated wrappers, and synchronizes Codex/Claude/OpenCode instructions while strictly preserving user-modified settings.

### 3. Smart RTK Execution Wrapper & Fallback Safety
- **Crash Prevention:** Intercepts unparsed and non-filtered commands (`node`, `sed`, `cat`, `python`, `python3`, `sh`, `bash`, `awk`, `agent-browser`, `kedvio`) to bypass RTK directly with `exec "$@"`, permanently eliminating fatal crashes (`error: unrecognized subcommand 'node'`).
- **Package Manager Interception:** Automatically routes package manager invocations (e.g. `pnpm exec vitest ...` -> `rtk-bin vitest ...`) into RTK's native parsers.
- **Tuned Passthrough Threshold:** Sets `passthrough_max_chars = 250` (down from 2000) in `config.toml`, enabling 60%+ savings on short outputs (`git status`, `git diff`).
- **Automated Instruction Sync:** Steers models to use surgical file outline reads (`kedvio outline <path>`) and prefix only test runners and git tools.

### 4. AST-Aware Symbol Outlines (`kedvio outline`)
- **Fast Lexical/AST Parser:** Extracts symbol skeletons (classes, structs, interfaces, traits, functions, methods, line numbers) for Rust (`.rs`), TypeScript (`.ts`, `.tsx`), JavaScript (`.js`, `.jsx`), and Python (`.py`).
- **Targeted Code Reading:** Achieves **~95% token reduction** compared to raw file dumps, enabling agents to view symbol spans (`L008-L032`) and read only relevant function bodies.
- **Flags:** `--types-only` (filters to types/structs/interfaces), `--json` (emits machine-readable AST).

### 5. MCP Schema Compacting & Addon Management (`kedvio mcp`)
- **Schema Minifier:** Strips verbose, redundant parameter descriptions and whitespace from registered MCP tool schemas at configuration time.
- **Context Reclaim:** Frees **5,000–10,000 base tokens** on every prompt turn without altering tool execution.
- **Safe & Reversible:** `kedvio mcp uncompact` restores full schemas from local backups.
- **Addon Toggles:** `kedvio mcp enable/disable <tool>` allows disabling heavy LSP servers (e.g., Serena) when not needed.

### 6. TOON & Repetition Folding (`kedvio optimize`)
- **Token-Oriented Object Notation (TOON):** Replaces verbose, repetitive JSON arrays and structured query results with single-header tabular format, slashing output tokens by 40–60%.
- **Consecutive Line Folding:** Detects repeating polling loops or warnings, collapsing them into `[repeated N times]` while preserving error facts and line numbers.

### 7. Reversible Breadcrumb Compression (CCR Without Proxy)
- **Artifact Store:** Persists folded tool outputs to `~/.local/state/kedvio/artifacts/<sha256>.log` with metadata envelopes.
- **Factual Breadcrumbs:** Replaces noisy tool output with:  
  `[Kedvio: Folded X lines (saved Y KB). Retrieve full output with 'kedvio expand <id>' or inspect <path>]`
- **Retrieval Commands:** `kedvio expand <id>` (`--head <n>`, `--tail <n>`, `--meta`) allows models to fetch raw output on demand.
- **Bounded Retention:** Automated age (7 days) and size (50 MB) pruning via `kedvio artifacts prune`.

### 8. Real-Time Interactive Ratatui Dashboard (`kedvio dashboard`)
- **Zero-Daemon TUI:** Built with `ratatui` and `crossterm`. Runs in foreground terminal with **0 background RAM** once closed.
- **Live Stream Filtering:** Intelligently filters out 0 B passthroughs from the live stream to focus on token wins, while preserving `FAIL-OPEN` alerts for full transparency.
- **Telemetry Views:** Overview stat cards, token reduction percentage, dollar savings (custom `--cost-per-million`), Per-Tool Breakdown, and Client Breakdown.

### 9. Local Metrics Ledger & Adaptive Failure Learning
- **Zero-Trust Metrics:** Atomic append-only ledger in `~/.local/state/kedvio/metrics.jsonl`.
- **`kedvio learn`:** Analyzes recent git commit history and compiler error patterns to synthesize actionable rules in `AGENTS.md` and `CLAUDE.md`.

### 10. Managed Tool Catalog (6 Best-of-Breed Tools)
1. **RTK:** CLI command output compression.
2. **Serena:** LSP symbol navigation and surgical file reads.
3. **Context7:** Version-specific library documentation.
4. **Codebase Memory:** Workspace architectural indexing.
5. **MarkItDown:** PDF and Office document converter.
6. **Ponytail:** Context minimization behavioral plugin.

---

## Part 2: Competitive Audit & Comparative Benchmark

### Competitors Evaluated:
1. **Headroom** (`headroomlabs-ai/headroom` — ~74.1k ★) & **Extra Headroom** (`extraheadroom.com` — Commercial App)
2. **RTK** (`rtk-ai/rtk` — ~82.2k ★)
3. **Repomix** (formerly Repopack, `yamadashy/repomix` — ~28.6k ★)
4. **LLMLingua / LongLLMLingua** (`microsoft/LLMLingua` — ~6.7k ★)
5. **Aider Repo Map** (`paul-gauthier/aider` — ~30k+ ★)

### The Architectural Divide

```
                  ┌─────────────────────────────────────────────────────────────┐
                  │             THE TWO ARCHITECTURAL PHILOSOPHIES             │
                  └─────────────────────────────────────────────────────────────┘
                                                 │
         ┌───────────────────────────────────────┴───────────────────────────────────────┐
         ▼                                                                               ▼
┌─────────────────────────────────┐                                     ┌─────────────────────────────────┐
│       THE IN-PATH PROXY         │                                     │     THE ZERO-DAEMON CONTROL     │
│   (Headroom, Extra Headroom)    │                                     │         PLANE (Kedvio)          │
├─────────────────────────────────┤                                     ├─────────────────────────────────┤
│ • Long-running HTTP daemon      │                                     │ • 0 MB resident background RAM  │
│   listening on localhost:8787   │                                     │ • 0ms proxy network latency     │
│ • Intercepts plaintext API keys │                                     │ • Never intercepts API keys     │
│ • 200–500 MB background RAM     │                                     │ • Transient sub-5ms OS hooks    │
│ • Hard session crash if proxy   │                                     │ • Fail-open safety guarantee    │
│   process terminates or hangs   │                                     │ • Deep self-healing / doctor    │
└─────────────────────────────────┘                                     └─────────────────────────────────┘
```

### Side-by-Side Competitive Matrix

| Capability / Attribute | **Kedvio (v0.2.0)** | **Headroom / Extra Headroom** | **RTK** | **Repomix** | **Aider Repo Map** |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **System Footprint** | **0 MB resident RAM** | 200–500 MB (Electron/Proxy) | 0 MB (transient) | 0 MB (offline) | Integrated in Aider |
| **Proxy Latency** | **0ms** (Direct HTTPS) | +20–50ms (Local proxy) | 0ms (Process exec) | N/A | 0ms |
| **API Key Interception** | **Never** (Zero trust) | **Yes** (MITMs API headers) | Never | Never | Never |
| **Failure Safety** | **100% Fail-Open** | **Fail-Closed** (Session dies) | Fail-Open / Fallback | N/A | In-app |
| **Supported Agent CLIs** | **Claude Code, Codex, OpenCode** | Claude Code, Codex, Cursor | Any via shell prefix | Any (prompt dump) | Aider only |
| **Terminal Output Folding**| **Yes** (Smart RTK wrap + TOON) | **Yes** (via bundled RTK) | **Yes** (Native parsers) | No | No |
| **AST Symbol Outlining** | **Yes** (`kedvio outline`) | No | No | **Yes** (Tree-sitter) | **Yes** (PageRank graph) |
| **MCP Schema Compacting** | **Yes** (`kedvio mcp compact`) | No | No | No | No |
| **Prompt Cache Alignment** | **Yes** (Deterministic ordering)| No | No | No | Partial |
| **Reversible Artifacts (CCR)**| **Yes** (`kedvio expand`) | **Yes** (`headroom_retrieve`)| No | No | No |
| **Diagnostics & Auto-Repair**| **Yes** (`doctor` / `repair`) | No | No | No | No |
| **Observability & TUI** | **Yes** (Ratatui terminal UI) | **Yes** (Electron/Menu bar) | Minimal CLI stats | File token summary | In-terminal chat |
| **Local Metrics Ledger** | **Yes** (`metrics.jsonl`, local) | Local / Cloud telemetry | SQLite history | None | None |

---

## Part 3: What We NEED (Kedvio V4 Strategic Roadmap)

### Pillar 1: Whole-Workspace Context Bundler (`kedvio pack`)
- **Goal:** Native Rust workspace packaging that outperforms Repomix in speed and token efficiency.
- **Capabilities:**
  - **Tiered Context Compaction:** Core entrypoint files packed in full source; secondary/utility files collapsed to AST skeletons (`kedvio outline`); JSON/data fixtures converted to TOON tables (40–60% data token savings).
  - **Hard Token Budget Enforcement:** `--max-tokens <N>` (e.g. 32,000 or 64,000). Progressively reduces lower-ranked files to AST outlines until the output fits.
  - **Built-in Secret Redaction:** Automated pattern scanner for API keys (`sk-ant-...`, `ghp_...`, `Bearer ...`) preventing credentials from entering context prompts.
  - **Output Formats:** `--format xml` (Claude `<file path="...">` tags), `--format markdown`, `--format json`.
  - **Ignore Rules:** Respects `.gitignore` and `.kedvioignore`.

### Pillar 2: Global Cross-File Symbol Map (`kedvio map`)
- **Goal:** Provide Aider RepoMap parity without running Aider's REPL.
- **Capabilities:**
  - **Multi-File Symbol Graph:** Scans workspace files (Rust, TS, JS, Python, Go) for symbol definitions and identifier references.
  - **PageRank Centrality Algorithm:** Ranks types, traits, interfaces, and functions by structural cross-references.
  - **Compact Architectural Digest:** Produces a ~500-token high-level symbol map for injection into `AGENTS.md` or system prompts.

### Pillar 3: Provider Prompt Cache Telemetry (KV Cache Tracking)
- **Goal:** Provide exact prompt cache hit/miss tracking without an in-path proxy.
- **Capabilities:**
  - **Non-Invasive Log Parsing:** Reads local Claude Code session transcripts (`~/.claude/projects/`) and Codex session records.
  - **Metric Extraction:** Gathers `cache_read_input_tokens`, `cache_creation_input_tokens`, and standard `input_tokens`.
  - **Dashboard & Savings Views:** Displays a live **Prompt Cache Hit Rate (%)** gauge and gross dollar savings in `kedvio dashboard` and `kedvio savings --cache`.

### Pillar 4: Headless Stdio MCP Server (`kedvio serve --mcp`)
- **Goal:** Bring Kedvio's tools to Cursor, Windsurf, VS Code, and Claude Desktop with zero proxy setup.
- **Capabilities:**
  - **JSON-RPC 2.0 Stdio Server:** Standard Model Context Protocol server exposing `kedvio_outline`, `kedvio_pack`, `kedvio_expand`, and `kedvio_map`.
  - **Simple Setup:** Single-line addition to `~/.cursor/mcp.json` or `claude_desktop_config.json`.

### Pillar 5: Ambient macOS Menu-Bar Companion (`kedvio-bar`)
- **Goal:** Deliver casual visibility matching Extra Headroom's desktop appeal while keeping Kedvio zero-daemon.
- **Capabilities:**
  - **Decoupled Native Swift App:** Tiny (<4 MB) menu bar app reading `~/.local/state/kedvio/metrics.jsonl` via `FSEventStream` in read-only mode.

---

## Part 4: Implementation Milestones & Task Breakdown

### Milestone 0: Immediate Priority — Automated Pipeline Competitor-Grade Changelog Engine

> [!CRITICAL]
> **Why Manual Release Notes Fail:** Manually authoring markdown release notes outside the release pipeline is fragile, non-repeatable, and defeats CI/CD automation. Every new release (`v0.2.1`, `v0.3.0`) would revert to an uncurated commit dump unless the **automated pipeline itself** (`cliff.toml` and `.github/workflows/release.yml`) generates competitor-grade output natively.

- [ ] **Task 0.1: Pipeline Changelog Engine Overhaul in `cliff.toml`**
  - **Template Upgrade:** Prepend automated project overview, architectural badges, and quickstart commands (`cargo install kedvio && kedvio setup && kedvio doctor`).
  - **Noise Encapsulation:** Filter non-user-facing commits (testing, CI container tweaks, formatting, and internal maintenance) from the main release body and automatically collapse them inside an expandable `<details><summary><b>🔧 Internal & Maintenance Commits (Click to expand)</b></summary>...</details>` block.
  - **Group Categorization:** Prominently display user-facing commits under customer-centric headers:
    - `### 🚀 Core Features & Capabilities`
    - `### ⚡ Token Optimization & Compacting`
    - `### 🔌 Client Integrations & Tool Management`
    - `### 🛠️ Diagnostics, Health & Self-Healing`
    - `### 🐛 Bug Fixes & Reliability`
  - **Fixture Validation:** Ensure `cliff.toml` preserves ordering so that `tests/release/changelog-fixture.sh` passes with 100% compliance.
- [ ] **Task 0.2: Automated Release Notes Step in `.github/workflows/release.yml`**
  - Configure the `Generate release notes` step in `release.yml` to use the upgraded `cliff.toml`.
  - Add optional hero narrative support: if `docs/release/notes/${TAG_NAME}.md` is present in the repository, the workflow prepends it before the automated change list; if absent, the automated summary generated by `cliff.toml` renders standalone.
  - Both paths require zero manual intervention during automated tag releases.
- [ ] **Task 0.3: Update Live `v0.2.0` GitHub Release**
  - Apply the clean release notes format to GitHub release `v0.2.0` via `gh release edit v0.2.0 -F docs/release/v0.2.0-release-notes.md`.
- [ ] **Task 0.4: Synchronize `CHANGELOG.md`**
  - Update `CHANGELOG.md` using the new automated `git-cliff` format.
- [ ] **Task 0.5: Version Bump & Manifest Updates**
  - Update `Cargo.toml` (`version = "0.2.0"`).
  - Run `cargo check` to update `Cargo.lock`.
  - Update `Formula/kedvio.rb` formula template for v0.2.0.
- [ ] **Task 0.6: Cargo Ecosystem & Packaging Verification**
  - Run `cargo publish --dry-run` to ensure crates.io compliance.
  - Verify `deny.toml` licenses, bans, and duplicate dependency checks (`cargo deny check`).
  - Verify `.gitleaks.toml` secret scans across all commits (`gitleaks detect`).
- [ ] **Task 0.7: Homebrew Formula & Tap Verification**
  - Validate `Formula/kedvio.rb` syntax and test block (`brew audit --formula Formula/kedvio.rb`).
  - Confirm release workflow formula automation in `.github/workflows/release.yml`.
- [ ] **Task 0.8: Clean macOS Apple Silicon Live Acceptance**
  - Execute full acceptance procedure on clean macOS 14+ Apple Silicon machine with Claude Code and Codex per [docs/release/live-acceptance.md](docs/release/live-acceptance.md).
  - Verify managed runtimes (Python, Node), real MCP responses (Context7, Serena, Codebase Memory), and clean uninstallation.
- [ ] **Task 0.9: Automated Release & Recovery Verification**
  - Validate `.github/workflows/release.yml` candidate packaging and recovery procedures per [docs/release/maintainer-runbook.md](docs/release/maintainer-runbook.md).
  - Ensure SHA-256 digest creation and byte-for-byte artifact immutability.
- [ ] **Task 0.10: Visual Branding & Terminal Demo (VHS)**
  - Create reproducible tape script (`docs/demo.tape`) with Charm VHS.
  - Record `kedvio setup`, `kedvio doctor`, and `kedvio savings` / `kedvio dashboard`.
  - Render lightweight animated GIF/WebP (`assets/demo.gif`).
- [ ] **Task 0.11: Full Quality Verification**
  - Verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and all 370+ tests pass cleanly.

---

### Milestone 1: Workspace Context Intelligence (`kedvio pack` & `map`) — Target v0.3.0
- [ ] **Task 1.1: Context Bundler Core (`src/commands/pack.rs`)**
  - Directory traversal with `.gitignore` and `.kedvioignore`.
  - Format emitters: XML, Markdown, JSON.
  - Integration with `src/optimizer/toon.rs` for automatic tabular compacting.
  - Secret & PII redactor (regex filter matching Gitleaks patterns).
- [ ] **Task 1.2: Token Budget & Skeletons in `pack`**
  - Token estimation algorithm.
  - Fallback logic: progressively replace secondary files with `kedvio outline` signatures until budget is met.
- [ ] **Task 1.3: Repository Symbol Map (`src/commands/map.rs`)**
  - Multi-file symbol extraction across workspace files.
  - In-memory graph builder and PageRank power-iteration ranking.
  - Compact 500-token architectural skeleton formatter.
- [ ] **Task 1.4: Tests for `pack` & `map`**
  - `tests/pack_test.rs`: Test token limit enforcement, XML formatting, and secret redaction.
  - `tests/map_test.rs`: Test cross-file symbol ranking on sample Rust and TypeScript codebases.

---

### Milestone 2: KV Cache Telemetry & Headless MCP Server — Target v0.4.0
- [ ] **Task 2.1: Transcript Log Parser (`src/metrics/transcripts.rs`)**
  - Parse Claude Code JSON transcripts (`~/.claude/projects/*/`) for cache token fields.
  - Parse Codex session metrics (`~/.codex/sessions/`).
  - Append cache efficiency metrics to `~/.local/state/kedvio/cache_metrics.json`.
- [ ] **Task 2.2: Dashboard Cache Telemetry View**
  - Add Prompt Cache Efficiency gauge and estimated cache savings in `src/dashboard/ui.rs`.
  - Add `kedvio savings --cache` CLI reporting.
- [ ] **Task 2.3: Headless Stdio MCP Server (`src/commands/serve.rs`)**
  - Implement JSON-RPC 2.0 over `tokio::io::stdin` / `stdout`.
  - Expose `kedvio_outline`, `kedvio_pack`, `kedvio_expand`, and `kedvio_map`.
  - Add setup helper: `kedvio setup --client cursor` and `kedvio setup --client claude-desktop`.
- [ ] **Task 2.4: MCP Integration Tests**
  - `tests/mcp_server_test.rs`: Validate JSON-RPC requests, tool dispatch, and error formatting.

---

### Milestone 3: Ambient Companion & Distribution Ecosystem — Target v0.5.0
- [ ] **Task 3.1: Cross-Platform Support (Linux)**
  - Enable Linux (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`) release builds in CI.
  - Expand client adapter path resolution for Linux standard desktop/CLI environments.
- [ ] **Task 3.2: Native macOS Menu-Bar Companion (`apps/kedvio-bar`)**
  - Lightweight Swift/SwiftUI menu bar application.
  - Reads `~/.local/state/kedvio/metrics.jsonl` via `FSEventStream`.
  - Displays live token count, active clients, and launches terminal dashboard.
- [ ] **Task 3.3: CI Token Budget Action (`actions/kedvio-action/`)**
  - GitHub Action to run `kedvio pack --check-tokens <limit>` on pull requests.
  - Posts context footprint reports as PR comments.
- [ ] **Task 3.4: Official Packaging & Distribution**
  - Homebrew tap formula (`Formula/kedvio.rb`) and `cargo-binstall` metadata.
  - Publish crate to crates.io (`cargo publish`).

---

## Part 5: Verification & Acceptance Criteria

Every milestone must satisfy the following test and verification gates:
1. **Zero Daemons / 0 MB RAM:** No persistent daemon or background process is installed or left running.
2. **Fail-Open Invariants:** Corrupt input, hook timeouts, or missing binaries must exit 0 and pass stdout unmodified.
3. **Format Preservation:** Configuration edits to TOML/JSON files must preserve existing user comments, indentation, and custom keys.
4. **Clean Quality Suite:**
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
