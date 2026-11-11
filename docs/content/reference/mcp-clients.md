# Connect the scoped server to a client

Scoped MCP setup is explicit and independent of ordinary tool installation. Use an installed Kedvio binary in a durable location: the client stores its absolute executable path, so a development `target/debug` binary or a temporary install will stop working when removed.

```sh
kedvio mcp connect --client vscode --root /absolute/project
kedvio mcp check kedvio --client vscode
kedvio mcp list --json
kedvio mcp disconnect --client vscode
```

Repeat `--root` for up to eight approved directories. Roots are bound in argument order; no current-directory or editor-root grant is inferred. Setup performs a local initialize/tools-list/EOF check before changing configuration. It grants no historical artifacts and never enables transcript ingestion or metrics. Exact artifact expansion remains an independently granted manual server-launch option.

## Release qualification scope

v0.4.0 native IDE acceptance is limited to **VS Code and Antigravity**. Antigravity IDE 2.5.5 has an explicit `--client antigravity` adapter at `~/.gemini/config/mcp_config.json`, using `mcpServers`, verified against the [official configuration guide](https://antigravity.google/docs/mcp). Automated configuration/protocol tests and signed-in isolated native acceptance pass within the [recorded scope](../../../tools/mcp-client-acceptance/antigravity-result.json). Legacy `~/.gemini/antigravity/` configuration is not migrated or adopted. Cursor, Devin, legacy Windsurf and Claude Desktop native acceptance is [deferred](../../../ROADMAP.md#deferred-native-ide-acceptance-after-v040) and does not block v0.4.0. Their existing adapters retain automated configuration/protocol coverage, without a native compatibility claim. Existing CLI-client behavior is unchanged.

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

`mcp list` labels an unchanged owned entry **configured**, an altered/unowned entry **external_or_customized**, and a malformed document **invalid_config**. These labels do not imply that a running editor has loaded or trusted the server.

Reload the client, approve the server/workspace through its normal UI, discover tools and invoke one on synthetic data to establish actual-client compatibility. Setup does not edit trust stores or bypass approvals. The server accepts both FIFO pipes and Unix stream socket-pair stdio used by native clients. The VS Code and Antigravity release targets require pinned-version reload, permission, invocation, cancellation/recovery and lifecycle acceptance; local configuration/protocol tests alone do not close that gate.

## Repeat local acceptance

Install to a fresh isolated prefix, then run:

```sh
python3 tools/mcp-client-acceptance/run.py --install-prefix /path/to/fresh/prefix \
  --report /private/tmp/kedvio-client-acceptance.json
```

The script uses synthetic homes and explicit roots, checks nine configuration round trips and the local handshake, and runs installed Claude Code/OpenCode health checks plus Codex configuration discovery when available. It preserves real client configuration and records binary/install provenance. See the [current nine-target matrix](../../../tools/mcp-client-acceptance/ide-matrix.json) and [historical report](../../../tools/mcp-client-acceptance/result.json) for exact provenance and pending interactive gates. Python 3.11+ is needed only for this development acceptance script.

## Native editor evidence

The [VS Code acceptance record](../../../tools/mcp-client-acceptance/vscode-result.json) covers version 1.138.0 using a fresh isolated install and separate user-data, extensions, home and synthetic workspace. Workspace trust was approved through the native UI. A disposable extension invoked the three discovered tools through the global `vscode.lm.invokeTool` API without a provider request. Original nested JSON survived packing. Closing the owned editor stopped its server; restart reconnected. Managed disconnect followed by reload removed the server from the native list.

The follow-up fresh-install run also exercised native per-tool confirmation dialogs. Parent-path and symlink access were denied, a one-token budget was rejected, and a synthetic credential was redacted. A process observer triggered cancellation only after a real worker appeared; that worker exited, the server stayed alive, and a subsequent outline succeeded. The follow-up exposed a native confirmation outside the browser snapshot, so the earlier timeout was insufficient evidence of a server failure. Operators must inspect native prompts as well as the editor workbench. This establishes the global tool API and its confirmations; model-driven chat remains unverified. The isolated editor reported an unavailable OS keyring; no encryption setting was changed. Cursor, Devin, legacy Windsurf and Claude Desktop native checks are deferred. Antigravity has a separate signed-in native acceptance record below. The [final-candidate VS Code 1.144.0 follow-up](../../../tools/mcp-client-acceptance/vscode-candidate-result.json) passed the native API route after a macOS new-instance launch resolved the test startup stall. It repeated confirmations, data/redaction/rejection checks, active-worker cancellation/recovery and removal/shutdown without a provider request. Earlier records retain their original provenance. Official release-artifact verification remains open.

## Consolidated IDE acceptance

The [matrix](../../../tools/mcp-client-acceptance/ide-matrix.json) separates current candidate configuration/protocol checks from historical native evidence and blocked editor gates. Cursor 3.27.22 discovered three Kedvio tools and connected over stdio; its global extension API exposed no Kedvio tools, and model-driven invocation requires login. Devin 3.11.238 exposes an **Open editor** route without login. The retry approved only the synthetic workspace, confirmed its isolated runtime home and found no Kedvio tools in the global extension registry; the native Devin Local panel still requires sign-in. Legacy Windsurf is not installed. Claude Desktop requires a separate macOS user or VM for strict isolation: its profile flag does not isolate every OS home, log and Keychain surface. None of these gates is marked passed by a successful local handshake.

Use the shared helper for a freshly installed candidate and one selected editor (`vscode` or `antigravity`; deferred clients remain available for later tests):

```sh
python3 tools/mcp-client-acceptance/ide.py prepare --client vscode --install-prefix /path/to/fresh/prefix
python3 tools/mcp-client-acceptance/ide.py launch --case /private/tmp/kedvio-ide-EXAMPLE
python3 tools/mcp-client-acceptance/ide.py collect --case /private/tmp/kedvio-ide-EXAMPLE
python3 tools/mcp-client-acceptance/ide.py stop --case /private/tmp/kedvio-ide-EXAMPLE
python3 -m unittest discover -s tools/mcp-client-acceptance -p 'test_*.py'
```

Use the case path printed by `prepare`. Launch preserves normal profiles, strips inherited provider credentials, uses separate home/data/extensions directories and a short profile alias for Unix sockets. In the editor, review workspace/server trust through its normal UI, start the server if needed, then run **Kedvio Acceptance: Run Checks**. Inspect native confirmation dialogs as well as the workbench. The disposable probe uses the editor's own extension runtime; no Node project dependencies are added. Do not bypass login, import private settings or weaken encryption to complete a test.

`collect` accepts only a complete current-nonce probe with the expected synthetic home, original data/source, redaction and explicit normally returned rejection results. Missing API tools, exceptions and timeouts remain failed or blocked probes. It certifies the global API route only; native UI, model-driven chat, cancellation and release-artifact checks require their own evidence. `stop` removes only the receipt-owned entry and requests termination only when the recorded start time and full launch command still match; it does not guarantee that every descendant has exited. Cases can be relaunched after their recorded PID exits; each launch rotates the nonce and removes stale probe results.

## Antigravity native acceptance

The [Antigravity IDE 2.5.5 record](../../../tools/mcp-client-acceptance/antigravity-result.json) covers the final fresh candidate after operator sign-in to its isolated profile. Normal reload discovered all three tools. Native agent calls, each approved through the one-time permission UI, preserved nested JSON and redacted the synthetic credential; parent/symlink access and an undersized budget were rejected. Explicit user approval allowed model requests on synthetic fixtures only.

An identity-checked observer briefly paused a real worker for deterministic native cancellation, then the normal Cancel control reaped it while the server stayed alive. A subsequent outline succeeded. Managed removal cleared the native list; final owned-editor shutdown left no synthetic servers. Reload alone had retained an older client session until editor exit. The global extension registry exposed no tools even after sign-in, so `ide.py collect` does not certify this native-agent route. No private transcripts, account details or authenticated logs are included in the acceptance record.

The successful VS Code run used macOS `open -n` with a synthetic home, short user-data alias, separate extensions and disposable probe after direct executable launches stalled. Repeat that route with `ide.py launch --case <case> --launch-method macos-new-instance`; direct launch remains the default. Both routes record the exact PID/command/start time, and the native route rejects ambiguous matches. The native opener retains a small credential-free OS environment, while explicit `--env` arguments isolate the editor. Neither a launched PID nor a listening debug port certifies a ready workbench: subsequent startup attempts also stalled with the earlier manual route. Treat those attempts as inconclusive, never as passed native tool tests.
