# Codex CLI Integration Guide

Kedvio configures the OpenAI Codex CLI using format-preserving TOML edits, deterministic prompt cache alignment, and managed workspace instruction blocks.

---

## 1. Managed Configurations

When you configure Codex (`kedvio setup --client codex`), Kedvio manages:

- `~/.codex/config.toml`: Registers stdio MCP servers (Serena, Context7, Codebase Memory) using absolute binary and runtime paths. All TOML comments, inline tables, and custom keys are preserved using `toml_edit`.
- `~/.codex/AGENTS.md`: Injects deterministic token-saving guidelines within a fenced block.
- `~/.codex/RTK.md`: Provides the exact tool mapping and command prefixes for RTK compression.

---

## 2. Proactive Context Optimization (`kedvio optimize`)

Codex CLI executes shell commands directly in its subprocess environment and feeds stdout straight to the model. Because Codex lacks a post-tool output-rewriting hook, Kedvio optimizes Codex **proactively at the source**:

```bash
# Enable proactive optimization for Codex
kedvio optimize enable --client codex

# Check active status across clients
kedvio optimize status
```

### How Proactive Steering Works

When enabled, Kedvio injects managed steering instructions into `~/.codex/AGENTS.md` and links `@~/.codex/RTK.md`:

```markdown
<!-- BEGIN KEDVIO MANAGED -->
Prefix verbose CLI checks with `rtk` when supported. Use raw commands when exact source text or whitespace diagnostics are needed.

Before source reads use codebase-memory or Serena symbol/call-site discovery when available. If no index exists, use narrow `rg` searches rather than indexing the whole repository solely for a small task.

For files over 150 lines, run `kedvio outline <path>` before inspecting explicit line slices. If Kedvio is unavailable, use an available symbol outline or scoped search. Avoid broad repository scans and unbounded output.
<!-- END KEDVIO MANAGED -->

@/Users/<user>/.codex/RTK.md
```

This instructs Codex to:

1. Route test runners (`vitest`, `cargo test`, `npm test`) through `rtk` filters, saving up to 95% of output tokens.
2. Inspect symbol outlines with `kedvio outline` instead of dumping hundreds of lines of source code into context.

---

## 3. Deterministic Prompt Cache Alignment

OpenAI models rely on KV prompt caching for identical prefix blocks. To guarantee 90%+ cache hit rates, Kedvio enforces canonical, byte-identical ordering in `config.toml` and workspace instruction files:

- MCP tool declarations are sorted alphabetically.
- Managed rule blocks maintain stable header positions.
- Running `kedvio doctor` flags configuration key drift, and `kedvio repair` restores canonical order automatically.

---

## 4. Addon Management & Schema Minification

```bash
# Minify MCP schemas for Codex
kedvio mcp compact --client codex

# Disable unused tools to conserve prompt tokens
kedvio mcp disable codebase-memory --client codex

# Check active status
kedvio mcp list

# Re-enable when needed
kedvio mcp enable codebase-memory --client codex
```
