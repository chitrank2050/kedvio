---
title: 'Packs'
seoTitle: 'Pack a repository into one document'
description: 'Put chosen files into one document with a size limit and credential masking.'
slug: 'guides/workspace-packing'
---

`kedvio pack` puts the text files in a folder into one document that you can give to an agent. When the document would be too long, it replaces some source files with outlines. It masks common kinds of keys and passwords, but not every kind, so read the result before you share it.

## Pack a folder

```sh
kedvio pack src/api --max-tokens 32000 --output context.xml
```

If the result can't fit the limit, the command stops with an error and writes nothing.

| Option                     | What it does                                                          |
| :------------------------- | :-------------------------------------------------------------------- |
| A folder, as in `src/api`  | Packs that folder. The default is the current one                     |
| `--output <file>`          | Writes to a file in a folder that already exists. Otherwise it prints |
| `--format`                 | `xml` (the default), `markdown` or `json`                             |
| `--max-tokens`             | Sets the size limit, as an estimate                                   |
| `--include`, `--exclude`   | Choose files by pattern. You can repeat both                          |
| `--changed-since <commit>` | Packs only tracked files that changed since a local commit            |
| `--explain`                | Lists what would be packed, without the contents                      |
| `--max-file-size <bytes>`  | Skips larger files. The default is 1048576                            |
| `--no-redact`              | Turns masking off                                                     |

## Check before you share it

```sh
kedvio pack src/api --max-tokens 32000 --explain
```

A file name in the pack doesn't mean its code is there: in `outline` mode the function bodies are left out. `--explain` shows the mode of each file. If you need one in full, name it with `--include` and allow enough room.

> [!WARNING]
> Masking looks for known patterns. It can miss a secret, and it doesn't look for personal data in general. Read a pack before you share it.

## Which files are included

Files appear in sorted workspace-relative path order. `.kedvioignore` has precedence over `.ignore`, which has precedence over `.gitignore`; nested rules are supported, including Git-style globs and negation. Global ignores, ignores outside the selected root and `.git/info/exclude` do not apply. Hidden files are included unless ignored.

Linked Git worktrees checked out below the selected root, such as `.claude/worktrees/*`, are skipped because they are separate checkouts of a repository rather than workspace content. A directory is skipped when its `.git` file points at a `worktrees/<name>` entry of a Git directory; ignore rules cannot opt it back in. Submodules and nested repositories are still included. The selected root is never skipped, so select a worktree directly to pack or map it.

`.git`, symlinks, non-regular files and the resolved output path are always excluded. Defaults exclude `target`, `node_modules`, `dist`, `build`, `.venv`, `__pycache__` directories and `.DS_Store`. To include files in a default excluded directory, explicitly unignore the directory and its contents:

```gitignore
!target/
!target/keep.txt
```

Files above the default 1 MiB limit receive a skip marker; `--max-file-size` sets the limit in bytes. Reads are bounded to that limit plus one byte. Known binary asset/archive extensions, NUL-containing files and non-UTF-8 files are omitted. Unreadable files and invalid ignore rules fail the operation rather than silently producing incomplete context.

JSON, YAML, TOML and CSV remain in their original format. XML entities and JSON escaping preserve logical text; Markdown uses fences longer than any backtick run in the content. XML rejects characters unsupported by XML 1.0; use JSON for such text.

## Choose files

### By pattern

```sh
kedvio pack . --include 'src/**/*.rs' --exclude '*test*' --max-tokens 32000
```

This narrows eligible files before reading their contents. Repeat either pattern option; exclusions win. Patterns use positive gitignore syntax, with at most 128 patterns per option and 4,096 bytes per pattern. Empty, comment and negated patterns are rejected. Selection never overrides `.git`, symlink/output exclusions or workspace ignore rules; use the existing workspace ignore mechanism to opt eligible default directories back in.

### By change

```sh
kedvio pack . --changed-since HEAD --max-tokens 32000
```

`--changed-since HEAD` selects tracked files whose current worktree content differs from the named local commit, including staged changes. Deleted files and untracked files are omitted. Run from the Git workspace root; invalid/missing references, Git failure, five-second process timeout or more than 1 MiB of Git output fail before writing the bundle. The command does not fetch or use global Git configuration, and it does not run hooks, filters or external diff/textconv helpers, including any set in the project's own Git configuration. Selection and collection are not an atomic Git/worktree snapshot.

### What `--explain` reports

`--explain` prints a schema-1 JSON manifest with final selected file paths, full/outline/skipped modes, content byte/estimated-token counts and the complete bundle estimate. It exports no source bodies and does not modify `--output`; that destination is still excluded from selection. Budget validation uses the requested source bundle format, not the manifest size. The additive `omissions` object counts encountered omission reasons and includes at most 100 deterministic path examples (each capped at 512 UTF-8 bytes, with truncation flags). Reasons distinguish ignore rules, selection filters, symlinks, linked worktrees (`linked_worktree`), binary/invalid text, size limits and the output destination. Ignored directories, linked worktrees and symlinks are opaque boundaries: descendants are not enumerated or counted. Size-limited files also remain selected `skipped` records. Ordinary packing does not collect this report. Reported paths and contents are screened under the ordinary redaction contract.

