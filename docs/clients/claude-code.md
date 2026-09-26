# Claude Code

Kedvio configures Claude Code CLI to use managed MCP tools, workspace guidelines, and optional shell output folding.

## Configuration files

When you run `kedvio setup --client claude`, Kedvio updates:

- `~/.claude/settings.json`: Adds stdio MCP entries for tools like Serena and Context7, sets up the MarkItDown document conversion hook, and registers RTK command rewriting. Existing comments and custom keys are preserved.
- `AGENTS.md`: Adds guidelines for surgical file reads and concise reasoning to keep conversations focused.

---

## Output folding

Claude Code supports `PostToolUse` Bash hooks. Kedvio can attach a hook that folds repeating stdout lines (like compiler warnings, long test suites, or progress spinners):

```bash
# Enable output folding for Claude Code
kedvio optimize enable --client claude

# Turn it off anytime
kedvio optimize disable --client claude
```

When a command outputs identical consecutive lines, the hook replaces them with `[repeated N times]`. If the output is unique, malformed, or exceeds 256 KiB, the hook leaves it untouched.

---

## Managing addons

You can toggle individual MCP servers for Claude Code without editing `settings.json`:

```bash
# View active tools
kedvio mcp list

# Disable Serena to save roughly 3,000 tokens of tool schemas
kedvio mcp disable serena --client claude

# Turn Serena back on when needed
kedvio mcp enable serena --client claude
```
