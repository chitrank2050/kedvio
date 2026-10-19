# Kedvio — Master Plan & Strategic Roadmap

> **Current Release Target:** `v0.2.0` (Feature-Complete Baseline)  
> **Next Strategic Release:** `v0.3.0` – `v0.5.0` (Kedvio V4: The Zero-Daemon Context & Workspace Intelligence Platform)  
> **Archived Historical Plans:**
> - [V1 Completed Plan](docs/archive/PLAN-v1-completed.md)
> - [V2 Completed Plan](docs/archive/PLAN-v2-completed.md)
> - [V3 Completed Plan](docs/archive/PLAN-v3-completed.md)

**Goal:** Transform Kedvio from a local tool manager into the definitive zero-daemon, privacy-first context optimization and workspace intelligence control plane for AI coding agents across macOS Apple Silicon and Linux — delivering superior token savings, zero proxy latency, zero background RAM, and fail-open hook safety and fail-closed explicit validation.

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

### 4. Lexical Symbol Outlines (`kedvio outline`)
- **Lexical-Structural Scanner:** Extracts symbol skeletons (classes, structs, interfaces, traits, functions, methods, line numbers) for Rust (`.rs`), TypeScript (`.ts`, `.tsx`), JavaScript (`.js`, `.jsx`), and Python (`.py`).
- **Targeted Code Reading:** Achieves **~95% token reduction** compared to raw file dumps, enabling agents to view symbol spans (`L008-L032`) and read only relevant function bodies.
- **Flags:** `--types-only` (filters to types/structs/interfaces), `--json` (emits machine-readable symbol records).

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
| **Lexical Symbol Outlining** | **Yes** (`kedvio outline`) | No | No | **Yes** (Tree-sitter) | **Yes** (PageRank graph) |
| **MCP Schema Compacting** | **Yes** (`kedvio mcp compact`) | No | No | No | No |
| **Prompt Cache Alignment** | **Yes** (Deterministic ordering)| No | No | No | Partial |
| **Reversible Artifacts (CCR)**| **Yes** (`kedvio expand`) | **Yes** (`headroom_retrieve`)| No | No | No |
| **Diagnostics & Auto-Repair**| **Yes** (`doctor` / `repair`) | No | No | No | No |
| **Observability & TUI** | **Yes** (Ratatui terminal UI) | **Yes** (Electron/Menu bar) | Minimal CLI stats | File token summary | In-terminal chat |
| **Local Metrics Ledger** | **Yes** (`metrics.jsonl`, local) | Local / Cloud telemetry | SQLite history | None | None |

---

## Part 3: What We NEED (Kedvio V4 Strategic Roadmap)

### Pillar 1: Whole-Workspace Context Bundler (`kedvio pack`)
- **Goal:** Deterministic native Rust context packaging without external runtimes.
- **Capabilities:**
  - **Progressive Compaction:** Full source until constrained; secondary source files become lexical declaration skeletons before entrypoints. JSON/YAML/TOML/CSV retain their original representation, subject to targeted redaction and envelope escaping. Lossless TOON conversion is deferred.
  - **Estimated Token Budget:** `--max-tokens <N>` counts the final serialized document with ceil(UTF-8 bytes / 4), not a provider tokenizer. If source skeletons cannot fit, exit nonzero before writing.
  - **Targeted Redaction:** Supported credential patterns and sensitive assignments, with explicit coverage limits; no blanket PII or zero-leak guarantee.
  - **Output Formats:** XML, Markdown and JSON; atomic file replacement or stdout.
  - **Ignore Rules:** Workspace-local `.kedvioignore` over `.ignore` over `.gitignore`; no global, parent or `.git/info/exclude` rules.

