# Kedvio Strategic Roadmap

> **Current direction — November 11, 2026:** CLI stabilization and documentation consolidation precede further app work. The app will move to a separate private repository before public CLI distribution; its unfinished native acceptance is separate from CLI closeout. See the proposed [CLI v4 closeout plan](docs/plans/cli-v4-closeout.md). Earlier combined-release and deferred-split statements below are historical and superseded by this direction.

This document outlines the evolutionary roadmap for Kedvio, balancing zero-daemon minimalism with cutting-edge local context optimization. Implementation specifications and verification checklists are tracked in [PLAN.md](PLAN.md).

---

## 🚀 Pre-Public: V3 Context Optimization Powerhouse (Active Plan / v0.2.0 Baseline)

Before making the repository public, Kedvio is shipping **V3** (`v0.2.0`) to establish a technological advantage over proxy-based solutions on macOS Apple Silicon.

### The 8 Core Capabilities (Zero Daemons, Zero Proxy Latency, 100% Private)

1. **Reversible Breadcrumb Compression (CCR Without Proxy)**:
   - Claude Code `PostToolUse` and OpenCode hooks persist full tool output to `~/.local/state/kedvio/artifacts/<sha256>.log`.
   - Injects a compact factual breadcrumb: `[Kedvio: Folded X lines. Run 'kedvio expand <id>' to inspect full output]`.
   - Implements `kedvio expand <id>` command so models can recover raw data on demand.
   - 0 daemons; executed strictly within sub-5ms transient hooks.

2. **Deterministic Prompt Cache Alignment (Prefix Stabilization)**:
   - Stabilizes and canonicalizes client configuration files (`claude.json`, `opencode.json`, `config.toml`).
   - Alphabetically sorts MCP tool definitions and canonicalizes instruction block ordering in `AGENTS.md` and `CLAUDE.md`.
   - Stabilizes managed configuration ordering for identical inputs. Provider cache reuse also depends on client/model behavior; no cache-hit percentage is guaranteed.

3. **MCP Tool Schema Minification & TOON Compacting**:
   - Experimental compaction removes metadata only from tool definitions explicitly embedded in JSON/JSONC configuration; ordinary registrations and Codex TOML stay unchanged.
   - Configuration-byte changes do not establish model-context reduction and are excluded from output-savings reporting. See [CLI gap closure](docs/plans/cli-gap-closure.md).
   - Converts uniform JSON query outputs to TOON (Token-Oriented Object Notation) single-header tables in transient hooks, slashing output tokens by 40–60%.

4. **Adaptive Failure Learning (`kedvio learn`)**:
   - On-demand CLI command that scans recent local git commit history and compiler error logs.
   - Derives targeted agent behavioral rules (e.g. surgical file reads, command prefixing) and interactively updates workspace guidelines.

5. **Lexical File Outline Mode (`kedvio outline`)**:
   - Generates compact symbol skeletons (classes, methods, signatures) without function bodies.
   - Injects guidance into `AGENTS.md` prompting agents to inspect outlines before reading large files.

6. **Interactive Terminal Dashboard (`kedvio dashboard`)**:
   - Live visual savings monitor built with `ratatui` (or `crossterm`) reading `metrics.jsonl`.
   - Real-time token counts, dollar savings, and hook latency percentiles.
   - 0 background servers; runs only while the terminal tab is open.

7. **Smart RTK Execution Wrapper & Fallback Safety**:
   - Intercepts unsupported commands (`node`, `sed`, `cat`, `python`, `awk`, `agent-browser`, `kedvio`) to bypass RTK with `exec "$@"`, permanently eliminating `error: unrecognized subcommand` failures.
   - Auto-routes package manager tool invocations (`pnpm exec vitest`) to RTK's native parsers.
   - Configures `passthrough_max_chars = 250` for high compression on short outputs (`git status`, `git diff`).

8. **Self-Healing Diagnostics & Automated Repair (`kedvio doctor` / `repair`)**:
   - Validates checksums against receipts, tracks symlink health, detects wrapper drift, and repairs configurations while strictly preserving user-modified keys.

---

## 🎨 Pre-Public: Visual Branding & Media

