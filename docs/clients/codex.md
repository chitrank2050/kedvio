# Codex CLI Integration Guide

Kedvio configures the OpenAI Codex CLI using format-preserving TOML edits, deterministic prompt cache alignment, and managed workspace instruction blocks.

---

## 1. Managed Configurations

When you configure Codex (`kedvio setup --client codex`), Kedvio manages:

- `~/.codex/config.toml`: Registers stdio MCP servers (Serena, Context7, Codebase Memory) using absolute binary and runtime paths. All TOML comments, inline tables, and custom keys are preserved using `toml_edit`.
- `AGENTS.md`: Injects deterministic token-saving guidelines within a fenced block.

---

## 2. Deterministic Prompt Cache Alignment

OpenAI models utilize KV prompt caching for identical prefix blocks. To guarantee 90%+ cache hit rates, Kedvio enforces canonical, byte-identical ordering in `config.toml` and workspace instruction files:

- MCP tool declarations are sorted alphabetically.
- Managed rule blocks maintain stable header positions.
- Running `kedvio doctor` flags configuration key drift, and `kedvio repair` restores canonical order automatically.

---

## 3. Workspace Instruction Sequencing

Codex reads project instructions from `AGENTS.md` in the active workspace. Kedvio injects a demarcated managed block:

```markdown
<!-- BEGIN KEDVIO MANAGED -->
When running verbose CLI commands such as `cargo test`, `cargo clippy`,
`git status`, or `pytest`, prefix them with `rtk` when the local installation
supports it (for example, `rtk cargo test`).

For files over 150 lines, run `kedvio outline <path>` to inspect symbol signatures
and line number ranges before full file read.
<!-- END KEDVIO MANAGED -->
```

Any custom instructions, developer notes, or project-specific rules outside this fenced block are preserved across all installs, updates, and repairs.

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
