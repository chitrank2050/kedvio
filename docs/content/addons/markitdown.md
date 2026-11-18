---
title: "MarkItDown Integration Guide"
description: "MarkItDown Integration Guide usage, behavior and limits for the Kedvio CLI."
slug: "addons/markitdown"
---

MarkItDown is Microsoft's open-source document conversion utility (`markitdown`) that extracts clean, structured markdown from complex binary and structured file formats.

---

## Supported Formats

MarkItDown allows your AI coding agent to inspect non-code project assets without external cloud converters:

- **PDF Documents** (`.pdf`)
- **Office Files** (Word `.docx`, Excel `.xlsx`, PowerPoint `.pptx`)
- **Structured Data** (CSV, JSON, XML, HTML)
- **Audio Files** (Extracts speech transcripts via local whisper models)
- **Archives & Images** (Extracts metadata and embedded text)

---

## Installation & Runtime Isolation

MarkItDown requires Python. Kedvio installs MarkItDown into an **isolated virtual environment** (`<KEDVIO_ROOT>/tools/markitdown`) using its managed Python runtime to prevent dependency collisions with system packages or other tools (such as Serena).

```bash
# Check tool status
kedvio tools

# Validate runtime health
kedvio doctor
```

---

## Usage in Coding Agent Sessions

Kedvio injects instructions into your client's steering guidelines (`AGENTS.md` / `CLAUDE.md`) so the model invokes `markitdown` automatically when you reference non-text files:

```bash
# Convert a PDF specification to markdown
markitdown spec.pdf > spec.md

# Convert an Excel dataset to clean markdown tables
markitdown data.xlsx
```

All output is formatted as GitHub-Flavored Markdown (GFM), preserving headings, lists, and tables.
