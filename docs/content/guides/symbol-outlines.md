---
title: 'Outlines'
seoTitle: 'List what a source file declares'
description: 'List the types and functions in a file with line numbers, so an agent reads only the lines it needs.'
slug: 'guides/symbol-outlines'
---

An agent can read an outline first, then only the lines it needs. How much reading that saves depends on the file and the task.

## Outline a file

```sh
kedvio outline src/state/receipt.rs --types-only
```

This was the result for a file in Kedvio's own repository in December 2026:

```text
Outline for src/state/receipt.rs (183 lines, 6.7 KB, Rust):

  /// Configuration change kedvio applied to a single client.
  L013-L020: pub struct ClientChange
  /// Ledger entry recording one tool install and every config change it made.
  L024-L042: pub struct Receipt
```

An agent that needs `Receipt` can now read lines 24 to 42 instead of all 183.

## Choose what it lists

| Command                              | What you get                                       |
| :----------------------------------- | :------------------------------------------------- |
| `kedvio outline <file>`              | Imports, constants, types and functions            |
| `kedvio outline <file> --types-only` | Only types                                         |
| `kedvio outline <file> --json`       | The same symbols as JSON, with start and end lines |

## Supported languages

| Language                  | File endings                                 |
| :------------------------ | :------------------------------------------- |
| Rust                      | `.rs`                                        |
| TypeScript and JavaScript | `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs` |
| Python                    | `.py`                                        |
| Swift                     | `.swift`                                     |

> [!NOTE]
> The scanner reads text. It doesn't use a language grammar or follow calls between files. Braces in strings or comments, and complex syntax, can make a line range wrong, so check the source before relying on one.
