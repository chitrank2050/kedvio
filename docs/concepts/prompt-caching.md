# Deterministic Prompt Cache Alignment

Modern LLMs (Claude 3.5 Sonnet, GPT-4o, and local models) employ **Key-Value (KV) Prompt Caching**. When an agent sends a prompt whose prefix byte-for-byte matches an earlier prompt, the model reuses pre-computed KV states, slashing input latency by up to 80% and API input costs by up to 90%.

However, prompt caching is fragile: **a single changed byte, reordered key, or shifting timestamp invalidates the entire cache from that point forward.**

---

## How Kedvio Guarantees 90%+ Cache Hit Rates

Kedvio enforces strict prompt cache alignment across all managed configuration and instruction files:

### 1. Canonical Alphabetical Ordering
In `config.toml` (Codex) and `settings.json` (Claude Code), tool declarations, MCP servers, and environment variables are sorted in strict canonical alphabetical order. This prevents arbitrary reordering when tools are added, removed, or updated.

### 2. Stable Instruction Prefix Headers
Kedvio inserts managed instruction blocks (`AGENTS.md`, `CLAUDE.md`) using strict fence markers:

```markdown
<!-- BEGIN KEDVIO MANAGED -->
... stable rules ...
<!-- END KEDVIO MANAGED -->
```

Kedvio places these blocks deterministically immediately after top-level `# Title` headings and preserves user-authored content outside the markers, ensuring the prompt cache prefix remains stable across git commits and work sessions.

### 3. Schema Pruning (`kedvio mcp compact`)
By minifying bloated tool definitions and stripping redundant whitespace and verbose descriptions, Kedvio keeps the static system prompt compact and immutable, maximizing cache hit stability.

---

## Drift Detection & Automatic Repair

Configuration drift can quietly invalidate your prompt cache over time. Kedvio's diagnostic engine continuously guards against this:

```bash
# Check if client configurations have drifted from canonical cache alignment
kedvio doctor

# Automatically realign configurations to canonical byte order
kedvio repair --yes
```
