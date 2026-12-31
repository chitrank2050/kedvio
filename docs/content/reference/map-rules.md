---
title: 'How maps rank files'
seoTitle: 'Import rules and ranking in kedvio map'
description: 'What counts as an import, how files are ranked, and the JSON.'
slug: 'reference/map-rules'
---

This is the detail behind [Maps](../guides/maps.mdx).

## Ranking

Kedvio draws a link from each file to the files it imports, then runs PageRank over the result. A file ranks high when many files import it, or when a few important ones do. Importing the same file twice counts once. The rank says nothing about how often the code runs.

Every file is ranked before the list is cut to fit. `--focus` changes the order and what fits, but not the ranks. Files with the same rank are listed by path. You can focus up to 128 files. If one is missing, ignored, in an unsupported language or outside the folder, the command stops.

## Imports

An import counts only if it leads to exactly one file in the folder. Otherwise there is no link.

### Rust

Kedvio starts at `lib.rs` and `main.rs` and follows `mod name;` to `name.rs` or `name/mod.rs`. It understands `crate`, `self`, `super`, grouped imports, aliases, globs and re-exports up to 16 steps long.

It doesn't link:

- external crates
- modules with a custom `#[path]`, and imports inside inline modules
- names that reach you through a glob re-export
- names declared twice, or behind an attribute such as `#[cfg]`

It doesn't read `Cargo.toml` or evaluate conditional compilation.

### TypeScript, JavaScript

Relative `import` and `export … from` statements count, including type-only and side-effect imports. `./thing` can mean a file or an `index` file, and `./thing.js` can mean `thing.ts` or `thing.tsx`. If two files fit, neither is linked.

It doesn't link packages, `tsconfig.json` aliases, dynamic `import()` or `require()`.

### Python

Top-level `import` and `from … import` count. Absolute imports are looked up from the folder you map, so with a `src/` layout, run `kedvio map src`. Relative imports need an `__init__.py` in every package on the way.

It doesn't link namespace packages, installed packages, dynamic imports or imports inside an `if` or a function. If a module and a package have the same name, neither is linked.

### Swift

Files in one Swift module don't import each other, so here a link means that one file uses a type another file declares. That covers top-level structs, classes, actors, enums, protocols and type aliases. If several files declare the same name, the closest folder with only one of them wins.

It doesn't link nested or private types, free functions, or members added in an extension. A type of yours with the same name as one of Apple's can cause a false link.

## Which files are read

Maps follow the same ignore rules as [packs](pack-rules.md#included-files), and read only the five languages above. Files over 1 MiB are left out, and the map reports the count and up to three names if space allows. Both text and JSON can omit this notice. `--max-file-size` changes the limit, in bytes.

The total text input limit is 256 MiB. If you reach it, choose a smaller folder or exclude files.

Kedvio masks keys and passwords it recognises before scanning. A map contains no function bodies, comments or values.

## JSON

`--json` prints schema version 1 with `kind: "approximate_module_map"`, the number of files in total and left out, and a `modules` list:

| Field             | What it holds                          |
| :---------------- | :------------------------------------- |
| `path`            | The file                               |
| `rank`            | Its rank                               |
| `imports`         | Files it links to, three at most       |
| `omitted_imports` | How many more there are                |
| `symbols`         | Its public declarations, three at most |
| `omitted_symbols` | How many more there are                |

`oversized_files` and `oversized_examples` appear when a file was too large to read and the size you set leaves room for them.

If the size you set is too small for even a single file, the command stops with an error and prints nothing.
