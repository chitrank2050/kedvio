---
title: "Codebase Memory integration"
description: "Explicit installation, detached daemon behavior and limits of Codebase Memory."
slug: "addons/codebase-memory"
---

Codebase Memory (`codebase-memory-mcp`) provides indexed symbol and relationship queries. Kedvio pins version 0.10.8. It is a separately selected integration, not part of Kedvio core or the recommended bundle.

## Runtime boundary

This version starts its own detached local daemon. Kedvio discloses that behavior before applying setup. The integration is an owner-approved exception to Kedvio's zero-daemon core; it does not turn Kedvio itself into a service or proxy. No free/sign-in runtime split is assumed.

The upstream tool owns its indexes, session coordination, daemon resources and state. These are separate from Kedvio's opt-in aggregate metrics. Registration and successful startup do not establish answer quality, prompt-token reductions or provider savings.

## Install explicitly

```bash
kedvio setup --tools codebase-memory --client codex --dry-run --json
kedvio setup --tools codebase-memory --client codex --yes
kedvio mcp list
```

Kedvio installs the pinned Apple Silicon binary with its catalogue checksum and registers it through the selected client adapter. Replace `codex` with `claude` or `opencode` for another supported client. Existing unrelated configuration is preserved.

## If it stops connecting

If the server says its helper "could not start within 30000 ms", run `kedvio doctor`. A helper
that crashed can leave a socket behind that blocks every later start. Doctor reports it, and
`kedvio repair --tool codebase-memory` removes that socket and nothing else in the helper's
folder. Your indexes are kept.

## Disable or re-enable registration

```bash
kedvio mcp disable codebase-memory --client codex
kedvio mcp enable codebase-memory --client codex
```

These commands toggle an existing client registration; they do not install a missing tool. Disabling registration does not promise deletion of upstream indexes or immediate shutdown of an already-running daemon. Do not remove another session's daemon or state as part of ordinary Kedvio cleanup.

For context workflows without this integration, use Kedvio's native `outline`, `map` and `pack` commands. See [process architecture](../concepts/zero-daemon-architecture.md) and [storage and privacy](../concepts/storage-and-privacy.md).
