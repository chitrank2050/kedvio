---
title: "Scoped stdio MCP server"
description: "Scoped stdio MCP server usage, behavior and limits for the Kedvio CLI."
slug: "reference/mcp-server"
---

`kedvio serve --mcp --root /absolute/workspace` exposes read-only context tools on Unix. The client must launch it with stdin/stdout FIFO pipes or Unix stream socket pairs; terminals and regular-file streams are rejected. It installs no daemon or network listener. The attached session and its short-lived tool worker consume memory while active.

Only explicitly supplied roots are accessible (up to eight). Client root notifications cannot widen access. Repeat `--root` to grant another directory; tool arguments select its zero-based `root` index, defaulting to zero. Relative paths cannot escape a grant. Symlinks, hardlinked regular files, special files and the managed artifact cache are excluded, including an existing cache renamed during the session.

| Tool             | Arguments                                                                   | Result                                                                                 |
| ---------------- | --------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `kedvio_outline` | required `path`; optional `root`                                            | Redacted lexical declarations, not AST parsing                                         |
| `kedvio_pack`    | optional `root`, `path`, `max_tokens`, `format` (`xml`, `markdown`, `json`) | Original-format data and progressively compacted source                                |
| `kedvio_map`     | optional `root`, `path`, `max_tokens`                                       | Conservative import dependencies and file PageRank, not compiler-resolved symbol calls |
| `kedvio_expand`  | required `artifact_id`                                                      | Redacted content of an independently granted exact artifact                            |

Expansion is absent unless startup includes `--artifact-id <64-lowercase-hex-id>`, repeatable up to 64 times. Workspace grants never authorize historical artifacts. Expansion verifies ownership, private regular-file permissions and the SHA-256 content identity. It provides no listing or prefix resolution.

## Bounds and failure behavior

The supported protocol version is **2025-11-25**. Requests use newline-delimited JSON-RPC. Input frames are limited to 64 KiB and complete encoded responses to 2 MiB. Up to eight requests may be admitted; only one tool worker runs, without a work queue. Busy calls return a tool error. Unknown methods and malformed requests receive protocol errors; notifications receive no response.

A pack may traverse 4,096 entries and read 256 files, 256 KiB per file and 4 MiB in total. A map returns only names and imports, so it may traverse 20,000 entries and read 2,048 source files and 16 MiB in total; it leaves out source files over 1 MiB, as `kedvio map` does. Both stop at depth 32, and totals include ignore files and the `.git` files read to recognise linked worktrees. Each ignore file is limited to 16 KiB. Local `.gitignore`, `.ignore` and `.kedvioignore` apply, with Kedvio rules strongest; parent/global ignores and `.git/info/exclude` do not. Conventional build/dependency and binary exclusions apply. [Linked worktrees](../guides/workspace-packing.md#discovery-and-preservation) below the selected path are skipped; submodules are not. Exhausting any other bound returns an error that asks for a narrower path, rather than a successful partial bundle.

Initialization has a five-second deadline, writes one second, tools ten seconds and worker reaping one second. Cancellation kills and reaps the active worker. EOF, signals, broken pipes and blocked output terminate the session within bounded cleanup. A dropped peer cannot leave a detached tool worker.

Token budgets are estimates over serialized output, not tokenizer guarantees, and cannot exceed 16,000. An unsatisfied budget fails closed. Source is redacted before outlines and maps; supported credential checks also apply to returned logical content. This targeted filter does not guarantee removal of every possible secret. No model-controlled output paths or redaction-disable flags are available.

## Client setup

Use [explicit client onboarding](mcp-clients.md) to store the absolute installed executable and approved roots through the client adapters. Setup verifies the local command; editor reload, permissions and real tool invocation are separate acceptance gates.

## Privacy and acceptance

The server does not ingest transcripts, create metrics state, invoke a shell, fetch network content or modify client configuration. Optional verbose diagnostics contain worker PIDs only; SDK tracing is disabled to avoid logging request content.

The process suite is `cargo test --test mcp_stdio_test`. Repeat the isolated Mac acceptance against a **fresh install**, preserving existing client settings:

```sh
prefix=$(mktemp -d /private/tmp/kedvio-mcp-install.XXXXXX)
cargo install --path . --locked --root "$prefix"
python3 tools/mcp-acceptance/run.py --install-prefix "$prefix" \
  --stable-kedvio /path/to/verified/stable/kedvio \
  --report /private/tmp/kedvio-mcp-acceptance.json
```

The committed acceptance report records binary provenance, synthetic requests, stable-command comparisons, initialization timings and sampled memory. Worker-start RSS is not peak memory. These generic stdio checks do not certify Cursor, Windsurf, VS Code or Claude Desktop integration; client adapters, rollback and versioned editor acceptance remain the next task.
