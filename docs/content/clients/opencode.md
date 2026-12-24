---
title: "OpenCode integration"
description: "OpenCode integration usage, behavior and limits for the Kedvio CLI."
slug: "clients/opencode"
---

Kedvio provides managed tool registrations, outline-first guidance and an opt-in output plugin for OpenCode. The client, model backend and enabled tools determine actual resource use; local inference does not make every tool offline.

## Lexical outlines

```bash
kedvio outline src/service.rs
```

Outlines use declaration and brace/indentation heuristics. Their spans are approximate; they are not AST or compiler-resolved symbol results. Inspect the relevant source slice before acting on a range.

## Configuration compaction

```bash
kedvio mcp compact --client opencode
kedvio mcp uncompact --client opencode
```

Compaction handles explicitly embedded tool metadata in supported JSON/JSONC files. Ordinary dynamic server registrations remain unchanged. It does not rewrite schemas discovered from servers or establish prompt-token savings. Restore requires the owned path/hash receipt and refuses later edits. Recovery files can contain complete configuration; inspect them privately and stop writers before manual cleanup.

## Output plugin

```bash
kedvio optimize enable --client opencode
kedvio optimize status
```

The managed plugin folds consecutive identical lines and uses the pinned core's scalar-table encoder for supported JSON candidates. Unsupported or failed encoding retains the original. Encoding input is capped at 256 KiB, captured output at 512 KiB, with a 250ms helper deadline; these are bounds, not an achieved sub-5ms latency claim.

Stored originals are retrieved with `kedvio expand <id>`. See [output optimization](../guides/token-optimization.md) for qualification and preservation limits.

## Tool control and removal

```bash
kedvio mcp list
kedvio mcp disable serena --client opencode
kedvio mcp enable serena --client opencode
kedvio optimize disable --client opencode
```

Tool profiles and schema sizes depend on the installed versions. Enabling or disabling a registration is not proof of discovery in an already running client session; reload and check the intended client.
