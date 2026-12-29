---
title: 'MarkItDown'
seoTitle: 'Let agents read PDF and Office files with MarkItDown'
description: 'Turn PDF, Word, Excel and PowerPoint files into Markdown for agents.'
slug: 'tools/markitdown'
---

[MarkItDown](https://github.com/microsoft/markitdown) is Microsoft's document converter. Kedvio installs it with support for four formats: PDF, Word (`.docx`), Excel (`.xlsx`) and PowerPoint (`.pptx`). It doesn't install MarkItDown's add-ons for audio or online services.

## Set up MarkItDown

```text
kedvio setup --tools markitdown --client claude
```

It goes into its own Python environment, so its packages don't mix with yours. Kedvio also adds it to your shell's `PATH` through a marked block in [your shell files](../getting-started/what-it-changes.md#your-shell-files), so you can run it yourself:

```sh
markitdown spec.pdf > spec.md
```

## How agents use it

In Claude Code, a hook runs before the Read tool. When the file is one of the four formats, Claude Code reads the converted copy instead. The hook needs `jq`; without it, Claude Code reads the original.

Codex and OpenCode get instructions to run `markitdown` first, and may not follow them.

If a conversion fails, the agent gets the original file.

Claude Code's converted copies are kept in `cache/markitdown` in Kedvio's folder, readable only by you, and reused until the file changes. They contain the document's text. `kedvio uninstall` deletes them, unless you add `--keep-cache`.

## Remove it

In the app, open the tool's row in **Tools** and choose **Remove**. In the terminal, [delete its hook](overview.mdx#remove).
