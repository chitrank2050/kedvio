<div align="center">
  <img src="assets/brand/app-icon.svg" width="112" height="112" alt="Kedvio">
  <h1>Kedvio</h1>
  <p>Give your coding agents less to read.</p>

[Quickstart](#quickstart) · [Guides](#what-else-it-does) · [Commands](docs/content/reference/cli.md) · [Troubleshooting](docs/content/troubleshooting.md)

[![CI](https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml) ![Platform: macOS on Apple Silicon](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-black) [![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

</div>

![Kedvio mapping and packing a small workspace in the terminal](assets/demo.gif)

A coding agent may open a whole file to find one function, or read the same line forty times from a retry loop. Kedvio gives them something shorter: an outline of the file, a map of the repository, or the command output with the repeats folded. It also installs tools such as RTK, Context7 and Serena, and can undo what it set up.

It's a command-line tool for Claude Code, Codex and OpenCode, on Macs with Apple Silicon.

```console
$ kedvio outline src/state/receipt.rs --types-only
Outline for src/state/receipt.rs (183 lines, 6.7 KB, Rust):

  /// Configuration change kedvio applied to a single client.
  L013-L020: pub struct ClientChange
  /// Ledger entry recording one tool install and every config change it made.
  L024-L042: pub struct Receipt
```

An agent that sees this can read 19 lines instead of 183.

## Quickstart

```sh
curl -fsSL https://github.com/chitrank2050/kedvio/raw/main/scripts/install.sh | sh
```

The script checks the release's SHA-256 checksum and installs `kedvio` to `~/.local/bin`. If that folder isn't on your `PATH`, it prints the line to add.

Try it on a long file and a repository of your own:

```sh
kedvio outline path/to/a-long-file.ts
kedvio map .
```

Your agent won't use Kedvio until you tell it to. From the root of a project:

```sh
kedvio mcp connect --client claude --root "$PWD"
```

Running it again in another project replaces this folder. To use both, repeat `--root` in one command.

[Let your agent use it](docs/content/getting-started/using-with-your-agent.md) explains this, and another way that needs only a short instruction in `CLAUDE.md`.

## What else it does

| I want to                               | Start with                                                          |
| :-------------------------------------- | :------------------------------------------------------------------ |
| Give an agent several files at once     | [`kedvio pack`](docs/content/guides/packs.mdx)                      |
| Fold repeated output (not in Codex)     | [`kedvio optimize`](docs/content/guides/shorter-output.mdx)         |
| Install RTK, Context7, Serena or others | [`kedvio setup`](docs/content/tools/overview.mdx)                   |
| Turn an MCP server off for one agent    | [`kedvio mcp`](docs/content/tools/overview.mdx#switch-a-server-off) |
| See recorded sizes and prompt-cache use | [`kedvio dashboard`](docs/content/guides/terminal-savings.md)       |
| Fix a broken setup                      | [`kedvio doctor`](docs/content/troubleshooting.md)                  |

The [command reference](docs/content/reference/cli.md) has the rest.

## Will it save you money?

It might. Kedvio can tell you that a command's output went from 40 KB to 6 KB, for example. It can't tell you that your bill fell by the same share, because prompt caching, extra turns and the model's own replies all affect the cost. [What the numbers mean](docs/content/concepts/measurements.md) explains how far to trust each figure.

If long test logs are your only problem, [RTK](https://github.com/rtk-ai/rtk) alone may be all you need.

## What it changes on your Mac

Kedvio edits an agent's settings only when you run a command that does so, and copies the old file before adding or removing its entries. Its own files are in `~/Library/Application Support/Kedvio`. [What it changes](docs/content/getting-started/what-it-changes.md) shows which command changes what, and [Undo and uninstall](docs/content/getting-started/undo.md) how to take it back.

Kedvio doesn't sit between your agent and its provider. A proxy could shorten more, but it would see your whole conversation and your provider login. There's no telemetry and no background service. One optional tool, [Codebase Memory](docs/content/tools/codebase-memory.md), does keep its own process running.

[Storage and privacy](docs/content/concepts/storage-and-privacy.md) says exactly what is kept. To report a security problem, see [SECURITY.md](SECURITY.md).

## Contributing

Kedvio is written in Rust. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup and checks, and [ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is laid out.

If Kedvio is useful to you, you can [support its maintenance on Ko-fi](https://ko-fi.com/D1D71U581P).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

<p align="center">Developed by <a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></p>
