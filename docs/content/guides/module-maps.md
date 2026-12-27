---
title: 'Maps'
seoTitle: 'Find the important files in a repository'
description: 'List the files that the rest of a repository depends on most, within a size you set.'
slug: 'guides/module-maps'
---

A map is for the moment when you, or your agent, open a repository and don't know where to start. It works out which files import which, and lists the ones everything else depends on.

```sh
kedvio map .
```

These are the first lines for Kedvio 0.5.5's own source:

```text
Approximate module map: 12 shown, 329 omitted (341 total).
"src/core/error.rs" rank=0.084596
  pub enum KedvioError
"src/core/paths.rs" rank=0.053921
  pub struct KedvioPaths
```

The error type and the folder layout come out on top because so many files import them. `rank` is only useful for comparing files in the same map: the higher it is, the more the code depends on that file. The first line says how many files didn't fit. The default size is an estimated 500 tokens, and `--max-tokens 1000` makes room for more.

## Start from a file you know

Usually you already know one file that matters. Put it first with `--focus`, and Kedvio lists it, then the files it imports and the files that import it:

```sh
kedvio map . --focus src/state/receipt.rs --max-tokens 1000
```

Repeat `--focus` for more files. Give paths relative to the folder you're mapping.

To map only part of a repository, name the folder: `kedvio map src`.

## What it misses

Kedvio follows only the imports it can match to exactly one file. Path aliases from `tsconfig.json`, dynamic imports and generated code are left out, so a file with a low rank can still be important.

[How maps rank files](../reference/map-rules.md) lists what is followed in each language, which files are read, and the JSON format.
