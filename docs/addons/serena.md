# Serena (Semantic LSP Assistant)

[Serena](https://github.com/orai-sh/serena) is a code-aware Language Server Protocol (LSP) assistant that provides AST-level code navigation for AI agents.

## Supported Capabilities

- Symbol definition and reference lookups (`find_symbol`, `get_definition`, `get_references`)
- File outlines and hierarchy inspection
- Multi-language LSP support (Rust, TypeScript, Python, Go, C/C++)

## Kedvio Profile Tuning

When installed generically (`--context agent`), Serena exposes ~30 tools, many of which duplicate native agent capabilities like reading files, listing directories, and running shell commands.

Kedvio automatically configures Serena with tailored profiles (such as `--context claude-code`) for CLI agents. This:
- Retains semantic LSP operations
- Strips redundant file and bash schemas
- Saves ~3,500 tokens of system prompt context per turn

## Configuration & Management

Serena runs as a direct stdio MCP server managed by Kedvio.

```bash
# Check if Serena is enabled
kedvio mcp list

# Disable Serena to conserve tokens
kedvio mcp disable serena

# Re-enable Serena for semantic symbol refactoring
kedvio mcp enable serena
```
