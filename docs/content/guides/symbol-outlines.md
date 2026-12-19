---
title: "Lexical Symbol Outlines (`kedvio outline`)"
description: "Lexical Symbol Outlines (`kedvio outline`) usage, behavior and limits for the Kedvio CLI."
slug: "guides/symbol-outlines"
---

`kedvio outline` generates concise symbol maps of source files using declaration prefixes and brace/indentation tracking. It enables AI coding agents to inspect function signatures, classes, structs, and approximate line spans without consuming hundreds of lines of context.

---

## Why File Outlines Matter

When an agent needs to locate an error or understand a method signature in a 600-line file, reading the entire file may include much more context than the task needs.

With `kedvio outline`:

- The agent reads a shorter structural outline; the reduction depends on the file and required follow-up reads.
- The agent uses the emitted line ranges (`L042-L068`) to request surgical line slices (e.g. `read_lines(start=42, end=68)`).

---

## Usage Examples

### 1. Basic Symbol Outline

```bash
kedvio outline src/service.rs
```

Example output:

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

### 2. Extract Types Only

Filter out function bodies and implementation details to inspect only data contracts, interfaces, and structs:

```bash
kedvio outline --types-only src/api.ts
```

### 3. Machine-Readable JSON for Subagents

```bash
kedvio outline --json src/worker.py
```

---

## Supported Languages

- **Rust** (`.rs`)
- **TypeScript & JavaScript** (`.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`)
- **Python** (`.py`)
- **Swift** (`.swift`)

This scanner does not use a language grammar or resolve cross-file calls. Braces in strings/comments and complex syntax can affect spans. Verify source slices before relying on a reported range.
