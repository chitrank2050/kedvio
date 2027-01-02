<div align="center">
  <img src="assets/brand/app-icon.svg" width="112" height="112" alt="Kedvio">
  <h1>Kedvio</h1>
  <p><strong>Give your coding agents less to read.</strong></p>
  <p>A command and a Mac app for Claude Code, Codex and OpenCode.</p>

[Quickstart](#quickstart) · [Mac app](#the-mac-app) · [Agents](#what-works-in-each-agent) · [Commands](#commands) · [Docs](#documentation)

[![Get the Mac app](https://img.shields.io/badge/Mac_app-27272a?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/chitrank2050/kedvio-app) [![Support Kedvio on Ko-fi](https://img.shields.io/badge/Support-ff5e5b?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/D1D71U581P)

[![CI](https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI&style=flat-square&labelColor=27272a)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml) [![Latest release](https://img.shields.io/github/v/release/chitrank2050/kedvio?label=release&style=flat-square&labelColor=27272a&color=52525b)](https://github.com/chitrank2050/kedvio/releases) [![Platform: macOS on Apple Silicon](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-52525b?style=flat-square&labelColor=27272a)](#quickstart) [![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-52525b?style=flat-square&labelColor=27272a)](#license)

</div>

![In a terminal, kedvio outline lists the functions in a 183-line file with their line numbers, and then only the 7 lines that matter are read](assets/demo.gif)

An agent may open a whole file to find one function, or read the same line forty times from a retry loop. All of that fills its context window. Kedvio gives it something shorter:

- **Outlines** list a file's types and functions with their line numbers, so the agent can read only the part it needs.
- **Maps** show which files the rest of a repository depends on most.
- **Packs** put a folder into one document that fits a size you set.
- **Shorter output** folds repeated lines, and keeps the original for up to a week in case it's needed.
- **Setup** lets you choose from six tools and configure them for the agents you use. You can remove them later.
- **Nothing in between.** Your agent still talks straight to its provider. There is no proxy, no account and no telemetry.

## Quickstart

You need a Mac with Apple Silicon.

### 1. Install the command

```sh
curl -fsSL https://github.com/chitrank2050/kedvio/raw/main/scripts/install.sh | sh
```

The script checks the release's SHA-256 checksum and installs `kedvio` to `~/.local/bin`. If that folder isn't on your `PATH`, it prints the line to add.

### 2. Try it on your own code

```sh
kedvio outline path/to/a-long-file.ts
kedvio map .
```

### 3. Let your agent use it

From the root of a project:

```sh
kedvio mcp connect --client claude --root "$PWD"
```

Use `codex` or `opencode` for those agents, then restart the agent. [Let your agent use it](https://docs.kedvio.chitrankagnihotri.com/getting-started/using-with-your-agent) covers several projects, and a way that needs only a short instruction in `CLAUDE.md`.

## The Mac app

[Kedvio for Mac](https://github.com/chitrank2050/kedvio-app) is optional. It runs the same command for you, and shows what was saved, by which tool and in which agent. [How to install it](https://docs.kedvio.chitrankagnihotri.com/getting-started/install#the-mac-app).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/app/window-dark.webp">
  <img src="docs/assets/app/window-light.webp" alt="The Kedvio app, with a week of sample savings on its Overview page">
</picture>

<p align="center"><sub>The Overview page, with sample data.</sub></p>

## What works in each agent

| Kedvio's own features        | Claude Code                                                                  | Codex                                                                  | OpenCode                                                                  |
| :--------------------------- | :--------------------------------------------------------------------------- | :--------------------------------------------------------------------- | :------------------------------------------------------------------------ |
| Outlines, maps and packs     | Yes                                                                          | Yes                                                                    | Yes                                                                       |
| Fold repeated output         | Bash commands                                                                | No                                                                     | Every tool                                                                |
| Turn an MCP server on or off | Yes                                                                          | Yes                                                                    | Yes                                                                       |
| Record the size of MCP calls | Yes                                                                          | Yes, after you approve                                                 | No                                                                        |
| Which files Kedvio changes   | [See the list](https://docs.kedvio.chitrankagnihotri.com/agents/claude-code) | [See the list](https://docs.kedvio.chitrankagnihotri.com/agents/codex) | [See the list](https://docs.kedvio.chitrankagnihotri.com/agents/opencode) |

VS Code, Cursor and [other editors](https://docs.kedvio.chitrankagnihotri.com/agents/editors) can use the outlines, maps and packs too.

Kedvio can also install these tools, made by other people:

| Tool                                                                               | What it does                                       | Works in              |
| :--------------------------------------------------------------------------------- | :------------------------------------------------- | :-------------------- |
| [RTK](https://docs.kedvio.chitrankagnihotri.com/tools/rtk)                         | Shortens the output of tests, builds and `git`     | All three             |
| [Context7](https://docs.kedvio.chitrankagnihotri.com/tools/context7)               | Looks up current library documentation             | All three             |
| [Serena](https://docs.kedvio.chitrankagnihotri.com/tools/serena)                   | Finds and renames functions across files           | All three             |
| [MarkItDown](https://docs.kedvio.chitrankagnihotri.com/tools/markitdown)           | Turns PDF, Word, Excel and PowerPoint into text    | All three             |
| [Codebase Memory](https://docs.kedvio.chitrankagnihotri.com/tools/codebase-memory) | Answers how the parts of a large repository relate | All three             |
| [Ponytail](https://docs.kedvio.chitrankagnihotri.com/tools/ponytail)               | Asks the agent to write less code                  | Claude Code and Codex |

Start with one. [Which tool to pick](https://docs.kedvio.chitrankagnihotri.com/tools/overview) says when each is worth it, and when to skip it.

## Commands

| I want to                                | Use                                                                                                         |
| :--------------------------------------- | :---------------------------------------------------------------------------------------------------------- |
| List what is in a long file              | [`kedvio outline`](https://docs.kedvio.chitrankagnihotri.com/guides/outlines)                               |
| See which files matter most              | [`kedvio map`](https://docs.kedvio.chitrankagnihotri.com/guides/maps)                                       |
| Give an agent several files at once      | [`kedvio pack`](https://docs.kedvio.chitrankagnihotri.com/guides/packs)                                     |
| Fold repeated output                     | [`kedvio optimize`](https://docs.kedvio.chitrankagnihotri.com/guides/shorter-output)                        |
| Read the full output again               | [`kedvio expand`](https://docs.kedvio.chitrankagnihotri.com/guides/shorter-output#get-the-original-back)    |
| Install tools for your agents            | [`kedvio setup`](https://docs.kedvio.chitrankagnihotri.com/tools/overview)                                  |
| Turn an MCP server off for one agent     | [`kedvio mcp`](https://docs.kedvio.chitrankagnihotri.com/tools/overview#switch-a-server-off)                |
| See where your agents' money goes        | [`kedvio bill`](https://docs.kedvio.chitrankagnihotri.com/guides/bill-check)                                |
| See recorded sizes and prompt-cache use  | [`kedvio dashboard`](https://docs.kedvio.chitrankagnihotri.com/guides/terminal-savings)                     |
| Get rule suggestions from recent commits | [`kedvio learn`](https://docs.kedvio.chitrankagnihotri.com/guides/suggested-rules)                          |
| Find and fix a broken setup              | [`kedvio doctor`, `kedvio repair`](https://docs.kedvio.chitrankagnihotri.com/troubleshooting)               |
| Update the tools, or go back a version   | [`kedvio update`, `kedvio rollback`](https://docs.kedvio.chitrankagnihotri.com/reference/cli/set-up#update) |
| Remove the tools and settings it added   | [`kedvio uninstall`](https://docs.kedvio.chitrankagnihotri.com/getting-started/undo)                        |

The [command reference](https://docs.kedvio.chitrankagnihotri.com/reference/cli) has the rest, with every option.

## What it changes on your Mac

Installing Kedvio changes no agent settings. Each feature stays off until you turn it on:

| Feature                        | Turn it on with                     | What it keeps                         |
| :----------------------------- | :---------------------------------- | :------------------------------------ |
| Agents using Kedvio's outlines | `kedvio mcp connect`                | A copy of the old settings            |
| Other tools                    | `kedvio setup`                      | The tools, and copies of old settings |
| Folding repeated output        | `kedvio optimize enable`            | Full originals, up to 7 days or 50 MB |
| Recording sizes                | `kedvio metrics enable`             | Sizes and names, no content           |
| Reading token counts from logs | `kedvio metrics transcripts enable` | Counts and times, no content          |

One setup choice does more: `kedvio setup --preset focused` also starts recording sizes.

> [!NOTE]
> Kedvio's commands finish and exit, and its MCP server stops when the agent's session ends. The exception is [Codebase Memory](https://docs.kedvio.chitrankagnihotri.com/tools/codebase-memory), an optional tool that keeps its own process running.

Its files are in `~/Library/Application Support/Kedvio`. See [what it changes](https://docs.kedvio.chitrankagnihotri.com/getting-started/what-it-changes), [how to undo it](https://docs.kedvio.chitrankagnihotri.com/getting-started/undo) and [what is stored](https://docs.kedvio.chitrankagnihotri.com/concepts/storage-and-privacy).

## Compared with a proxy

Some tools shorten what an agent sends by sitting between it and the provider. A proxy can shorten more, but your whole conversation goes through it.

|                           | Kedvio                                              | A proxy                          |
| :------------------------ | :-------------------------------------------------- | :------------------------------- |
| Requests to your provider | Go straight there                                   | Pass through the proxy           |
| Your provider login       | Never passes through Kedvio                         | Usually passes through the proxy |
| What it can shorten       | Command output, and files your agent outlines first | Anything in the request          |

## Will it save you money?

It might. Kedvio can tell you that a command's output went from 40 KB to 6 KB, for example. It can't tell you that your bill fell by the same share, because prompt caching, extra turns and the model's own replies all affect the cost. [What the numbers mean](https://docs.kedvio.chitrankagnihotri.com/concepts/measurements) explains how far to trust each figure.

## Documentation

- [Get started](https://docs.kedvio.chitrankagnihotri.com/getting-started/quickstart), then follow a [worked example](https://docs.kedvio.chitrankagnihotri.com/getting-started/example)
- [Common questions](https://docs.kedvio.chitrankagnihotri.com/questions) and [troubleshooting](https://docs.kedvio.chitrankagnihotri.com/troubleshooting)
- [Command reference](https://docs.kedvio.chitrankagnihotri.com/reference/cli)
- [What changed in each version](https://github.com/chitrank2050/kedvio/releases)

## Contributing

Kedvio is written in Rust. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup and checks, and [ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is laid out. To report a security problem, see [SECURITY.md](SECURITY.md).

If Kedvio is useful to you, you can [support its maintenance on Ko-fi](https://ko-fi.com/D1D71U581P).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. `kedvio licenses` prints those of the libraries built into it. The tools Kedvio can install have their own licenses and come from their makers. The licenses don't cover the [Kedvio name and logo](TRADEMARK.md).

Kedvio is an independent project. It isn't affiliated with Anthropic, OpenAI or the makers of the agents and tools it works with.

<p align="center">❤️ Developed by <strong><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></strong></p>