## How it fits a limit

Tokens are estimated as `ceil(UTF-8 bytes / 4)` over the complete serialized document, including paths, metadata and delimiters. This is an enforceable limit on the estimate, not a guarantee about a provider's tokenizer or remaining model window.

With `--max-tokens`, source files are progressively replaced by lexical declaration outlines. When one reduction can meet the budget, the smallest sufficient serialized reduction is chosen to preserve more body content. Otherwise secondary files precede conventional entrypoints, then larger files precede smaller files, with stable path ordering for ties. After meeting the budget, earlier bodies are restored in reverse compaction order wherever they fit; each restoration checks the complete serialized estimate. This avoids leaving usable space empty after a large reduction. It is deterministic budget fitting, not semantic relevance ranking or a globally optimal selection. Data/configuration files are never converted to outlines. Small or unrecognized source files and files without declarations stay full.

If the estimate still exceeds the budget, the command exits nonzero with empty stdout and leaves an existing destination untouched. Successful file output uses an exclusively created randomized sibling temporary file followed by atomic replacement. Output symlinks are rejected. Identical workspace inputs and options produce identical bundles; concurrent edits during collection are not a snapshot guarantee.

JSON output is an array with `path`, `mode`, `tokens` and `content`. `tokens` estimates individual content; the budget accounts for the larger complete JSON document. Modes are `full`, `outline` and `skipped`.

## What is masked

Masking is enabled by default. It covers supported Anthropic/OpenAI `sk-` prefixes, GitHub `ghp_`/`github_pat_` prefixes, AWS `AKIA`/`ASIA` access-key identifiers, Bearer values, PEM private-key blocks, passwords in addresses and assignments to credential names. Complete PEM blocks are masked; an unclosed private-key header masks through EOF.

### Names that count as credentials

A credential name is matched by its words, in `snake_case`, `kebab-case`, `camelCase` or `SCREAMING_CASE`: `password`, `passwd`, `passphrase`, `secret`, `token`, `api key`, `private key`, `encryption key`, `decryption key`, `signing key`, `master key` and `service role key`, with any prefix or suffix. `pass` and `pwd` count after an account or service word, as in `DB_PASS`, `smtpPass` or `MYSQL_PWD`. `DB_PASSWORD`, `clientSecret`, `x-api-key` and `SECRET_KEY_BASE` are masked. Names that only describe a credential stay visible, such as `token_count`, `max_tokens`, `password_policy`, `secret_name` and `POSTGRES_PASSWORD_FILE`, as do other keys such as `primary_key`. `pass` and `pwd` alone, `PWD` and `OLDPWD`, `credentials`, webhook addresses such as `SLACK_WEBHOOK`, and plurals such as `api_keys` are not matched.

### Addresses and references

In an address such as `postgres://app:password@host/db`, only the password is masked, in any file and under any name. References and placeholders there, such as `${DB_PASSWORD}` or `{password}`, stay visible, as do addresses without a password. A password that contains an unescaped `/` is not recognized.

In configuration, a reference such as `$DB_PASSWORD`, `${DB_PASSWORD}` or `${{ secrets.NPM_TOKEN }}` stays visible because it only names a credential. A reference with a default, such as `${DB_PASSWORD:-value}`, is masked. Paths such as `AuthToken::parse` stay visible.

### Configuration and data files

JSON string escapes are decoded for detection, and only changed literals are rewritten. Sensitive assignments include quoted/Unicode-escaped JSON keys, escaped quotes, unquoted environment values, YAML block scalars (including sequence mappings), doubled YAML single quotes and TOML triple-quoted values. Sensitive JSON scalar values become a masked string; arrays/objects keep their structure and are inspected for nested supported patterns. Source values are masked before outlining; generated outlines are masked again, and logical output values are verified before serialization.

### Source files

For supported Rust, TypeScript, JavaScript, Python and Swift source files, assignment screening is restricted to quoted literals at supported sensitive-key boundaries. Bare expressions and unquoted type annotations remain code. A type annotation between the name and `=` is recognized, including optional and generic types, as in `const PASSWORD: &str = "…"` or `let password: String? = "…"`. For sensitive names, Swift and Rust raw strings such as `#"…"#` and `r#"…"#` are masked up to their own closing delimiter. Quoted connection/configuration fragments retain generic scalar screening; provider-token/PEM patterns are also screened outside literals. Configuration/data files retain their existing bare-scalar rules. Source handling is lexical: quoted type annotations, other raw-string uses, interpolation and non-string scalar values are not compiler-qualified, and semantic equivalence is not guaranteed.

Every quoted literal in the value of a sensitive name is screened, not only one directly after `=` or `:`. This includes the next line, wrapping calls such as `Some("...")` or `SecretString::new("...")`, concatenation, conditionals, fallbacks such as `unwrap_or("...")` and, in source files, arrays. Arguments that name something, such as `load("...")`, `Path::new("...")` or the first argument of `getenv`, stay visible. Functions are recognized by name, so a credential passed to an unknown lowercase function is not masked.
