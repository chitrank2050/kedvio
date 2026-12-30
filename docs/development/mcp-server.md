# MCP server contract

The protocol, limits and ownership rules behind `kedvio serve` and `kedvio mcp connect`. The user pages are [MCP server](../content/agents/mcp-server.md) and [Editors](../content/agents/editors.md).

`kedvio serve --mcp --root /absolute/workspace` exposes read-only context tools on Unix. The client must launch it with stdin/stdout FIFO pipes or Unix stream socket pairs; terminals and regular-file streams are rejected. It installs no daemon or network listener. The attached session and its short-lived tool worker consume memory while active.

Only explicitly supplied roots are accessible (up to eight). Client root notifications cannot widen access. Repeat `--root` to grant another directory; tool arguments select its zero-based `root` index, defaulting to zero. Relative paths cannot escape a grant. Symlinks, hardlinked regular files, special files and the managed artifact cache are excluded, including an existing cache renamed during the session.

| Tool             | Arguments                                                                   | Result                                                                                 |
| ---------------- | --------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `kedvio_outline` | required `path`; optional `root`                                            | Redacted lexical declarations, not AST parsing                                         |
| `kedvio_pack`    | optional `root`, `path`, `max_tokens`, `format` (`xml`, `markdown`, `json`) | Original-format data and progressively compacted source                                |
| `kedvio_map`     | optional `root`, `path`, `max_tokens`                                       | Conservative import dependencies and file PageRank, not compiler-resolved symbol calls |
| `kedvio_expand`  | required `artifact_id`                                                      | Redacted content of an independently granted exact artifact                            |

Expansion is absent unless startup includes `--artifact-id <64-lowercase-hex-id>`, repeatable up to 64 times. Workspace grants never authorize historical artifacts. Expansion verifies ownership, private regular-file permissions and the SHA-256 content identity. It provides no listing or prefix resolution.

## Limits and errors

The supported protocol version is **2025-11-25**. Requests use newline-delimited JSON-RPC. Input frames are limited to 64 KiB and complete encoded responses to 2 MiB. Up to eight requests may be admitted; only one tool worker runs, without a work queue. Busy calls return a tool error. Unknown methods and malformed requests receive protocol errors; notifications receive no response.

A pack may traverse 4,096 entries and read 256 files, 256 KiB per file and 4 MiB in total. A map returns only names and imports, so it may traverse 20,000 entries and read 2,048 source files and 16 MiB in total; it leaves out source files over 1 MiB, as `kedvio map` does. Both stop at depth 32, and totals include ignore files and the `.git` files read to recognise linked worktrees. Each ignore file is limited to 16 KiB. Local `.gitignore`, `.ignore` and `.kedvioignore` apply, with Kedvio rules strongest; parent/global ignores and `.git/info/exclude` do not. Conventional build/dependency and binary exclusions apply. [Linked worktrees](../content/reference/pack-rules.md#included-files) below the selected path are skipped; submodules are not. Exhausting any other bound returns an error that asks for a narrower path, rather than a successful partial bundle.

Initialization has a five-second deadline, writes one second, tools ten seconds and worker reaping one second. Cancellation kills and reaps the active worker. EOF, signals, broken pipes and blocked output terminate the session within bounded cleanup. A dropped peer cannot leave a detached tool worker.

Token budgets are estimates over serialized output, not tokenizer guarantees, and cannot exceed 16,000. An unsatisfied budget fails closed. Source is redacted before outlines and maps; supported credential checks also apply to returned logical content. This targeted filter does not guarantee removal of every possible secret. No model-controlled output paths or redaction-disable flags are available.

## Privacy

When recording is on (`kedvio metrics enable`), each outline adds its two sizes, a time and the client name to the existing ledger. The answer does not wait for that, and an answer the client never reads still counts. Without that consent the server creates no metrics state. It does not ingest transcripts, invoke a shell, fetch network content or modify client configuration. Optional verbose diagnostics contain worker PIDs only; SDK tracing is disabled to avoid logging request content.

## Preservation and recovery

Setup and removal use `ClientAdapter` with bounded JSONC/TOML format-preserving helpers, backup files, exclusive Kedvio locks, verification and receipts. The scoped flow has separate complete-entry receipts under the existing Kedvio receipt directory. It preserves unrelated settings and comments, rejects duplicate JSON keys or malformed server containers, and refuses to overwrite, remove or execute an external/customized entry. Receipt loss also removes Kedvio's authority: there is no automatic adoption or force flag.

Repeated identical setup leaves the document unchanged. `kedvio uninstall` disconnects unchanged entries itself. It keeps and names one you edited or whose record is damaged; if a client's configuration can't be read, it reports that and keeps the receipt so you can try again. Disconnect removes only the unchanged owned entry and retains unrelated settings; empty containers/formatting may remain. Backups contain the prior configuration and may include other servers' credentials, so retain them privately. Ordinary catalog setup/receipts are unchanged. Scoped removal uses `mcp disconnect`, rather than the catalog's `enable`/`disable` or release-tool rollback commands.

Kedvio checks for document changes before write and verifies after write with one retry; it serializes scoped writers for the same client. Ordinary catalog operations and editors do not share this scoped lock, so this is not a filesystem compare-and-swap guarantee against arbitrary simultaneous editor writes. If a receipt commit fails, recovery restores only an unchanged Kedvio-written document, preserving intervening user edits. Process/power failure between config and receipt writes may leave an entry classified as external; backups are retained, and automatic adoption is intentionally refused.

## What a successful check establishes

`mcp check kedvio` requires a matching complete-entry receipt before launching the command. It checks protocol **2025-11-25**, the Kedvio server identity, the three default tools and successful EOF shutdown within bounded time/output. It performs no source-file tool call. `--online` is unsupported for this local check.

`mcp list` labels an unchanged owned entry **configured**, an altered/unowned entry **external_or_customized**, and a malformed document **invalid_config**. An empty or blank config file holds no servers, the same as a missing one. These labels do not imply that a running editor has loaded or trusted the server.

Reload the client, approve the server/workspace through its normal UI, discover tools and invoke one on synthetic data to establish actual-client compatibility. Setup does not edit trust stores or bypass approvals. The server accepts both FIFO pipes and Unix stream socket-pair stdio used by native clients.
