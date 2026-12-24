---
title: 'MarkItDown'
seoTitle: 'Let agents read PDF and Office files with MarkItDown'
description: 'Convert PDF, Word, Excel and PowerPoint files to Markdown before an agent reads them.'
slug: 'addons/markitdown'
---

[MarkItDown](https://github.com/microsoft/markitdown) is Microsoft's document converter. Kedvio installs it with support for four formats: PDF, Word (`.docx`), Excel (`.xlsx`) and PowerPoint (`.pptx`). It doesn't install MarkItDown's add-ons for audio or online services.

## Install

```sh
kedvio setup --tools markitdown --client claude
```

It goes into its own Python environment, so its packages don't mix with yours. Kedvio also adds it to your shell's `PATH`, so you can run it yourself:

```sh
markitdown spec.pdf > spec.md
```

## How agents use it

- **Claude Code:** a hook runs before the Read tool. When the file is one of the four formats, Claude Code reads the converted copy instead. The hook needs `jq`; without it, Claude Code reads the original.
- **Codex and OpenCode:** instructions ask the agent to run `markitdown` first. The agent may not follow them.

If a conversion fails, the agent gets the original file.

Installing MarkItDown also adds a marked block to `~/.zshenv`, `~/.zprofile` and `~/.zshrc`, so your shell can find it. Kedvio creates any of these files you don't have.

Claude Code's converted copies are kept in `cache/markitdown` in Kedvio's folder, readable only by you, and reused until the file changes. They contain the document's text. `kedvio uninstall` deletes them, unless you add `--keep-cache`.