### Pillar 2: Approximate Structural Module Map (`kedvio map`)
- **Goal:** Provide a compact, on-demand overview of workspace dependencies.
- **Capabilities:**
  - **Module Graph:** Rust, TypeScript, JavaScript and Python files linked by unambiguously resolved imports. Ambiguous and dynamic references remain unlinked.
  - **PageRank:** Rank module nodes by incoming import dependencies; display exported/public declaration summaries.
  - **Architectural Digest:** Approximately 500 tokens, explicitly estimated; no compiler-level call-graph claims.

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

### Milestone 0: Release Readiness and Optional Launch Polish

> [!CRITICAL]
> **Why Manual Release Notes Fail:** Manually authoring markdown release notes outside the release pipeline is fragile, non-repeatable, and defeats CI/CD automation. Every new release (`v0.2.1`, `v0.3.0`) would revert to an uncurated commit dump unless the **automated pipeline itself** (`cliff.toml` and `.github/workflows/release.yml`) generates competitor-grade output natively.

> **2026-10-19 reconciliation:** v0.3.0 was already published on October 3, but its binary reports 0.1.0 and dependency advisory checks now fail. See [the release audit](docs/release/v0.3.0-audit.md) for verified results and corrective patch-release work. Historical unchecked tasks below are not proof of release readiness; version targets mentioning 0.2.0 are superseded by that corrective plan.

> **Corrective release complete:** 0.3.1 is published, its downloaded artifact and Homebrew formula are verified, and actual candidate recovery preserved all published bytes and notes. The user-authorized same-MacBook rehearsal passed; no clean-install result is claimed. [0.3.1 readiness](docs/release/v0.3.1-readiness.md) records evidence and limitations. Pre-0.4.0 stabilization gates are closed; historical launch polish below is optional.

- [ ] **Task 0.1: Optional Pipeline Changelog Presentation Polish in `cliff.toml`**
  - **Template Upgrade:** Prepend automated project overview, architectural badges, and quickstart commands (`cargo install kedvio && kedvio setup && kedvio doctor`).
  - **Noise Encapsulation:** Filter non-user-facing commits (testing, CI container tweaks, formatting, and internal maintenance) from the main release body and automatically collapse them inside an expandable `<details><summary><b>🔧 Internal & Maintenance Commits (Click to expand)</b></summary>...</details>` block.
  - **Group Categorization:** Prominently display user-facing commits under customer-centric headers:
    - `### 🚀 Core Features & Capabilities`
    - `### ⚡ Token Optimization & Compacting`
    - `### 🔌 Client Integrations & Tool Management`
    - `### 🛠️ Diagnostics, Health & Self-Healing`
    - `### 🐛 Bug Fixes & Reliability`
  - **Fixture Validation:** Ensure `cliff.toml` preserves ordering so that `tests/release/changelog-fixture.sh` passes with 100% compliance.
- [x] **Task 0.2: Automated Release Notes Step in `.github/workflows/release.yml`**
  - Configure the `Generate release notes` step in `release.yml` to use the upgraded `cliff.toml`.
  - Add optional hero narrative support: if `docs/release/notes/${TAG_NAME}.md` is present in the repository, the workflow prepends it before the automated change list; if absent, the automated summary generated by `cliff.toml` renders standalone.
  - Both paths require zero manual intervention during automated tag releases.
- [ ] **Task 0.3: Optional Historical `v0.2.0` Release-Note Polish**
  - Apply the clean release notes format to GitHub release `v0.2.0` via `gh release edit v0.2.0 -F docs/release/v0.2.0-release-notes.md`.
- [ ] **Task 0.4: Synchronize `CHANGELOG.md` (pipeline-owned)**
  - Let the pipeline generate `CHANGELOG.md`; do not manually update it during feature or stabilization work.
- [x] **Task 0.5: Version Bump & Manifest Updates**
  - [x] Align `Cargo.toml` and `Cargo.lock` to corrective version 0.3.1.
  - [x] Add tag/manifest/lockfile/binary agreement checks to the release pipeline.
  - [x] Update `Formula/kedvio.rb` from the exact published 0.3.1 asset and checksum after publication.
