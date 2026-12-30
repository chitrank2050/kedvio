# Architecture

This page is for contributors. It explains how Kedvio is put together and why. For how to use it, see the [guides](README.md#what-else-it-does).

## Principles

1. **Kedvio doesn't stay running.** Each command does its work and exits. Agents start MCP servers themselves, and hooks run only when an agent calls them. There is no proxy between an agent and its provider.
2. **Versions are fixed.** Every tool and runtime has an exact version in the catalog.
3. **Your changes win.** Kedvio records what it wrote. If you changed it since, Kedvio leaves it alone.
4. **Hooks fail open.** If a hook can't do its job, the agent gets the original result.
5. **Recording is optional and holds no content.** Setup turns nothing on, except that the `focused` preset enables recording.

## How the parts connect

```text
You, or the Mac app
  └── kedvio setup / manage ── writes settings, installs tools, exits

Claude Code, Codex, OpenCode
  ├── Context7          MCP server, on Kedvio's Node
  ├── Serena            MCP server, on Kedvio's Python
  ├── Codebase Memory   MCP server, with its own background process
  ├── MarkItDown        Claude Code hook; instructions elsewhere
  ├── RTK               Claude Code hook; instructions elsewhere; OpenCode plugin
  ├── Ponytail          the agent's own plugin system
  └── kedvio serve      optional read-only MCP server for folders you allow
```

## Modules

Kedvio is one crate and one binary.

| Path                | Responsibility                                                                  |
| :------------------ | :------------------------------------------------------------------------------ |
| `src/cli.rs`        | Arguments and dispatch                                                          |
| `src/commands/`     | One module per command, including `map`, `pack`, `outline`, `learn` and `serve` |
| `src/management/`   | `inspect` and the plan, review and apply interface the Mac app uses             |
| `src/catalog/`      | Reads `assets/catalog.toml`, which is built into the binary                     |
| `src/integrations/` | How each tool is installed and connected                                        |
| `src/clients/`      | Adapters that read and write each agent's files                                 |
| `src/config/`       | JSON and TOML edits that keep comments and layout, and atomic writes            |
| `src/runtime/`      | Kedvio's own Python and Node                                                    |
| `src/download/`     | Downloads, checksums and archive extraction                                     |
| `src/state/`        | Installed versions, receipts, backups, the lock and saved outputs               |
| `src/health/`       | `doctor` and `repair`                                                           |
| `src/optimizer.rs`  | Folding repeated lines; `optimizer/toon.rs` handles JSON tables                 |
| `src/metrics.rs`    | The local record of sizes; `metrics/` holds MCP calls and transcript counts     |
| `src/dashboard/`    | The terminal dashboard                                                          |
| `src/core/`         | Errors, paths and process control                                               |

Outlines and maps come from a line scanner, not a language parser. `map` ranks files by imports, not by function calls.

## Installing a tool

Each version goes into `tools/<tool>/versions/<version>/`, and a `current` symlink points at the one in use. Agent settings always name `current`, so an update or rollback doesn't have to edit them.

1. Download into a staging folder and check the SHA-256. Python and Node packages are installed from hashed lock files in `assets/locks` instead.
2. Move it into its version folder and switch `current`. Python tools are installed in that folder directly.
3. Run a smoke test. Some have a 60-second limit, because macOS can take that long to scan a new program.
4. Back up and edit the settings of the agents you chose, then read them back to check.
5. Save a receipt with the exact content that was written.

MarkItDown and Serena each get their own Python environment, because their dependencies conflict.

## Receipts

A receipt is how Kedvio tells its own settings from yours. `repair`, `update` and `uninstall` compare the live setting with the receipt before touching it. `doctor` sorts what it finds into:

| Kind               | Meaning                                                       | Does `repair` change it? |
| :----------------- | :------------------------------------------------------------ | :----------------------- |
| `healthy`          | Matches                                                       | No                       |
| `missing`          | A file or setting is gone                                     | Usually                  |
| `version_mismatch` | An update didn't finish, or Ponytail's source isn't on record | No                       |
| `config_drift`     | The setting differs, and you didn't change it                 | Usually                  |
| `user_modified`    | You changed the setting                                       | No                       |
| `unverified`       | Kedvio couldn't confirm that it works                         | No                       |

## Reviewed changes

The Mac app never edits agent settings. For most changes it asks `kedvio manage plan` for a plan, shows it, and applies it by ID. Where there is no plan action, such as turning an MCP server on or off, it shows the ordinary command and runs it when you confirm. A plan expires after 15 minutes, and is refused if the files changed since. The [interface reference](docs/development/management-interface.md) has the contract; change it there and in the app together.

## Agent settings

| Agent       | MCP servers                               | Instructions                   | Other files                              |
| :---------- | :---------------------------------------- | :----------------------------- | :--------------------------------------- |
| Claude Code | `~/.claude.json`, `mcpServers`            | `~/.claude/CLAUDE.md`          | Hooks in `~/.claude/settings.json`       |
| Codex       | `~/.codex/config.toml`, `mcp_servers`     | `~/.codex/AGENTS.md`, `RTK.md` | Recording hook in `~/.codex/hooks.json`  |
| OpenCode    | `~/.config/opencode/opencode.json`, `mcp` | `~/.config/opencode/AGENTS.md` | Plugins in `~/.config/opencode/plugins/` |

`src/clients/editors.rs` adds the editors that can use `kedvio serve`. The [editor page](docs/content/agents/editors.md) lists them.

## Shortened output

For Claude Code and OpenCode, the optimizer folds identical lines and rewrites flat JSON tables. It saves the original first, and passes the result through unchanged if that fails. It skips output over 256 KiB. For Codex it only adds instructions.

## Records

`metrics.jsonl` holds sizes and names, never content. Hooks write to it in the background, and a failed write never holds up an agent. Token figures are estimated when a report is made, as bytes divided by four, and must be labelled as estimates. Counts reported by the provider come only from transcripts, and are kept apart from Kedvio's own records.

A newer file format is migrated on a copy. A file from a newer Kedvio is never overwritten.

## Files on disk

[Files and folders](docs/content/reference/files-and-folders.md) lists everything Kedvio stores. [SECURITY.md](SECURITY.md) covers downloads, archives and secrets.