- [x] **Design Kedvio Brand Identity**:
  - Dark-mode optimized vector/SVG logo (`assets/logo.svg` and `assets/logo.png`) for minimal README header.
  - 1280x640 Open Graph preview image for GitHub social cards and link unfurling (`assets/social-card.png`).
- [x] **Interactive Terminal Demo Recording (VHS)**:
  - Create reproducible tape script (`docs/demo.tape`) with Charm VHS.
  - Record safe sample-workspace `kedvio map` and `kedvio pack` commands without modifying client settings.
  - Render lightweight animated GIF/WebP (`assets/demo.gif`).

---

## 🛡️ Release & Acceptance Quality Checks

v0.3.2 is published in the private repository; its [release preparation record](docs/release/v0.3.2-readiness.md) supplements the earlier acceptance evidence. The [v0.3.1 readiness record](docs/release/v0.3.1-readiness.md) records the earlier acceptance evidence and limitations; the [repository audit](docs/plans/repository-audit-cleanup.md) tracks subsequently discovered defects. GitHub Releases continue during development. Making the project public and public package distribution (including Homebrew) are held until the committed PLAN.md is complete and the user explicitly authorizes public launch. Optional TOON/AST evaluations do not block plan completion.

- [ ] **Optional Changelog Presentation & Historical Release-Note Polish**:
  - Eliminate robotic 600-line raw commit dumps in release notes.
  - Redesign `cliff.toml` and release workflow to filter internal test/CI/chore noise and group features under customer-centric headings.
  - Deliver human-curated release notes matching Repomix and Astro (executive summary, hero highlights, code examples, benchmark table, and collapsible commit log).
  - Update GitHub release `v0.2.0` with curated release notes (draft not yet created: `docs/release/v0.2.0-release-notes.md`).
- [x] **macOS Apple Silicon Acceptance (Same-Machine Alternative)**:
  - User authorized the populated MacBook because no clean device is available. Packaged CLI, managed runtimes, document conversion and real MCP requests pass without changing client configs.
  - Install/update/rollback/uninstall behavior passes isolated lifecycle tests; no fresh real-client installation or clean-device result is claimed.
- [x] **Automated Release Workflow & Recovery Verification**:
  - Validate `.github/workflows/release.yml` candidate packaging and recovery procedures per [docs/release/maintainer-runbook.md](docs/release/maintainer-runbook.md).
  - Ensure SHA-256 digest creation and byte-for-byte artifact immutability.
- [x] **Security, License & Secret Scans**:
  - Gitleaks validation (`.gitleaks.toml`) across git commit history.
  - Cargo deny check (`deny.toml`) for license compliance and duplicate dependency auditing.

---

## 📦 Pre-Public & Launch: Distribution, Cross-Platform & Ecosystem

