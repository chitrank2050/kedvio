---
title: 'Files and folders'
seoTitle: 'Where Kedvio keeps its files'
description: 'What Kedvio keeps in its own folder, and how to move it.'
slug: 'reference/directory-structure'
---

Kedvio keeps everything it stores in one folder, readable only by you. Set `KEDVIO_ROOT` to the full path of another folder to use that instead. Optional features create their files only when used.

```text
~/Library/Application Support/Kedvio/
├── runtimes/             # Kedvio's own Python and Node
│   ├── python/           # Python 3.12
│   └── node/             # Node.js 22
│
├── tools/               # Installed tools
│   ├── rtk/              # RTK
│   ├── serena/           # Serena and its Python environment
│   ├── context7/         # Context7's Node package
│   ├── codebase-memory/  # Codebase Memory
│   └── markitdown/       # MarkItDown and its Python environment
│
├── receipts/            # What Kedvio installed and wrote to agent settings, and copies of those settings from before
│   └── <tool>-<version>.json  # Version punctuation is normalized, e.g. ponytail-1_0_0.json
│
├── management/          # Changes made through the Mac app
│   ├── backups/          # Copies of files from before a change, also from `optimize`; can contain keys
│   ├── plans/, operations/, releases/, cancellations/, learning/  # Plans and their results
│   ├── installations/    # The transcript folder's path, if you allowed it in the app
│   └── key               # Signs these files, so a changed one is refused
│
├── backups/             # Older install records, and tools and saved outputs removed in the Mac app
├── bin/                 # A copy of `kedvio`, if the Mac app installed one here
├── staging/             # Downloads being checked and installed
├── cache/               # Converted documents and Codebase Memory indexes
├── artifacts/           # Original outputs saved by the optimizer; can contain anything a command printed
├── logs/                # Logs
│
├── state.json           # Installed versions
├── lock                 # Stops two commands changing things at once
├── metrics.jsonl        # Recorded sizes, if recording is on
├── metrics.lock         # Lock for the record above
├── metrics.enabled      # Present while recording is on
├── metrics.corrupt.*    # Original of a damaged record, kept before a repair
├── rtk-sandbox-totals.json # RTK totals from sandboxed Codex sessions
├── transcripts/         # Codex transcript counts, if you turned them on
├── transcripts-claude/  # Claude Code transcript counts, if you turned them on
├── credentials/         # Your Context7 API key, if you added one
├── artifacts.limits.json # Your limits for saved outputs, when changed
├── artifacts.pruned     # Time of the last automatic clean-up
└── optimizer.enabled    # Present while output optimization is on
```

The cache doesn't expire by itself. Agent settings and plugins stay in each agent's own folders; the [agent pages](../clients/claude-code.md) list them.