- [x] **Task 0.6: Cargo Ecosystem & Packaging Verification**
  - Run `cargo publish --dry-run` to ensure crates.io compliance.
  - Verify `deny.toml` licenses, bans, and duplicate dependency checks (`cargo deny check`).
  - Verify `.gitleaks.toml` secret scans across all commits (`gitleaks detect`).
- [x] **Task 0.7: Homebrew Formula Verification**
  - Audit the namespaced formula in a temporary local tap, install the verified published artifact and run `brew test`; remove the temporary install afterward.
  - Private repository assets require authenticated download. Public tap automation remains part of later official distribution work.
- [x] **Task 0.8: macOS Apple Silicon Acceptance (Authorized Same-Machine Alternative)**
  - The user has no clean device and authorized this MacBook. Run isolated candidate checks, real MCP requests and managed runtime/document conversion checks while preserving existing client configs.
  - Adapter install/update/rollback/uninstall coverage uses isolated lifecycle fixtures. No fresh real-client installation or clean-device result is claimed; see [readiness](docs/release/v0.3.1-readiness.md).
- [x] **Task 0.9: Automated Release & Recovery Verification**
  - Validate `.github/workflows/release.yml` candidate packaging and recovery procedures per [docs/release/maintainer-runbook.md](docs/release/maintainer-runbook.md).
  - Ensure SHA-256 digest creation and byte-for-byte artifact immutability.
- [x] **Task 0.10: Visual Branding & Terminal Demo (VHS)**
  - Create reproducible tape script (`docs/demo.tape`) with Charm VHS.
  - Record safe sample-workspace `kedvio map` and `kedvio pack` usage without changing client settings.
  - Render lightweight animated GIF/WebP (`assets/demo.gif`).
- [x] **Task 0.11: Full Quality Verification**
  - Verify `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo doc --no-deps` with zero warnings. Repeat the suite on Rust 1.88.

---

### Milestone 1: Workspace Context Intelligence (`kedvio pack` & `map`) — Target v0.3.0

#### Implementation Contract & Safety Guarantees
1. **Scope & Data Integrity:** Automatic TOON compaction is **deferred** for `v0.3.0`. Retain all JSON, YAML, TOML, and CSV files in their original format to eliminate risks of lost whitespace, collapsed nulls, or altered boolean types. Lossless TOON and AST outlines are evaluated under the post-v0.3.0 prerequisite and adoption gates below.
2. **Hermetic Traversal & Reproducibility:**
   - *Unconditional Exclusions (Hard Safety):* `.git/`, all symlinks, and the resolved `--output` destination file.
   - *Default Overridable Exclusions:* `target/`, `node_modules/`, `dist/`, `build/`, `.DS_Store`.
   - *Deterministic Discovery:* Read `.kedvioignore` (top precedence), local `.ignore`, then `.gitignore`. Ignore `.git/info/exclude` and disable global/parent gitignores (`git_global(false)`, `parents(false)`, `git_exclude(false)`) to guarantee identical output for identical inputs and settings.
   - *Canonical Normalization:* Use workspace-relative slash-separated paths and sort lexicographically; no timestamps or absolute paths in bundle metadata. Default excluded directories require explicit parent and child unignore rules to traverse.
   - *Oversized Cap:* Files > 1 MiB by default (`--max-file-size` in bytes) are skipped with an informational marker.
3. **Fail-Closed Token Budgeting & Atomic Destination:**
   - Token budget estimates the **entire final serialized document** (header, file envelopes, content, footer) using ceil(UTF-8 bytes / 4), explicitly approximate.
   - If candidate content exceeds `--max-tokens` even after full outline skeleton degradation, **fail closed**: return `KedvioError::TokenBudgetExceeded`, write nothing to stdout, exit nonzero.
   - When writing to `--output <file>`, write to an exclusively created, randomized temporary file in the destination directory and atomically persist only upon complete validation, ensuring existing destination files remain untouched on failure.
