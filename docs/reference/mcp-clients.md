# Connect the scoped server to a client

Scoped MCP setup is explicit and independent of ordinary tool installation. Use an installed Kedvio binary in a durable location: the client stores its absolute executable path, so a development `target/debug` binary or a temporary install will stop working when removed.

```sh
kedvio mcp connect --client vscode --root /absolute/project
kedvio mcp check kedvio --client vscode
kedvio mcp list --json
kedvio mcp disconnect --client vscode
```

Repeat `--root` for up to eight approved directories. Roots are bound in argument order; no current-directory or editor-root grant is inferred. Setup performs a local initialize/tools-list/EOF check before changing configuration. It grants no historical artifacts and never enables transcript ingestion or metrics. Exact artifact expansion remains an independently granted manual server-launch option.

## Configuration targets

These are default local configuration locations on macOS. Custom profiles, remote workspaces, Insiders builds, alternate config directories and organization-managed configurations are not auto-detected or rewritten.

| `--client`       | Default path under the user's home                              | Dialect                        |
| ---------------- | --------------------------------------------------------------- | ------------------------------ |
| `cursor`         | `.cursor/mcp.json`                                              | `mcpServers`, stdio            |
| `windsurf`       | `.codeium/windsurf/mcp_config.json`                             | Legacy Cascade `mcpServers`    |
| `vscode`         | `Library/Application Support/Code/User/mcp.json`                | `servers`, explicit stdio type |
| `claude-desktop` | `Library/Application Support/Claude/claude_desktop_config.json` | `mcpServers`                   |
| `claude`         | `.claude.json`                                                  | User-level `mcpServers`        |
| `codex`          | `.codex/config.toml`                                            | TOML `mcp_servers`             |
| `opencode`       | `.config/opencode/opencode.json`                                | Local `mcp` entries            |

[Cursor](https://cursor.com/docs/mcp), [VS Code](https://code.visualstudio.com/docs/agents/reference/mcp-configuration) and [Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers) describe distinct configuration and permission flows. Windsurf's [current vendor guide](https://docs.devin.ai/desktop/cascade/mcp) now distinguishes legacy Cascade from Devin Local. The `windsurf` adapter targets the historical Cascade location only; it does not configure Devin Local or certify current rebranded clients. Confirm the configuration location in your installed client before using that target.

## Preservation and recovery

Setup and removal use `ClientAdapter` with bounded JSONC/TOML format-preserving helpers, backup files, exclusive Kedvio locks, verification and receipts. The scoped flow has separate complete-entry receipts under the existing Kedvio receipt directory. It preserves unrelated settings and comments, rejects duplicate JSON keys or malformed server containers, and refuses to overwrite, remove or execute an external/customized entry. Receipt loss also removes Kedvio's authority: there is no automatic adoption or force flag.

Repeated identical setup leaves the document unchanged. Disconnect removes only the unchanged owned entry and retains unrelated settings; empty containers/formatting may remain. Backups contain the prior configuration and may include other servers' credentials, so retain them privately. Ordinary catalog setup/receipts are unchanged. Scoped removal uses `mcp disconnect`, rather than the catalog's `enable`/`disable` or release-tool rollback commands.

Kedvio checks for document changes before write and verifies after write with one retry; it serializes scoped writers for the same client. Ordinary catalog operations and editors do not share this scoped lock, so this is not a filesystem compare-and-swap guarantee against arbitrary simultaneous editor writes. If a receipt commit fails, recovery restores only an unchanged Kedvio-written document, preserving intervening user edits. Process/power failure between config and receipt writes may leave an entry classified as external; backups are retained, and automatic adoption is intentionally refused.

## What a successful check establishes

`mcp check kedvio` requires a matching complete-entry receipt before launching the command. It checks protocol **2025-11-25**, the Kedvio server identity, the three default tools and successful EOF shutdown within bounded time/output. It performs no source-file tool call. `--online` is unsupported for this local check.

`mcp list` labels an unchanged owned entry **configured**, an altered/unowned entry **external_or_customized**, and a malformed document **invalid_config**. These labels do not imply that a running editor has loaded or trusted the server.

Reload the client, approve the server/workspace through its normal UI, discover tools and invoke one on synthetic data to establish actual-client compatibility. Setup does not edit trust stores or bypass approvals. The server accepts both FIFO pipes and Unix stream socket-pair stdio used by native clients. The four planned editor targets still require pinned-version reload, permission, invocation and lifecycle acceptance; local configuration/protocol tests alone do not close that gate.

## Repeat local acceptance

Install to a fresh isolated prefix, then run:

```sh
python3 tools/mcp-client-acceptance/run.py --install-prefix /path/to/fresh/prefix \
  --report /private/tmp/kedvio-client-acceptance.json
```

The script uses synthetic homes and explicit roots, checks seven configuration round trips and the local handshake, and runs installed Claude Code/OpenCode health checks plus Codex configuration discovery when available. It preserves real client configuration and records binary/install provenance. See the [recorded report](../../tools/mcp-client-acceptance/result.json) for the exact evidence and pending interactive gates. Python 3.11+ is needed only for this development acceptance script.

## Native editor evidence

The [VS Code acceptance record](../../tools/mcp-client-acceptance/vscode-result.json) covers version 1.138.0 using a fresh isolated install and separate user-data, extensions, home and synthetic workspace. Workspace trust was approved through the native UI. A disposable extension invoked the three discovered tools through the global `vscode.lm.invokeTool` API without a provider request. Original nested JSON survived packing. Closing the owned editor stopped its server; restart reconnected. Managed disconnect followed by reload removed the server from the native list.

The follow-up fresh-install run also exercised native per-tool confirmation dialogs. Parent-path and symlink access were denied, a one-token budget was rejected, and a synthetic credential was redacted. A process observer triggered cancellation only after a real worker appeared; that worker exited, the server stayed alive, and a subsequent outline succeeded. The follow-up exposed a native confirmation outside the browser snapshot, so the earlier timeout was insufficient evidence of a server failure. Operators must inspect native prompts as well as the editor workbench. This establishes the global tool API and its confirmations; model-driven chat remains unverified. The isolated editor reported an unavailable OS keyring; no encryption setting was changed. Claude Desktop, Cursor, Windsurf and official release-artifact acceptance remain open. The full editor gate is not complete.
