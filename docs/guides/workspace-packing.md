# Workspace Packing

`kedvio pack` collects workspace text into one context document, runs in the foreground, and exits. It does not modify agent configuration or persist source contents to metrics.

```bash
kedvio pack . --max-tokens 32000 --format xml -o context.xml
kedvio pack src --format markdown
kedvio pack . --format json --max-file-size 1048576
```

The directory defaults to `.`. XML is the default format. Omitting `--output` writes to stdout. The destination directory must already exist. `--no-redact` disables masking explicitly.

## Discovery and preservation

Files appear in sorted workspace-relative path order. `.kedvioignore` has precedence over `.ignore`, which has precedence over `.gitignore`; nested rules are supported, including Git-style globs and negation. Global ignores, ignores outside the selected root and `.git/info/exclude` do not apply. Hidden files are included unless ignored.

`.git`, symlinks, non-regular files and the resolved output path are always excluded. Defaults exclude `target`, `node_modules`, `dist`, `build`, `.venv`, `__pycache__` directories and `.DS_Store`. To include files in a default excluded directory, explicitly unignore the directory and its contents:

```gitignore
!target/
!target/keep.txt
```

Files above the default 1 MiB limit receive a skip marker; `--max-file-size` sets the limit in bytes. Reads are bounded to that limit plus one byte. Known binary asset/archive extensions, NUL-containing files and non-UTF-8 files are omitted. Unreadable files and invalid ignore rules fail the operation rather than silently producing incomplete context.

JSON, YAML, TOML and CSV remain in their original format. Automatic TOON conversion is deferred. XML entities and JSON escaping preserve logical text; Markdown uses fences longer than any backtick run in the content. XML rejects characters unsupported by XML 1.0; use JSON for such text.

## Estimated budget and compaction

Tokens are estimated as `ceil(UTF-8 bytes / 4)` over the complete serialized document, including paths, metadata and delimiters. This is an enforceable limit on the estimate, not a guarantee about a provider's tokenizer or remaining model window.

With `--max-tokens`, source files are progressively replaced by lexical declaration outlines. Secondary files precede conventional entrypoints; larger files precede smaller files, with stable path ordering for ties. Data/configuration files are never converted to outlines. Small or unrecognized source files and files without declarations stay full.

If the estimate still exceeds the budget, the command exits nonzero with empty stdout and leaves an existing destination untouched. Successful file output uses an exclusively created randomized sibling temporary file followed by atomic replacement. Output symlinks are rejected. Identical workspace inputs and options produce identical bundles; concurrent edits during collection are not a snapshot guarantee.

JSON output is an array with `path`, `mode`, `tokens` and `content`. `tokens` estimates individual content; the budget accounts for the larger complete JSON document. Modes are `full`, `outline` and `skipped`.

## Targeted credential masking

Masking is enabled by default. It covers supported Anthropic/OpenAI `sk-` prefixes, GitHub `ghp_`/`github_pat_` prefixes, AWS `AKIA`/`ASIA` access-key identifiers, Bearer values, PEM private-key blocks and assignments to keys such as `password`, `token`, `api_key` and `aws_secret_access_key`. Complete PEM blocks are masked; an unclosed private-key header masks through EOF.

JSON string escapes are decoded for detection, and only changed literals are rewritten. Sensitive assignments include quoted/Unicode-escaped JSON keys, escaped quotes, unquoted environment values, YAML block scalars (including sequence mappings), doubled YAML single quotes and TOML triple-quoted values. Sensitive JSON scalar values become a masked string; arrays/objects keep their structure and are inspected for nested supported patterns. Source values are masked before outlining; generated outlines are masked again, and logical output values are verified before serialization.

This is a targeted pattern filter. It does not detect all credentials, encoded/encrypted secrets or general PII. Review a bundle before sharing it. `--no-redact` retains original contents and disables verification.