4. **Targeted Credential & Secret Redactor:**
   - Full block masking for PEM private keys (`-----BEGIN ... PRIVATE KEY-----` through `-----END ... PRIVATE KEY-----`), handling unclosed blocks to EOF.
   - Explicit signatures: Anthropic (`sk-ant-*`), OpenAI (`sk-*`, `sk-proj-*`), GitHub (`ghp_*`, `github_pat_*`), and AWS Key ID + Secret Key pairs.
   - Assignment detection covering quoted JSON keys (`"api_key": "..."`, `"password": "..."`) and escaped quotes (`\"`).
   - Redact source content *before* deriving outline skeletons, and mask generated skeletons again; verify logical output values before escaping them into the serialized envelope.
5. **Architectural Graph Model for `kedvio map`:**
   - Constructs a **Module Dependency Graph** across Rust, TypeScript, JavaScript, and Python based strictly on verified import declarations (`import ... from`, `use crate::...`, `from x import y`).
   - PageRank ranks module nodes by cross-file import centrality; each module entry displays its top-level exported/public symbols extracted via lexical outlines.
   - Unresolved or ambiguous references remain unlinked (no hallucinated graph edges).
   - Formally documented as an **Approximate Structural Module Map**.
   - CLI: `kedvio map [DIR] [--max-tokens N] [--json] [--max-file-size BYTES]`; default 500 estimated tokens. Both text and JSON count the entire serialized digest and report omitted modules/declarations/imports. A budget too small for a useful digest fails before stdout.
   - PageRank: damping 0.85, uniform dangling-node redistribution, up to 100 iterations, L1 threshold 1e-10; stable path ties. Only source files are read under the shared workspace traversal rules.
   - Conventional Rust declared module trees, relative TS/JS imports and known Python regular packages are supported; no external resolver, AST, runtime sys.path or compiler-level call analysis. See [language limits](docs/guides/module-maps.md).

- [x] **Task 1.1: Context Bundler Core (`src/commands/pack.rs`)**
  - Hermetic traversal engine (unconditional safety + overridable defaults, POSIX path normalization).
  - Format emitters: XML (`<file path="...">...</file>`), Markdown, and JSON.
  - Targeted credential and secret redactor with complete block masking and JSON escape handling.
  - Atomic temporary-file replacement for file destinations.
- [x] **Task 1.2: Token Budget & Progressive Skeleton Compaction**
  - Final serialized document token estimation heuristic.
  - Deterministic progressive degradation (largest/secondary files converted to lexical outlines first).
  - Fail-closed error handling (`TokenBudgetExceeded`) preserving original destination files.
- [x] **Task 1.3: Approximate Structural Module Map (`src/commands/map.rs`)**
  - Cross-file import declaration extractor for Rust, TypeScript, JavaScript, and Python.
  - In-memory module dependency graph builder with PageRank power-iteration ranking.
  - Conservative linking (unresolved references stay unlinked).
  - Compact ~500-token architectural skeleton formatter listing top-level exported symbols.
- [x] **Task 1.4: Integration Tests for `pack` & `map`**
  - [x] `tests/pack_test.rs`: Test fail-closed budget overflow, XML/Markdown formatting, atomic output replacement, and ignore precedence.
  - [x] `tests/pack_redaction_test.rs`: Test full private-key block masking, AWS pairs, JSON-escaped credentials, and multiline keys.
  - [x] `tests/map_test.rs`: Test module dependency graph and PageRank ranking on sample Rust/TS projects.

---

### Post-v0.3.0 Evaluation: Lossless TOON and AST Outlines for `pack`

These are experiments, not committed release features. Begin after `pack` and `map` complete the v0.3.0 acceptance gates. Evaluate independently before assigning an adoption version; neither blocks v0.3.0 or changes its defaults.

