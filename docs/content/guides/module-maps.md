---
title: 'Maps'
seoTitle: 'Find the important files in a repository'
description: 'Rank source files by how many others import them, within a size limit.'
slug: 'guides/module-maps'
---

`kedvio map` lists the files that matter most in a repository, so an agent knows where to start. It works out which files import which, ranks them, prints a short summary and exits. It doesn't run your code or save anything.

## Map a repository

```sh
kedvio map .
```

These were the first lines for Kedvio's own source in December 2026:

```text
Approximate module map: 12 shown, 329 omitted (341 total).
"src/core/error.rs" rank=0.084596
  pub enum KedvioError
"src/core/paths.rs" rank=0.053921
  pub struct KedvioPaths
```

The first line says how many files didn't fit.

| Option                | What it does                                                |
| :-------------------- | :---------------------------------------------------------- |
| A folder, as in `src` | Maps that folder. The default is the current one            |
| `--max-tokens 1000`   | Sets the size limit. The default is an estimated 500 tokens |
| `--focus <file>`      | Puts this file and its neighbours first. You can repeat it  |
| `--json`              | Prints the same selection as JSON                           |

## Start from files you know

```sh
kedvio map . --focus src/main.rs --focus src/core.rs --max-tokens 1000
```

The files you name come first, then the files they import and the files that import them, then everything else. Ranks don't change, only what fits.

A focused map can still leave out a file you need, because an import couldn't be resolved or the limit was reached. Check the list, and use a [pack](workspace-packing.md) for files whose full contents matter.

You can name up to 128 files, relative to the folder you map. A file that is missing, ignored, unsupported or outside that folder stops the command before it prints anything. Focus doesn't limit what is read: the whole folder is still scanned.

## How ranking works

Each eligible Rust, TypeScript, JavaScript, Python or Swift file is one node. A directed edge `A → B` means a recognized static import in A uniquely resolves to workspace file B. Swift files in one module see each other without imports, so for Swift the edge means A uses a type that B declares; it appears in the same `imports` list. Repeated imports create one edge; self imports are omitted. PageRank measures **file import centrality**, not symbol-call frequency, runtime importance or compiler-verified semantics.

Ranking uses damping 0.85, uniform redistribution of dangling-node rank, at most 100 iterations and an L1 convergence threshold of 1e-10. The complete graph is ranked before digest selection. Scores are displayed to six decimal places; ordering uses full scores, then normalized relative paths for ties.

## What counts as an import

Kedvio follows only what it can resolve to one file. Anything else is left unlinked, so a map can miss real relationships. Use it to decide where to look, then read the source.

### Rust

Conventional `lib.rs`/`main.rs` roots and explicit out-of-line `mod name;` declarations, including `name.rs` and `name/mod.rs`. Recognizes `crate`, `self`, `super`, grouped imports, aliases and globs. Imported module paths must exist in the declared module tree; terminal symbol imports must match a recognized declaration in their owner file. Explicit top-level local import/re-export bindings, including grouped imports and aliases, can be followed for at most 16 binding hops inside a known module tree. Bare local paths are followed only at a known crate root; nested bindings require `crate`, `self` or `super`. Cycles, duplicate bindings, declaration collisions, attributed/conditional bindings and forwarding through globs remain unresolved. Direct imports of declared modules retain their existing behavior. Custom `#[path]` modules, inline module imports, external crate names and ambiguous module files stay unlinked. Conditional compilation and Cargo target configuration are not evaluated.

### TypeScript and JavaScript

Static relative imports, side-effect imports, type imports and `export … from` declarations. Conventional file/index candidates and `.js` to `.ts`/`.tsx` candidates are considered, with multiple candidates left unlinked. Package specifiers, tsconfig aliases, dynamic `import()`, CommonJS `require()` and compiler/bundler-specific resolution stay unlinked.

### Python

Top-level `import` and `from … import`, aliases and parenthesized import lists. Absolute modules resolve from the selected root; relative imports require a contiguous chain of regular packages with `__init__.py` and cannot escape it. A source container such as `src/` does not itself need `__init__.py`. A selected workspace root containing `__init__.py` can itself be the package boundary. This does not add source containers to absolute import search paths. Namespace packages, runtime `sys.path`, installed packages, dynamic imports and indented/conditional imports are not inferred. A module/package filename collision is unresolved.

### Swift

Capitalized names used in code, including inside string interpolation, link to the file declaring that top-level `struct`, `class`, `actor`, `enum`, `protocol` or `typealias`. When several files declare the name, the nearest enclosing directory with a single declaration wins and a tie stays unlinked, so separate targets and checked-out copies keep to their own types. Names after a dot (`Outer.Row`), types the file declares itself, `private`/`fileprivate` types, nested types, free functions and members added by extensions create no edge. `import` lines, `Package.swift` targets and `#if` conditions are not evaluated. A workspace type sharing a framework type's name can link files that use the framework's.

### All languages

The scanner skips comments, quoted strings, raw Rust strings, template literals and recognized JavaScript regex literals. It is not an AST or compiler frontend. Public/exported declaration summaries omit bodies and initializer values. Python summaries exclude underscore-prefixed definitions; Rust restricted `pub(...)` declarations are included. Swift summaries list top-level types, extensions and functions unless they are `private` or `fileprivate`. Source spans are not emitted because credential masking can shift line positions.

## Files, masking and size

Discovery reuses [workspace packing](workspace-packing.md) rules: workspace-local ignores, generated-directory defaults, normalized paths, deterministic ordering, and symlink, `.git` and linked-worktree exclusions. Only supported source files are read. `--max-file-size` defaults to 1,048,576 bytes; oversized, binary, non-UTF-8 and ignored files are excluded from the graph. The digest says how many source files were too large and names the first three, using at most an eighth of the budget: with little room it leaves out the names, then the count. `total_modules` counts eligible scanned source nodes, not every file on disk.

Targeted credential masking is applied before scanning, and again to generated headers and displayed paths. It has the same bounded coverage as `pack`; no universal secret/PII guarantee is implied. No source bodies, doc comments or initializer values are included in a digest.

The complete output is estimated with `ceil(UTF-8 bytes / 4)`, including headers, paths, metadata and delimiters. This is not an exact model-tokenizer count. Whole ranked entries are selected under the budget; per-module declaration/import lists start at at most three each and are reduced as needed. Omission counts disclose modules, declarations and imports absent from the digest. If even a useful minimal entry or empty-workspace header cannot fit, the command exits nonzero before writing stdout. Limits must be positive.

### JSON output

JSON uses schema version 1 and `kind: "approximate_module_map"`, with total/omitted module counts and selected `modules`. Each record has `path`, `rank`, `imports`, `omitted_imports`, `symbols` (signature records) and `omitted_symbols`. When source files were too large to read, `oversized_files` counts them and `oversized_examples` names up to three.

Syntax references: [Rust use declarations](https://doc.rust-lang.org/reference/items/use-declarations.html), [TypeScript module reference](https://www.typescriptlang.org/docs/handbook/modules/reference.html), [Python import system](https://docs.python.org/3/reference/import.html). Kedvio intentionally implements only the subset described above.
