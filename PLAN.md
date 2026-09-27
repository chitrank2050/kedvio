# Kedvio — V3 Implementation Plan

> **Current Status: V3 Active Planning & Execution.**
> Archived historical plans:
> - [V1 Completed Plan](docs/archive/PLAN-v1-completed.md)
> - [V2 Completed Plan](docs/archive/PLAN-v2-completed.md)

**Goal:** Transform Kedvio from a setup and tool manager into the definitive zero-daemon, privacy-first local context optimization control plane for macOS Apple Silicon — delivering the context reduction power of Headroom and ExtraHeadroom without in-path proxies, background daemons, or cloud telemetry.

**Architecture:**
- **Zero Runtime Overhead**: Single-binary Rust CLI. It configures clients, installs tools, and exits. Zero background daemons, zero resident memory proxies, zero network listeners.
- **Decoupled & Opt-In**: Every advanced optimization feature is modular and opt-in. The lean core remains untouched.
- **Fail-Open Transient Hooks**: Hook logic (Claude Code `PostToolUse`, OpenCode output plugins) executes in sub-5ms and fails open on any timeout, error, or oversized payload.
- **100% Offline & Private**: All metrics and artifacts reside locally in `~/.local/state/kedvio/`. No telemetry, no cloud accounts, no API key interception.

**Specs & Reference:**
- [ARCHITECTURE.md](ARCHITECTURE.md)
- [SECURITY.md](SECURITY.md)
- [ROADMAP.md](ROADMAP.md)
- [docs/troubleshooting.md](docs/troubleshooting.md)

---

## Global Constraints

1. **Zero Daemons / 0 MB RAM**: Never introduce a persistent background process or HTTP server in the default workflow.
2. **Backward Compatibility**: Fully preserve V1/V2 state, client adapter interfaces, format-preserving configs, and ledger receipts.
3. **Fail-Open Policy**: Any hook failure, timeout, or invalid payload must exit 0 and leave agent output unmodified.
4. **Quality Gates**: Every milestone must pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo doc --no-deps`.
5. **Intra-doc & Lint Rules**: `#![warn(missing_docs)]` and `#![forbid(unsafe_code)]` enforced across production crates. No `unwrap()` or `expect()` in `src/`. No milestone numbers in production code comments.

---

## Phase 1 — Reversible Breadcrumb Compression (CCR Without Proxy)

**Goal:** Provide Content-Compressed Retrieval (CCR) like Headroom, but without running an HTTP proxy. Replace noisy, folded tool outputs with a factual breadcrumb and allow models or users to retrieve the exact original output on demand.

- [ ] **Task 1.1: Local Artifact Store in `src/state/artifacts.rs`**
  - Implement content-addressed local artifact store at `~/.local/state/kedvio/artifacts/<sha256>.log`.
  - Include metadata envelope: original byte count, timestamp, generating client, and source command.
  - Implement atomic writes and strict permissions (`0o600`).
- [ ] **Task 1.2: Hook Integration (Claude Code & OpenCode)**
  - Expand Claude Code `PostToolUse` Bash optimizer and OpenCode plugin: when output is folded, save full raw text to the artifact store.
  - Replace output with compact, factual breadcrumb:
    `[Kedvio: Folded X lines (saved Y KB). Retrieve full output with 'kedvio expand <id>' or inspect <path>]`
  - Ensure failure to write artifact fails open cleanly (preserves folding or leaves original output untouched).
- [ ] **Task 1.3: `kedvio expand <id>` CLI Command**
  - Implement `kedvio expand <id>` to dump or pipe original artifact content to stdout.
  - Support `--head <n>` and `--tail <n>` flags for surgical inspection.
- [ ] **Task 1.4: Bounded Retention & Cleanup**
  - Add automatic age-based (default 7 days) and size-based (max 50 MB total) pruning for `~/.local/state/kedvio/artifacts/`.
  - Wire pruning into `kedvio doctor` and `kedvio repair`.
- [ ] **Task 1.5: Test Suite**
  - Unit and integration tests covering artifact creation, retrieval, breadcrumb formatting, corrupt files, and fail-open paths.

---

## Phase 2 — Deterministic Prompt Cache Alignment (Prefix Stabilization)

**Goal:** Maximize Anthropic and OpenAI KV prompt cache hits (targeting 90%+) by enforcing byte-identical, deterministic prefix ordering across client configurations, schemas, and workspace guidelines.

- [ ] **Task 2.1: Deterministic Client Configuration Sorting**
  - Enforce canonical alphabetical sorting for MCP tool registrations in `claude.json`, `opencode.json`, and `config.toml`.
  - Canonicalize JSON and TOML key ordering during format-preserving writes.
