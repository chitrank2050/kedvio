---
title: 'Outlines'
seoTitle: 'List what a source file declares'
description: 'List the types and functions in a file with line numbers, so an agent reads only the lines it needs.'
slug: 'guides/symbol-outlines'
---

`kedvio outline` lists the types and functions in a source file with their line numbers. An agent can read the outline first, then only the lines it needs. How much reading that saves depends on the file and the task.

## Outline a file

```bash
kedvio outline src/service.rs
```

The output looks like this:

```text
Outline for src/service.rs (120 lines, 3.4 KB, Rust):
  L005-L005: use std::sync::Arc;
  L007-L012: pub struct ServiceConfig
  L014-L028: impl ServiceConfig
  L016-L020:   pub fn new(host: &str, port: u16) -> Self
  L030-L065: pub struct Service
  L067-L120: impl Service
  L070-L095:   pub async fn start(&self) -> Result<(), ServiceError>
```

## Show only types

```bash
kedvio outline --types-only src/api.ts
```

## Get JSON

```bash
kedvio outline --json src/worker.py
```

## Supported languages

- **Rust** (`.rs`)
- **TypeScript & JavaScript** (`.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`)
- **Python** (`.py`)
- **Swift** (`.swift`)

This scanner does not use a language grammar or resolve cross-file calls. Braces in strings/comments and complex syntax can affect spans. Verify source slices before relying on a reported range.
