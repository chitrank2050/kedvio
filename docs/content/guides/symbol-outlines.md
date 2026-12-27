---
title: 'Outlines'
seoTitle: 'List what a source file declares'
description: 'See the types and functions in a file with their line numbers, and read only the part you need.'
slug: 'guides/symbol-outlines'
---

An outline lists what a file declares, with line numbers, so an agent can open only the part it needs.

```sh
kedvio outline src/state/receipt.rs
```

These are some of the lines it prints for a file in Kedvio 0.5.5:

```text
Outline for src/state/receipt.rs (183 lines, 6.7 KB, Rust):

  /// Ledger entry recording one tool install and every config change it made.
  L024-L042: pub struct Receipt
  L044-L148: impl Receipt
  /// Serializes the receipt to a path under the receipts directory.
  L046-L065: pub fn save(&self, receipts_dir: &Path) -> Result<PathBuf, std::io::Error>
```

`--types-only` leaves out imports, constants and functions. `--json` prints the list for a script, with start and end lines.

It works on Rust (`.rs`), TypeScript and JavaScript (`.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`), Python (`.py`) and Swift (`.swift`).

## When it's wrong

Kedvio scans the text and doesn't run a compiler, which is why it's instant and needs no setup. The price is that a brace in an odd place, or unusual syntax, can throw a line range off. If a range looks wrong, open the file.

For questions an outline can't answer, such as "who calls this function?", use [Serena](../addons/serena.md).

To have your agent ask for outlines by itself, see [Let your agent use it](../getting-started/using-with-your-agent.md).