- [ ] **Lossless TOON experiment**
  - **Why deferred:** The existing hook encoder can discard extra fields and nested values, flatten newlines, and blur null/string/boolean distinctions. Reusing it in a source bundle would risk changing the meaning of fixtures and configuration.
  - **Prerequisites:** Define a versioned, reversible encoding/decoding contract and the supported JSON subset. Start with homogeneous flat object arrays; require exact keys, scalar type preservation, escaped delimiters/control characters, Unicode and numeric fidelity. Detect duplicate keys or other unsupported input and retain the original JSON. Broader nesting/container support requires its own preservation tests.
  - **Correctness gate:** Round-trip the supported input to equivalent values, types and structure, including null versus empty strings, boolean-like strings, large numbers, whitespace inside strings, quotes and backslashes. Original byte formatting need not survive conversion; original source stays available and unsupported files remain unchanged. Test targeted redaction before conversion and budget accounting after envelope serialization.
  - **Measurement gate:** Compare original JSON against TOON on a fixed representative fixture corpus using named, versioned model tokenizers as well as the CLI estimator. Count the whole emitted representation, including format labels and decoding instructions. Measure release-build wall time, peak memory and stripped binary size against the current `pack` baseline; publish corpus, toolchain and results.
  - **Adoption gate:** Initially expose successful conversion only as an explicit option. Convert a file only when the supported contract passes and its complete representation uses fewer measured tokens for the evaluated tokenizer; otherwise keep JSON. Promote to a default only after agent interpretation/reconstruction checks succeed and measured runtime/dependency costs are explicitly accepted. If gains are inconsistent or fidelity fails, keep it experimental or reject adoption. Never promise universal savings or tokenizer parity for the CLI estimator.

- [ ] **AST-based outline experiment**
  - **Why deferred:** v0.3.0 reuses the existing lexical scanner for declaration summaries. Grammar parsers add language-specific integration, dependency and binary-size costs; their benefit over the current scanner has not been measured.
  - **Prerequisites:** Select parser candidates compatible with Rust 1.85, supported platforms, licenses, `forbid(unsafe_code)` for Kedvio source and the single-binary/no-daemon architecture. Document transitive/native parser requirements. Start with one language before expanding to Rust, TypeScript, JavaScript and Python; make parser/grammar versions explicit.
  - **Correctness gate:** Compare against reviewed declarations/signatures and source spans on a fixed corpus covering multiline declarations, attributes/decorators, macros, generics, nested symbols, and braces in strings/comments. Test malformed/incomplete files. Parser failure or unsupported syntax must preserve full source, never silently drop declarations; unsatisfied budgets still fail closed. Parse redacted in-memory text and recheck generated output for supported credential patterns.
  - **Measurement gate:** Compare AST and lexical modes for declaration coverage, span/signature accuracy, final bundle token counts, release-build wall time, peak memory and stripped binary size. Use identical workspace inputs, formats, budgets and compaction order so traversal or ranking changes do not confound results.
  - **Adoption gate:** Begin behind an explicit option for validated languages. Adopt only when accuracy improves without regressions on the reviewed corpus, malformed-input handling is safe, deterministic output and existing quality gates pass, and measured runtime/dependency costs are explicitly accepted. Default promotion is a separate decision; AST parsing alone does not imply compiler-level import or call resolution.

- [ ] **Record adoption decisions**
  - For each experiment, publish the evidence, supported input/language scope, failure behavior, performance costs and decision: adopt as opt-in, promote to default, defer for more evidence, or reject. Assign a release target only after that decision and update this plan, the roadmap and user-facing documentation together.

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
2. **Failure Invariants:** Hooks fail open on corrupt input or missing binaries. Explicit commands such as `pack` fail closed on invalid input or unsatisfied budgets.
3. **Format Preservation:** Configuration edits to TOML/JSON files must preserve existing user comments, indentation, and custom keys.
4. **Clean Quality Suite:**
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
