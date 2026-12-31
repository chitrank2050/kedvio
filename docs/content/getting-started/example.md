---
title: 'A worked example'
seoTitle: 'How Kedvio works, in one real example'
description: 'One question, and how much an agent reads to answer it each way.'
slug: 'getting-started/example'
---

Kedvio records what it adds to each agent's settings, so that it can remove it later. Suppose you ask your agent how it forgets one agent's record. The answer is a single function in a repository of 347 source files.

The output is from [the source of Kedvio 0.5.8](https://github.com/chitrank2050/kedvio/tree/v0.5.8). You can follow along in a copy of it, or use the same three steps on your own code.

## 1. Find the file

An agent that has never seen the repository can start with a [map](../guides/maps.mdx). It lists the files that the rest of the code depends on most:

```text
kedvio map .
```

```text
Approximate module map: 12 shown, 335 omitted (347 total).
"src/core/error.rs" rank=0.084129
  pub enum KedvioError
"src/core/paths.rs" rank=0.054017
  pub struct KedvioPaths
…
```

Further down the list is `src/state/receipt.rs`, with a type named `Receipt`. That looks like the record. The whole map is about 500 tokens.

If you or the agent already know the file, skip this step.

## 2. Find the lines

The [outline](../guides/outlines.mdx) of that file lists each function with its line numbers:

```text
kedvio outline src/state/receipt.rs
```

```text
Outline for src/state/receipt.rs (183 lines, 6.7 KB, Rust):
  …
  /// Whether this receipt records a change to `client`.
  L112-L116: pub(crate) fn has_client(&self, client: &str) -> bool
  /// Drops `client` from every version's receipt of `tool` …
  L120-L138: pub(crate) fn forget_client( …
```

`forget_client` is the one, on lines 120 to 138.

## 3. Read only those

The agent opens 19 lines with its own file reader. In the terminal, that would be:

```sh
sed -n 120,138p src/state/receipt.rs
```

## What it read

| What the agent reads     | Estimated tokens |
| :----------------------- | ---------------: |
| The whole file           |            1,725 |
| The outline              |              590 |
| The outline and 19 lines |              775 |

That is less than half, for one question about one file. If the next question is about another function in the same file, the outline is already there.

With the map, the total is about 1,275 tokens, so for a single short file a map saves little. It is worth its size when the agent would otherwise open several files to find the right one.

Tokens are estimated at four bytes each. [What the numbers mean](../concepts/measurements.md) explains why your bill may not shrink by as much.

## Other files

How much an outline leaves out depends on how the file is written. These are from the same repository:

| File                      | Lines | Outline, compared with the file |
| :------------------------ | ----: | ------------------------------: |
| `src/health/doctor.rs`    |   865 |                              7% |
| `src/commands/savings.rs` | 1,173 |                             12% |
| `src/metrics.rs`          | 1,157 |                             23% |
| `src/state/receipt.rs`    |   183 |                             34% |

A few long functions make a short outline. Many small ones with long comments make a longer one.

## When it doesn't help

- The agent needs the whole file anyway, to rewrite it for example. Then the outline is extra.
- The file is short. Below about 150 lines, reading it is simpler.
- The agent would have found the lines with a text search. Agents are good at that when they know the name to look for.

## Try it with yours

[Get started](quickstart.mdx) sets this up, so that your agent takes these steps itself.
