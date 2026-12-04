---
title: "Connect the scoped server to a client"
description: "Connect the scoped server to a client usage, behavior and limits for the Kedvio CLI."
slug: "reference/mcp-clients"
---

Scoped MCP setup is explicit and independent of ordinary tool installation. Use an installed Kedvio binary in a durable location: the client stores its absolute executable path, so a development `target/debug` binary or a temporary install will stop working when removed.

```sh
kedvio mcp connect --client vscode --root /absolute/project
kedvio mcp check kedvio --client vscode
kedvio mcp list --json
kedvio mcp disconnect --client vscode
```

Repeat `--root` for up to eight approved directories. Roots are bound in argument order; no current-directory or editor-root grant is inferred. Setup performs a local initialize/tools-list/EOF check before changing configuration. It grants no historical artifacts and never enables transcript ingestion or metrics. Exact artifact expansion remains an independently granted manual server-launch option.

## Qualified client scope

Pinned native checks cover VS Code 1.144.0 and Antigravity IDE 2.5.5 within isolated synthetic-workspace tests. Configuration/protocol coverage for other adapters is not native-client qualification. Custom profiles and broader versions remain unqualified. Reload and verify the installed client before relying on an integration.

## Configuration targets

These are default local configuration locations on macOS. Custom profiles, remote workspaces, Insiders builds, alternate config directories and organization-managed configurations are not auto-detected or rewritten.

| `--client`       | Default path under the user's home                              | Dialect                        |
| ---------------- | --------------------------------------------------------------- | ------------------------------ |
| `antigravity`    | `.gemini/config/mcp_config.json`                                | Current global `mcpServers`    |
| `cursor`         | `.cursor/mcp.json`                                              | `mcpServers`, stdio            |
| `windsurf`       | `.codeium/windsurf/mcp_config.json`                             | Legacy Cascade `mcpServers`    |
| `devin`          | `.config/devin/mcp_config.json`                                 | Current native `mcpServers`    |
| `vscode`         | `Library/Application Support/Code/User/mcp.json`                | `servers`, explicit stdio type |
| `claude-desktop` | `Library/Application Support/Claude/claude_desktop_config.json` | `mcpServers`                   |
| `claude`         | `.claude.json`                                                  | User-level `mcpServers`        |
| `codex`          | `.codex/config.toml`                                            | TOML `mcp_servers`             |
| `opencode`       | `.config/opencode/opencode.json`                                | Local `mcp` entries            |

[Cursor](https://cursor.com/docs/mcp), [VS Code](https://code.visualstudio.com/docs/agents/reference/mcp-configuration) and [Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers) describe distinct configuration and permission flows. Windsurf's [current vendor guide](https://docs.devin.ai/desktop/cascade/mcp) now distinguishes legacy Cascade from Devin Local. The `windsurf` adapter targets the historical Cascade location only; it does not configure Devin Local or certify current rebranded clients. Use the separate `devin` target for the current native `~/.config/devin/mcp_config.json` location. The installed Devin 3.11.238 bundle and [vendor configuration guide](https://docs.devin.ai/cli/extensibility/mcp/configuration) confirm that path. Neither target migrates, adopts or shares receipt authority with the other. These adapters target default home-relative paths; alternate XDG directories are not inferred. Confirm the configuration location in your installed client before using either target.

## Preservation and recovery

Setup and removal use `ClientAdapter` with bounded JSONC/TOML format-preserving helpers, backup files, exclusive Kedvio locks, verification and receipts. The scoped flow has separate complete-entry receipts under the existing Kedvio receipt directory. It preserves unrelated settings and comments, rejects duplicate JSON keys or malformed server containers, and refuses to overwrite, remove or execute an external/customized entry. Receipt loss also removes Kedvio's authority: there is no automatic adoption or force flag.

Repeated identical setup leaves the document unchanged. Disconnect removes only the unchanged owned entry and retains unrelated settings; empty containers/formatting may remain. Backups contain the prior configuration and may include other servers' credentials, so retain them privately. Ordinary catalog setup/receipts are unchanged. Scoped removal uses `mcp disconnect`, rather than the catalog's `enable`/`disable` or release-tool rollback commands.

Kedvio checks for document changes before write and verifies after write with one retry; it serializes scoped writers for the same client. Ordinary catalog operations and editors do not share this scoped lock, so this is not a filesystem compare-and-swap guarantee against arbitrary simultaneous editor writes. If a receipt commit fails, recovery restores only an unchanged Kedvio-written document, preserving intervening user edits. Process/power failure between config and receipt writes may leave an entry classified as external; backups are retained, and automatic adoption is intentionally refused.

## What a successful check establishes

`mcp check kedvio` requires a matching complete-entry receipt before launching the command. It checks protocol **2025-11-25**, the Kedvio server identity, the three default tools and successful EOF shutdown within bounded time/output. It performs no source-file tool call. `--online` is unsupported for this local check.

`mcp list` labels an unchanged owned entry **configured**, an altered/unowned entry **external_or_customized**, and a malformed document **invalid_config**. An empty or blank config file holds no servers, the same as a missing one. These labels do not imply that a running editor has loaded or trusted the server.

Reload the client, approve the server/workspace through its normal UI, discover tools and invoke one on synthetic data to establish actual-client compatibility. Setup does not edit trust stores or bypass approvals. The server accepts both FIFO pipes and Unix stream socket-pair stdio used by native clients. The VS Code and Antigravity release targets require pinned-version reload, permission, invocation, cancellation/recovery and lifecycle acceptance; local configuration/protocol tests alone do not close that gate.
