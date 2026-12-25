<div align="center">
  <img src="assets/brand/app-icon.svg" width="112" height="112" alt="Kedvio">
  <h1>Kedvio</h1>
  <p>Control what your coding agents read, and see what it costs in tokens.</p>

[Quickstart](#quickstart) · [Guides](#choose-a-task) · [Commands](docs/content/reference/cli.md) · [Troubleshooting](docs/content/troubleshooting.md)

[![CI](https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml) ![Platform: macOS on Apple Silicon](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-black) [![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

</div>

![Kedvio mapping and packing a small workspace in the terminal](assets/demo.gif)

Kedvio is a command-line tool for people who use Claude Code, Codex or OpenCode. It does three things:

- **Gives agents smaller things to read.** Outline a long file, map a repository or pack chosen files into one document with a size limit.
- **Installs and manages agent tools.** It downloads pinned versions of tools such as RTK, Context7 and Serena, connects them to the agents you choose, and can undo it.
- **Counts what happened.** If you turn it on, it records sizes on your Mac and reports estimates. Nothing is uploaded.

## Quickstart

You need a Mac with Apple Silicon.

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

The script checks the release's SHA-256 checksum and installs `kedvio` to `~/.local/bin`. If that folder isn't on your `PATH`, the script prints the line to add; add it and open a new terminal window.

Open a repository and try these on your own files. The first two only print a result; the third writes `context.xml`:

```sh
kedvio outline src/main.rs
kedvio map . --max-tokens 500
kedvio pack src/api --max-tokens 12000 --output context.xml
```

`pack` stops with an error if the folder doesn't fit the limit, and a whole repository rarely does.

To connect tools to your agents, preview first, then run the setup wizard. Nothing is ticked when it opens, and nothing is installed until you confirm:

```sh
kedvio plan
kedvio setup
```

Then restart your agent and run `kedvio doctor` to check the result. [Managed tools](docs/content/addons/overview.md) shows how to install just one, and the [command reference](docs/content/reference/cli.md#kedvio-setup) covers presets and scripts.

## Choose a task

| I want to                                  | Start with                                                              |
| :----------------------------------------- | :---------------------------------------------------------------------- |
| Read the shape of a long file              | [`kedvio outline`](docs/content/guides/symbol-outlines.md)              |
| Find the important files in a repository   | [`kedvio map`](docs/content/guides/module-maps.md)                      |
| Give an agent several files at once        | [`kedvio pack`](docs/content/guides/workspace-packing.md)               |
| Shorten repetitive command output          | [`kedvio optimize`](docs/content/guides/token-optimization.md)          |
| Install RTK, Context7, Serena or others    | [`kedvio setup`](docs/content/addons/overview.md)                       |
| Turn an MCP server on or off for one agent | [`kedvio mcp`](docs/content/addons/overview.md#turn-a-server-on-or-off) |
| See recorded sizes and prompt-cache use    | [`kedvio dashboard`](docs/content/guides/dashboard.md)                  |
| Fix a broken setup                         | [`kedvio doctor`](docs/content/troubleshooting.md)                      |

## What the numbers mean

Kedvio can tell you that a command's output went from 40 KB to 6 KB. It can't tell you that your bill fell by the same share. Output is one part of what an agent reads, and prompt caching, extra turns and the model's own replies all affect the cost. Token figures are estimates at four bytes per token, and prices are list prices. [What the numbers mean](docs/content/concepts/measurements.md) explains each one.

## What it changes on your Mac

- Kedvio keeps its files in `~/Library/Application Support/Kedvio`.
- It edits an agent's settings only when you run a command that says so, and copies the old file first. If you change an entry it wrote, it leaves your version alone.
- Installing RTK or MarkItDown also adds a marked block to `~/.zshenv`, `~/.zprofile` and `~/.zshrc`, so your shell can find them. Kedvio creates any of these files you don't have.
- Commands finish and exit. Kedvio has no background service.
- Kedvio isn't a proxy, on purpose. A proxy could shorten more, but it would see your whole conversation and your provider login. Kedvio only works on files and command output.
- [Codebase Memory](docs/content/addons/codebase-memory.md), an optional third-party tool, does start its own background process. It is never installed unless you pick it or the `full` or `focused` preset.
- Recording sizes, reading transcripts and shortening output are three separate switches. All are off to start with.
- `kedvio uninstall` removes the tools and their settings, but leaves RTK's own command history. [Uninstall](docs/content/troubleshooting.md#uninstall) has the details.

Read [storage and privacy](docs/content/concepts/storage-and-privacy.md) for exactly what is kept, and [SECURITY.md](SECURITY.md) to report a problem.

## Contributing

Kedvio is written in Rust. [CONTRIBUTING.md](CONTRIBUTING.md) has the setup and checks, and [ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is laid out.

If Kedvio is useful to you, you can [support its maintenance on Ko-fi](https://ko-fi.com/D1D71U581P).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.

<p align="center">Developed by <a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></p>
