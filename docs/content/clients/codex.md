---
title: "Codex CLI integration"
description: "Codex CLI integration usage, behavior and limits for the Kedvio CLI."
slug: "clients/codex"
---

Kedvio's implemented Codex optimizer uses managed instructions. It is guidance, not enforced tool-output interception: the agent can still run a direct command.

## Managed configuration

`kedvio setup --client codex` manages supported MCP entries in `~/.codex/config.toml` and instruction blocks in the client home. Format-preserving edits retain unrelated TOML content. `RTK.md` supplies command guidance; the managed block points to its actual installed path.

Preview before setup:

```bash
kedvio plan --client codex
kedvio setup --client codex
```

## Enable guidance

```bash
kedvio optimize enable --client codex
kedvio optimize status
```

Guidance asks the agent to prefix supported verbose commands with RTK, inspect lexical outlines before long source reads, and use available symbol tools for focused discovery. These instructions can reduce context on suitable workloads, but configuration status alone does not prove that the agent followed them.

## Configuration and cache limits

Kedvio does not guarantee a cache-hit rate or globally alphabetize user configuration. `doctor` diagnoses supported integration state; repair is not a provider-cache operation. See [prompt caching](../concepts/prompt-caching.md).

Codex TOML compaction currently leaves normal registrations unchanged. Tool schemas discovered from a running MCP server are outside this configuration-only operation.

```bash
kedvio mcp list
kedvio mcp disable codebase-memory --client codex
kedvio mcp enable codebase-memory --client codex
```

## Reporting and removal

Local aggregate metrics and separately consented transcript ingestion have different scopes. See [transcript reporting](../reference/transcripts.md) for qualified layouts and limits.

`kedvio metrics tool-calls enable --client codex` adds one `PostToolUse` hook for `mcp__*` tools to `~/.codex/hooks.json`, leaving other hooks there untouched. Codex skips a new or changed hook until you approve it, with Review hooks in the Codex app's message box or `/hooks` in the Codex CLI. `kedvio doctor` asks Codex, through `codex app-server`, whether it runs Kedvio's hook, and shows an advisory while it doesn't: not yet approved, changed since approval, or turned off. Kedvio changes nothing for this check; Codex runs briefly to answer, doing its usual start-up work in its own folder, and only when Kedvio's hook is in its hooks file. If `CODEX_HOME` points Codex at another folder, the check is skipped. Codex does not report a call's duration, so those events carry none. This is the only Kedvio feature that writes Codex hooks; tool integrations keep using instructions.

```bash
kedvio optimize disable --client codex
```

Disable removes owned optimizer integration. Edited user content is preserved; inspect reported conflicts before retrying removal.