- [ ] **Task 2.2: Deterministic Instruction Sequencing**
  - Enforce canonical block ordering in managed instruction files (`AGENTS.md`, `CLAUDE.md`).
  - Guarantee that workspace rules are placed in an exact, deterministic position relative to user instructions.
- [ ] **Task 2.3: Cache Alignment Verification in `kedvio doctor`**
  - Add diagnosis check in `kedvio doctor` that verifies if client configurations deviate from canonical cache-aligned ordering.
  - Add auto-repair action in `kedvio repair` to re-align drifted configuration keys.
- [ ] **Task 2.4: Test Suite**
  - Integration tests verifying idempotency and byte-for-byte identical output across repeated setup runs.

---

## Phase 3 — MCP Tool Schema Minification (Compact Tool Definitions)

**Goal:** Cut 5,000–10,000 base tokens off every prompt by stripping redundant descriptions and whitespace from MCP tool definitions at install/config time.

- [ ] **Task 3.1: Schema Minification Engine in `src/integrations/schema.rs`**
  - Implement JSON schema pruner that strips verbose descriptions while preserving:
    - Tool names, parameter names, primitive types (`string`, `integer`, etc.), `required` arrays, and `enum` values.
  - Minify JSON whitespace and formatting in client tool declarations.
- [ ] **Task 3.2: CLI & Adapter Integration**
  - Add `kedvio mcp compact [--client <client>]` command.
  - Add `--compact` flag to `kedvio mcp install` and `kedvio setup`.
  - Support restoring full schema definitions via `kedvio mcp uncompact`.
- [ ] **Task 3.3: Metrics & Token Accounting**
  - Measure and record schema byte/token reductions into `metrics.jsonl` when schema minification is enabled.
- [ ] **Task 3.4: Test Suite**
  - Verify schema validity against standard JSON Schema validators; ensure agent tool invocation remains 100% compatible.

---

## Phase 4 — Adaptive Failure Learning (`kedvio learn`)

**Goal:** Analyze recent terminal errors, failed commands, and git commits to synthesize surgical, actionable rules into `AGENTS.md` and `CLAUDE.md`, preventing repetitive token-wasting failures.

- [ ] **Task 4.1: Failure Pattern Analyzer in `src/commands/learn.rs`**
  - Scan recent git history and local error logs for common failure signatures (e.g. build failure loops, oversized reads, missing dependency paths).
- [ ] **Task 4.2: Rule Synthesis & Interactive Approval**
  - Synthesize minimal, high-impact guidelines (e.g. "Always run `cargo check` before full build", "Use limit=50 with read tool on files >100 lines").
  - Interactively prompt developer before appending rules to `AGENTS.md` / `CLAUDE.md`.
- [ ] **Task 4.3: Test Suite**
  - Tests covering pattern matching against synthetic failure fixtures and dry-run output validation.

---

## Phase 5 — AST-Aware File Outline Mode (`kedvio outline`)

**Goal:** Enable agents to inspect high-level code structure (signatures, types, classes) without loading thousands of lines of function bodies into context.

- [ ] **Task 5.1: Outline Extraction Engine**
  - Implement `kedvio outline <path>`: generates compact symbol outlines for Rust, TypeScript/JavaScript, and Python.
  - Support `--depth <n>` and `--types-only` filters.
- [ ] **Task 5.2: Managed Client Instruction Guidance**
  - Update managed `AGENTS.md` instructions with outline-first navigation patterns:
    "For files over 150 lines, inspect symbol outline before full file read."
- [ ] **Task 5.3: Test Suite**
  - Snapshot tests verifying outline extraction across representative multi-language source files.

---

## Phase 6 — Interactive Terminal Dashboard (`kedvio dashboard` / TUI)

**Goal:** Provide the visual polish of ExtraHeadroom's live dashboard in a zero-daemon terminal UI powered by `ratatui`.

- [ ] **Task 6.1: TUI Architecture in `src/dashboard/`**
  - Add optional `ratatui` + `crossterm` dependency.
  - Implement `kedvio dashboard` (and `kedvio savings --watch`).
- [ ] **Task 6.2: Live Metrics Visualizer**
  - Read `~/.local/state/kedvio/metrics.jsonl` via event-driven file notifications.
  - Render real-time gauges: Total Tokens Saved, Estimated Cost Savings ($), Hook Latency Percentiles (p50/p95), and Top Savings by Tool.
- [ ] **Task 6.3: Zero-Overhead Lifecycle**
  - Active only while the terminal window is open; cleanly terminates on `q` or `Esc`. Zero resident memory after exit.
- [ ] **Task 6.4: Test Suite**
  - Headless terminal rendering tests validating data binding and layout stability.

---

