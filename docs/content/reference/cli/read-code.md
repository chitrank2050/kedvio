---
title: 'Read code'
seoTitle: 'Kedvio commands: read code'
description: 'The outline, map and pack commands, which give an agent less to read.'
slug: 'reference/cli/read-code'
---

## outline

`kedvio outline <PATH>` lists what a source file declares, with line numbers. See [Outlines](../../guides/outlines.mdx).

```text
kedvio outline path/to/file.rs
```

- `--types-only`: Only types, structs, enums, Rust traits and interfaces.
- `--json`: Print JSON.

## map

`kedvio map [DIR]` lists the files that the rest of a folder depends on most. See [Maps](../../guides/maps.mdx).

```text
kedvio map . --max-tokens 1000
```

- `--max-tokens <N>`: Largest estimated size of the map. Default 500.
- `--focus <FILE>`: Put this file and its neighbours first. Repeatable.
- `--max-file-size <BYTES>`: Leave out larger source files. Default 1,048,576.
- `--json`: Print JSON.

## pack

`kedvio pack [DIR]` puts a folder in one document, with recognised keys and passwords masked. See [Packs](../../guides/packs.mdx).

```text
kedvio pack path/to/folder --max-tokens 32000 \
  --output context.xml
```

- `--output`, `-o <FILE>`: Where to write it. Default: print it.
- `--format <xml|markdown|json>`: Default `xml`.
- `--max-tokens <N>`: Largest estimated size. Source files become outlines until it fits. If it can't fit, nothing is written.
- `--include <PATTERN>`, `--exclude <PATTERN>`: Choose files by `.gitignore`-style pattern. Repeatable.
- `--changed-since <COMMIT>`: Only tracked files changed since a local commit. Run it from the root of the repository.
- `--max-file-size <BYTES>`: Skip the contents of larger files. Default 1,048,576.
- `--explain`: Print what would be included, as JSON, without the contents.
- `--no-redact`: Don't mask anything.
