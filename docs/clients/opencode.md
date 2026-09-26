# OpenCode and local models

OpenCode works well with local models like Qwen 27B on Apple Silicon using oMLX, Ollama, or LM Studio. But local setups have strict memory limits and smaller effective context windows than cloud models. 

When you load several full-featured MCP servers into a local agent, the tool definitions alone can consume thousands of tokens on every single turn. This quickly eats up context and leads to slowdowns and premature compaction.

Kedvio helps with three practical adjustments:

---

## 1. Serena tool profile pruning

By default, Serena exposes around 30 tools. Many of them (like `read_file`, `list_dir`, and `execute_shell_command`) are already built right into OpenCode. 

Loading duplicate definitions into the prompt is pure waste. When Kedvio sets up Serena for OpenCode, it uses the `--context claude-code` profile. This strips out the overlapping file and bash tools, leaving only code navigation tools like `find_symbol`, `get_definition`, and `get_references`. 

This single change saves roughly 3,500 tokens of prompt overhead per interaction.

---

## 2. Surgical read guidelines in AGENTS.md

Local models can easily get bogged down if they dump 500 lines of code into context just to find a single function. Kedvio adds a managed block to your workspace `AGENTS.md` with guidelines for OpenCode:

- Always specify `offset` and `limit` when calling OpenCode's `read` tool on files longer than 150 lines.
- Use `grep` or symbol lookups before viewing full files.
- Make targeted line edits rather than replacing entire files.
- Prefix verbose commands like `cargo test` and `git status` with `rtk`.

---

## 3. Toggling addons dynamically

If you only need quick edits and don't need semantic code intelligence or documentation search, turn them off to keep your prompt fast:

```bash
# Disable heavy MCP servers for OpenCode
kedvio mcp disable serena --client opencode
kedvio mcp disable context7 --client opencode

# Check current status
kedvio mcp list

# Turn Serena back on when you are doing cross-file refactoring
kedvio mcp enable serena --client opencode
```

---

## 4. Output optimizer plugin

When running tests or builds, repetitive logs can rapidly fill the context window. Kedvio includes a lightweight plugin for OpenCode that collapses consecutive identical lines:

```bash
# Enable the plugin
kedvio optimize enable --client opencode
```

This installs `~/.config/opencode/plugins/kedvio-output-optimizer.js`. When a command spits out 50 identical warnings or progress lines, it folds them into `[repeated 50 times]`, keeping context clean without hiding actual errors.