## Phase 7 — Skills-Driven Pre-Public Codebase & Security Audit

**Goal:** Perform an exhaustive, multi-dimensional code audit across `src/`, `tests/`, and client configuration adapters using the full suite of specialized skills in `~/.agents/skills/`, addressing all findings before the repository is published.

### Applied Skills Roster:
1. **`rust-best-practices`** (Apollo Handbook: Chapters 1–9)
2. **`rust-async-patterns`** (Tokio, async cancellation, non-blocking execution)
3. **`posture-security`** & **`posture-core`** (Zero-trust invariants, defensive boundaries, PII/secret hygiene)
4. **`improve-codebase-architecture`** & **`api-design-principles`** (Deep modules, clean seams, locality)
5. **`posture-testing`** & **`tdd`** (Hermetic testing, edge-case determinism, regression defense)
6. **`systematic-debugging`** & **`requesting-code-review`** (Pre-release audit checklist, root-cause verification)

---

### Audit Tasks & Verification Gates:

- [ ] **Task 7.1: Idiomatic Rust Architecture & Memory Efficiency (`rust-best-practices`)**
  - **Ownership & Borrowing (Ch 1)**: Audit all function signatures for `&str` vs `String` and `&[T]` vs `Vec<T>`. Eliminate redundant `.clone()` calls across hot paths (output hooks, metrics ledger writes, JSON/TOML parsers).
  - **Performance Mindset (Ch 3)**: Verify stack vs heap allocations; avoid intermediate `.collect()` calls; benchmark release builds with zero-cost abstractions.
  - **Type-State Pattern (Ch 7)**: Ensure installer, repair engine, and ledger lifecycles enforce state transitions at compile time.
  - **Pointers & Concurrency (Ch 9)**: Verify `Send`/`Sync` safety and lock file exclusive acquisition semantics (`src/state/lock.rs`).

- [ ] **Task 7.2: Error Boundaries & Async Correctness (`rust-best-practices` Ch 4, `rust-async-patterns`)**
  - **Zero Panics Invariant**: Enforce strict `thiserror`-based `KedvioError` propagation. Zero `unwrap()` or `expect()` across all `src/` production code.
  - **Async Discipline**: Audit any async blocks/hooks to ensure no blocking operations inside async contexts, proper cancellation handling, and bounded timeouts.
  - **Defensive Error Codes**: Verify that errors returned to CLI users disclose zero internal paths or stack traces.

- [ ] **Task 7.3: Zero-Trust Security, Secret Hygiene & Filesystem Safety (`posture-security`, `posture-core`)**
  - **Zero Secret/PII Leakage**: Ensure logs, traces, and metrics ledger events scrub all tokens, API keys, and environment variables.
  - **Input Bound Enforcement**: Enforce strict payload size limits across all hooks, client inputs, and ledger writes (256 KiB limit, fail-open).
  - **Filesystem & Staging Safety**: Verify strict `0o600` permissions on state and lock files; verify archive traversal (`../`) and escaping symlink rejections; ensure atomic swaps and clean staging directory purge on exit.
  - **Supply Chain & Workflows**: Run `zizmor` on all GitHub Actions workflows; enforce pinned actions, SHA-256 download verifications, and repository visibility guards on release attestations.

- [ ] **Task 7.4: Architectural Deepening & Interface Seams (`improve-codebase-architecture`, `api-design-principles`)**
  - **Deep Modules**: Verify that client adapters (`ClaudeCodeAdapter`, `OpenCodeAdapter`, `CodexAdapter`) expose clean, minimal interfaces while hiding complex format-preserving JSON/TOML AST manipulations.
  - **Locality & Seams**: Ensure no client-specific structures leak into shared transaction or health diagnostics code.
  - **Zero-Daemon Invariant**: Audit all new V3 modules to guarantee 0 background servers, 0 background daemons, and 0 resident memory footprint.

- [ ] **Task 7.5: Hermetic Testing & Pre-Release Code Review (`posture-testing`, `tdd`, `requesting-code-review`)**
  - **Hermetic Isolation**: Ensure all 36+ test suites run 100% offline without network requests or external client binary dependencies.
  - **Edge-Case Matrix**: Verify test coverage for corrupted ledgers, missing binaries, timeout fallbacks, partial installs, and concurrent lock contention.
  - **Linting & Documentation Gates**:
    - `cargo fmt --check` (zero formatting issues)
    - `cargo clippy --all-targets --all-features -- -D warnings` (zero warnings)
    - `cargo test` (100% pass)
    - `cargo doc --no-deps` (zero broken links, complete rustdoc coverage with `#![warn(missing_docs)]`)
    - `#![forbid(unsafe_code)]` compliance across all crates.


