# Codex CLI

Kedvio configures OpenAI Codex CLI with format-preserving configuration files and workspace instructions.

## Configuration files

When you run `kedvio setup --client codex`, Kedvio updates:

- `~/.codex/config.toml`: Registers stdio MCP servers (like Serena, Context7, and Codebase Memory) using absolute paths. Formatting and existing TOML comments are preserved.
- `AGENTS.md`: Adds guidelines for surgical file reads and RTK command prefixing.

---

## Workspace instructions

Codex reads project instructions from `AGENTS.md` in the current workspace. Kedvio manages a marked section inside this file:

```markdown
<!-- BEGIN KEDVIO MANAGED -->
When running verbose CLI commands such as cargo test, cargo clippy,
git status, or pytest, prefix them with rtk when the local installation
supports it (for example, rtk cargo test).
<!-- END KEDVIO MANAGED -->
```

Any personal instructions or rules outside this block are left completely untouched during updates or uninstalls.

---

## Managing addons

You can turn individual MCP servers on or off for Codex using the CLI:

```bash
# Disable Codebase Memory for Codex
kedvio mcp disable codebase-memory --client codex

# Turn it back on
kedvio mcp enable codebase-memory --client codex
```
