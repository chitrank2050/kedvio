<div align="center">
  <img src="assets/brand/app-icon.svg" width="112" height="112" alt="Kedvio">
  <h1>Kedvio</h1>
  <p>Give your coding agents less to read.</p>

[Quickstart](#quickstart) · [Agents](#what-works-in-each-agent) · [Mac app](#the-mac-app) · [Commands](#commands) · [Troubleshooting](docs/content/troubleshooting.md)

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

## What works in each agent

|                                      | Claude Code                                | Codex                                | OpenCode                                |
| :----------------------------------- | :----------------------------------------- | :----------------------------------- | :-------------------------------------- |
| Outlines, maps and packs             | Yes                                        | Yes                                  | Yes                                     |
| Fold repeated output                 | Bash commands                              | No, Codex can't do this              | Commands and tools                      |
| [RTK](docs/content/tools/rtk.md)     | Automatic                                  | Through instructions                 | Through a plugin and instructions       |
| Context7, Serena and Codebase Memory | Yes                                        | Yes                                  | Yes                                     |
| Turn an MCP server off               | Yes                                        | Yes                                  | Yes                                     |
| Record the size of MCP calls         | Yes                                        | Yes, after you approve               | No                                      |
| Files Kedvio changes                 | [List](docs/content/agents/claude-code.md) | [List](docs/content/agents/codex.md) | [List](docs/content/agents/opencode.md) |

VS Code, Cursor and [other editors](docs/content/agents/editors.md) can use the outlines, maps and packs too.

## Commands

| I want to                                | Use                                                                               |
| :--------------------------------------- | :-------------------------------------------------------------------------------- |
| List what is in a long file              | [`kedvio outline`](docs/content/guides/outlines.mdx)                              |
| See which files matter most              | [`kedvio map`](docs/content/guides/maps.mdx)                                      |
| Give an agent several files at once      | [`kedvio pack`](docs/content/guides/packs.mdx)                                    |
| Fold repeated output                     | [`kedvio optimize`](docs/content/guides/shorter-output.mdx)                       |
| Read the full output again               | [`kedvio expand`](docs/content/guides/shorter-output.mdx#get-the-original-back)   |
| Install RTK, Context7, Serena or others  | [`kedvio setup`](docs/content/tools/overview.mdx)                                 |
| Turn an MCP server off for one agent     | [`kedvio mcp`](docs/content/tools/overview.mdx#switch-a-server-off)               |
| See recorded sizes and prompt-cache use  | [`kedvio dashboard`](docs/content/guides/terminal-savings.md)                     |
| Get rule suggestions from recent commits | [`kedvio learn`](docs/content/guides/suggested-rules.mdx)                         |
| Find and fix a broken setup              | [`kedvio doctor`, `kedvio repair`](docs/content/troubleshooting.md)               |
| Update the tools, or go back a version   | [`kedvio update`, `kedvio rollback`](docs/content/reference/cli/set-up.md#update) |
| Remove the tools and settings it added   | [`kedvio uninstall`](docs/content/getting-started/undo.md)                        |

The [command reference](docs/content/reference/cli.md) has the rest, with every option.

## The Mac app

[Kedvio for Mac](https://github.com/chitrank2050/kedvio-app) is optional. It runs the same command for you, and shows what was saved, by which tool and in which agent.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/app/window-dark.webp">
  <img src="docs/assets/app/window-light.webp" alt="The Kedvio app, with a week of sample savings on its Overview page">
</picture>

The picture shows sample data. [Install](docs/content/getting-started/install.mdx#the-mac-app) explains how to install the app.

## Will it save you money?

It might. Kedvio can tell you that a command's output went from 40 KB to 6 KB, for example. It can't tell you that your bill fell by the same share, because prompt caching, extra turns and the model's own replies all affect the cost. [What the numbers mean](docs/content/concepts/measurements.md) explains how far to trust each figure.

If long test logs are your only problem, [RTK](https://github.com/rtk-ai/rtk) alone may be all you need.

## What it changes on your Mac

Kedvio edits an agent's settings only when you run a command that does so, and copies the old file before adding or removing its entries. Its own files are in `~/Library/Application Support/Kedvio`. [What it changes](docs/content/getting-started/what-it-changes.md) shows which command changes what, and [Undo and uninstall](docs/content/getting-started/undo.md) how to take it back.

### What is off until you turn it on

| Feature                        | Turn it on with                     | What it keeps                         |
| :----------------------------- | :---------------------------------- | :------------------------------------ |
| Agents using Kedvio's outlines | `kedvio mcp connect`                | A copy of the old settings            |
| Other tools                    | `kedvio setup`                      | The tools, and copies of settings     |
| Folding repeated output        | `kedvio optimize enable`            | Full originals, up to 7 days or 50 MB |
| Recording sizes                | `kedvio metrics enable`             | Sizes and names, no content           |
| Reading token counts from logs | `kedvio metrics transcripts enable` | Counts and times, no content          |

One setup choice turns on more than tools: `kedvio setup --preset focused` also starts recording sizes.

[Storage and privacy](docs/content/concepts/storage-and-privacy.md) says exactly what is kept. To report a security problem, see [SECURITY.md](SECURITY.md).

## Compared with a proxy

Some tools shorten what an agent sends by sitting between it and the provider. Kedvio doesn't.

|                           | Kedvio                                   | A proxy                          | Doing it by hand       |
| :------------------------ | :--------------------------------------- | :------------------------------- | :--------------------- |
| Requests to your provider | Go straight there                        | Pass through the proxy           | Go straight there      |
| Your provider login       | Never passes through Kedvio              | Usually passes through the proxy | Stays with your agent  |
| What it can shorten       | Command output, and files outlined first | Anything in the request          | Whatever you leave out |
| What stays running        | Nothing of its own                       | The proxy                        | Nothing                |

A proxy can shorten more. The price is that your whole conversation goes through it. One optional tool that Kedvio installs, [Codebase Memory](docs/content/tools/codebase-memory.md), does keep its own process running. Kedvio has no telemetry.

## Documentation

- [Get started](docs/content/getting-started/quickstart.mdx) and a [worked example](docs/content/getting-started/example.md)
- [Let your agent use it](docs/content/getting-started/using-with-your-agent.md)
- [The tools it installs](docs/content/tools/overview.mdx)
- [Command reference](docs/content/reference/cli.md)
- [Common questions](docs/content/questions.md) and [troubleshooting](docs/content/troubleshooting.md)
- [What changed in each version](https://github.com/chitrank2050/kedvio/releases)

## Contributing

Kedvio is written in Rust. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup and checks, and [ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is laid out.

If Kedvio is useful to you, you can [support its maintenance on Ko-fi](https://ko-fi.com/D1D71U581P).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

<p align="center">Developed by <a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></p>
