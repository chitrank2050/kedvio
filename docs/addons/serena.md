# Serena (code navigation)

[Serena](https://github.com/orai-sh/serena) connects Language Server Protocol (LSP) features to AI agents for code navigation.

## What it does

- Symbol definitions and references (`find_symbol`, `get_definition`, `get_references`)
- File outlines and symbol hierarchy
- Works across languages with standard language servers (Rust, TypeScript, Python, Go, C/C++)

---

## Tool profile tuning

When run with its default `--context agent` flag, Serena registers about 30 tools. Many of these (like reading files, listing directories, and running shell commands) duplicate tools that agents already have.

Kedvio sets up Serena using the `--context claude-code` profile for CLI agents. This keeps the LSP navigation tools and drops the overlapping file and shell tools, saving roughly 3,500 tokens of prompt context on each turn.

---

## Usage and controls

Serena runs as a standard stdio MCP server configured by Kedvio.

```bash
# Check if Serena is active
kedvio mcp list

# Turn off Serena to save tokens
kedvio mcp disable serena

# Turn Serena back on when doing refactoring or symbol searches
kedvio mcp enable serena
```
