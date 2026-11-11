# Serena (LSP Code Navigation)

[Serena](https://github.com/orai-sh/serena) connects Language Server Protocol (LSP) intelligence to AI agents for cross-file semantic code navigation over MCP.

---

## What It Does

- Cross-file symbol references and definitions (`find_symbol`, `get_definition`, `get_references`).
- Project-wide type hierarchies and call sites.
- Integrates with standard language servers (`rust-analyzer`, `pyright`, `tsserver`, `gopls`).

---

## Serena vs. `kedvio outline`

It is important to understand the complementary roles of Serena and `kedvio outline`:

| Dimension             | `kedvio outline <path>`                                              | Serena (`serena-agent`)                                                |
| :-------------------- | :------------------------------------------------------------------- | :--------------------------------------------------------------------- |
| **Operational Model** | Native standalone CLI command                                        | Persistent Python virtualenv MCP server                                |
| **Execution Latency** | **< 2 ms** (sub-millisecond)                                         | **3 – 10 seconds** (Python startup + LSP server boot)                  |
| **Memory Footprint**  | **0 MB** (exits immediately)                                         | **500 MB – 2 GB** (Python + language servers)                          |
| **Primary Use Case**  | Inspect single-file line ranges before calling `read(offset, limit)` | Deep semantic queries across 50+ files ("where is trait implemented?") |

Use `kedvio outline` for quick file inspection before reading. Use Serena when doing deep, project-wide semantic refactoring.

---

## Tool Profile Tuning

When run with its default `--context agent` flag, Serena registers approximately 30 tools. Many of these (reading files, listing directories, shell execution) duplicate built-in agent capabilities.

Kedvio installs Serena using the `--context claude-code` profile. This preserves code navigation tools while stripping duplicate primitives, eliminating roughly 3,500 tokens of prompt context on every interaction.

---

## Usage and Controls

Serena runs as a stdio MCP server in an isolated Python virtual environment managed by Kedvio.

```bash
# Check if Serena is active
kedvio mcp list

# Minify Serena's tool schema
kedvio mcp compact

# Disable Serena to save context tokens during standard editing
kedvio mcp disable serena

# Re-enable Serena during cross-file refactoring
kedvio mcp enable serena
```