- [ ] **Cross-Platform Support (Linux)**:
  - Enable Linux (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`) release builds in CI.
  - Expand client adapter path resolution for Linux standard desktop/CLI environments.
- [ ] **Homebrew Tap & Formula**:
  - The 0.3.1 formula URL/checksum, audit and authenticated installation test are complete; a public tap and automatic updates remain later distribution work.
  - Maintain `Formula/kedvio.rb` and create `homebrew-kedvio` tap or submit to homebrew-core once repository meets maturity criteria.
  - Automate formula updates in GitHub Actions release workflow.
- [ ] **Cargo Ecosystem Distribution**:
  - Verify `cargo publish --dry-run` and publish crate to [crates.io](https://crates.io).
  - Support `cargo binstall kedvio` for fast binary installation without local compilation.
- [ ] **Optional Menu-Bar Companion (`kedvio-bar`)**:
  - Decoupled native macOS Swift menu-bar app reading `metrics.jsonl` for users who desire an ambient GUI.

---

## 🌟 Planned Workspace Intelligence & Protocol Platform (`v0.3.0` – `v0.5.0`)

V4 closes the competitive gaps with Repomix, Extra Headroom, RTK, and Aider, establishing Kedvio as the comprehensive zero-daemon context platform.

### Phase 4.1: Workspace Context Intelligence (`v0.3.0`)

- [x] **Whole-Workspace Context Bundler (`kedvio pack`)**:
  - Native Rust alternative to Repomix with progressive compaction and fail-closed budget limits.
  - Core files in full source; secondary files reduced to lexical outlines (`kedvio outline`) when constrained by `--max-tokens`.
  - Data preservation: JSON/YAML/CSV fixtures retained intact (lossless TOON conversion deferred).
  - Targeted credential and secret redactor with complete block masking (private keys, AWS, OpenAI, Anthropic, GitHub).
  - Formats: `--format xml`, `--format markdown`, `--format json`.
  - Atomic destination replacement preserving existing files on validation failure.
- [x] **Approximate Structural Module Map (`kedvio map`)**:
  - Cross-file import dependency graph across Rust, TypeScript, JavaScript, and Python.
  - PageRank module ranking with top-level exported symbol summaries.
  - Conservative edge linking without hallucinated dependencies.
  - Default 500 estimated token text/JSON digest with explicit omission counts; manual injection into agent instructions. [Language scope and budgets](docs/guides/module-maps.md).

### Post-v0.3.0 Experiments: Evidence Before Adoption

Initial evaluation is closed with [recorded decisions](docs/evaluations/pack-compaction/decisions.md), not production adoption. Reopen only a specifically scoped proposal under its recorded conditions. No adoption version is committed; v0.3.0 retains original-format data and lexical outlines. Detailed prerequisites and decision gates are in [PLAN.md](PLAN.md#post-v030-evaluation-lossless-toon-and-ast-outlines-for-pack). The [evaluation plan](docs/plans/pack-compaction-evaluation.md) freezes controls first, then evaluates Rust syntax extraction and TOON independently; no adoption version or default change is committed. Explicit [decision closure](docs/evaluations/pack-compaction/decisions.md) is required before continuing v0.4 work, as requested by the user.

- [x] **Initial lossless TOON evaluation — retain original-format data**:
  - Originally deferred for data-loss risks. The audited hook encoder now rejects unsupported data and preserves escaped scalars; pack still needs a decoder, unambiguous root shape and a verified reversible contract.
  - Require a reversible, versioned contract, round-trip tests for values/types/structure, unchanged fallback for unsupported input, and redaction/budget integration.
  - Measure complete-document token savings with named tokenizers, release-build speed, memory and binary size. Start opt-in; adopt only proven, smaller representations. Default promotion requires agent interpretation checks and an explicit cost/benefit decision.
- [x] **Initial syntax-outline evaluation — retain lexical defaults**:
  - Deferred because parser accuracy benefits have not yet justified language integration and dependency costs.
  - Require compatible parsers/grammars, reviewed declaration/span accuracy tests, safe malformed-input handling, deterministic output and full-source fallback.
  - Compare against lexical outlines for accuracy, token footprint, speed, memory and binary size. Start with one language and an explicit option; expand or promote only after recorded evidence supports it.
- [x] **Publish an adoption decision for each experiment**:
  - Adopt opt-in, promote to default, defer or reject, with supported scope and measured costs. Assign a release target only after evaluation.

### Phase 4.2: Prompt-Cache Telemetry, Stdio MCP & Optional Mac App (`v0.4.0`)

Follow the [phased delivery plan](docs/plans/v0.4/README.md), [contract](docs/plans/v0.4/contracts.md) and [decision review](docs/plans/v0.4/decisions.md). Contract approved in PR #14. The qualification, ingestion, reporting, server and selected native-client implementations are merged. Their scoped evidence is linked from the delivery plan; closeout review and release-artifact verification remain open. Interim releases remain 0.3.x; no milestone release is authorized by these checkboxes.

- [x] **Opt-in transcript ingestion:** Provider-specific Claude/Codex accounting, bounded private state, atomic checkpoints/deduplication and explicit unknown/partial coverage. Source logs remain unchanged.
- [x] **Cache reporting:** Covered cache-read token share in `savings --cache`/dashboard; dollar estimates require explicit pricing assumptions and do not measure causal Kedvio or invoice savings.
- [x] **Headless, client-launched stdio MCP:** Client-attached lifecycle; outline/pack/map with explicit workspace roots, expand only with explicit artifact grants; SDK/protocol, resource and cancellation gates before adoption.
- [x] **Client acceptance:** VS Code 1.144.0 native API and Antigravity IDE 2.5.5 native agent routes passed fresh-candidate discovery, one-time permissions, invocation, cancellation/recovery and removal/shutdown checks on this Mac. See the [current matrix](tools/mcp-client-acceptance/ide-matrix.json) for exact provenance and limitations; model-driven Copilot chat is unclaimed. Keep automated configuration/protocol coverage for existing adapters; other IDE native tests are deferred below. Official release-artifact verification remains separate.
- [ ] **Native macOS Menu-Bar Companion (`apps/kedvio-bar/`)**:
  - Optional native Swift/SwiftUI Dashboard and integration controls over the independent Rust core; workspace packing is optional and CLI-only onboarding remains complete. See [scope and metrics readiness](docs/plans/v0.4/mac-companion-readiness.md).
  - The Dashboard/integration-manager revision implements shared reviewed setup, scoped MCP controls, durable engine bootstrap and native operation history. [The revised design](docs/plans/v0.4/mac-companion-design.md) and [implementation plan](docs/plans/v0.4/mac-companion-implementation.md) track delivery; [native acceptance](docs/evaluations/mac-companion/native-acceptance.md) distinguishes automated, user-observed and unqualified gates. Preserve priorities 1–4, unknown/partial/stale states and independent app/core lifetimes. Stored client labels are not active-session telemetry; research does not imply production AST/TOON adoption.
- [ ] **Stable release:** Finish and review the full milestone before explicitly authorizing v0.4.0 preparation. Interim GitHub releases remain 0.3.x. No speculative alpha/beta/rc tags or public distribution changes.

### Deferred evaluation: separate Kedvio Bar repository

- [ ] **Evaluate moving `apps/kedvio-bar/` into a separate GitHub repository** after the native UI and app/core boundary are accepted. Independent app delivery could simplify ownership and release cadence; it also adds cross-repository compatibility and packaging work. This is an evaluation, not an approved migration or a v0.4.0 blocker.
- **Prerequisites:** Versioned, documented inspection/report/review/apply contracts; an explicit compatible CLI version range; fixtures and tests covering supported app/CLI combinations and incompatible-core behavior; independently reproducible app builds and CI; and clear ownership of signing, updates, releases and issue tracking.
- **Preserve:** CLI-only installation/onboarding, the optional app, durable core lifetime after app removal, independent measurement consent, reviewed configuration changes and verified engine provenance. Keep configuration logic in the core rather than duplicating it in the app repository.
- **Decision gate:** Compare the maintenance cost against staying in this repository; define source/history migration, documentation links, dependency/artifact verification and a reversible transition before creating or moving the project. No separate repository or release is authorized yet.

### Deferred native IDE acceptance (after v0.4.0)

Limit v0.4.0 to VS Code and Antigravity so unavailable apps, account requirements and OS isolation work do not delay delivery. Existing configuration adapters and automated safety tests remain; configuration checks do not certify native invocation.

- [ ] **Cursor:** Resume exact-version native invocation, permissions, cancellation/recovery, reload and removal using an authenticated isolated test profile. Retain the earlier discovery evidence with its original provenance.
- [ ] **Devin / legacy Windsurf:** Test each distinct configuration target with its matching installed client and isolated profile; authenticate where required. Do not substitute Devin evidence for legacy Windsurf.
- [ ] **Claude Desktop:** Use a separate macOS user or VM for native discovery, invocation, permissions and lifecycle/removal acceptance.

These are non-blocking follow-ups with no committed release version. Promote each client to native-qualified support only after its evidence passes. The user explicitly parked broader integration expansion on 2026-11-02 while prioritizing the optional app, comparative benchmarks, reporting clarity and targeted AST/TOON evaluation. Provider/account management and persistent-memory/proxy expansion are also outside that delivery.

### Phase 4.3: Cross-Platform & Distribution Ecosystem (`v0.5.0`)

- [ ] **CI Token Budget Action (`actions/kedvio-action/`)**:
  - Pre-packaged GitHub Action to enforce PR context budgets.
