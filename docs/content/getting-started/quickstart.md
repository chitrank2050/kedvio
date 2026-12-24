---
title: 'Quickstart'
seoTitle: 'Install Kedvio and try your first commands'
description: 'Install the Kedvio CLI, read a repository with it, then connect tools to your coding agents.'
slug: 'getting-started/quickstart'
---

You need a Mac with Apple Silicon. Kedvio downloads its own Python and Node when a tool needs them, and leaves yours alone.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
kedvio --version
```

The script finds the latest release, checks its SHA-256 checksum and installs `kedvio` to `~/.local/bin`. If your shell can't find the command, [add that folder to your `PATH`](../troubleshooting.md#command-not-found).

Set `KEDVIO_VERSION` to a release tag such as `v0.5.4` to install that version, or `KEDVIO_INSTALL_DIR` to install somewhere else. There is no Homebrew package.

To build from source you need Rust 1.89 or newer:

```sh
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo install --path . --locked
```

## Try it on a repository

Try these on your own files. They change no settings. The first two only print a result; the third writes `context.xml`:

```sh
kedvio outline src/main.rs
kedvio map . --max-tokens 500
kedvio pack src/api --max-tokens 12000 --output context.xml
```

`outline` lists what a file declares, with line numbers. `map` ranks source files by how many others import them. `pack` puts a folder into one document. If it doesn't fit the limit, it stops with an error and writes nothing. A whole repository rarely fits, so name a folder.

## Connect your agents

See what the recommended setup would do, then open the wizard:

```sh
kedvio plan
kedvio setup
```

Choose tools and agents with Space and continue with Enter. Nothing is ticked at the start, and Kedvio lists what it will download before asking you to confirm. Esc leaves without changing anything.

Restart your agent afterwards so that it loads the new settings.

### Use a preset

| Preset        | What it sets up                                                                                                                                                  |
| :------------ | :--------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `recommended` | MarkItDown, Context7, Serena, RTK and Ponytail                                                                                                                   |
| `full`        | Those five and Codebase Memory, which runs its own background process                                                                                            |
| `focused`     | Installs everything but leaves Codebase Memory as the only active MCP server, turns on Codex guidance when Codex is included, and starts recording sizes locally |

```sh
kedvio plan --preset recommended --client codex
kedvio setup --preset recommended --client codex
```

Leave out `--client` to set up Claude Code, Codex and OpenCode together.

### Run it from a script

A script has to name what it wants and pass `--yes`. Preview with `--dry-run` first:

```sh
kedvio setup --tools context7,rtk --client opencode --dry-run --json
kedvio setup --tools context7,rtk --client opencode --yes --json
```

`--json` only changes the output format. It never counts as a yes.

## Check the result

```sh
kedvio status
kedvio doctor
```

`status` lists each tool and the agents it's on in. `doctor` looks for problems and prints the command that fixes each one.

## Next

- [Shorten command output](../guides/token-optimization.md). This is separate from setup and off until you enable it.
- [Record sizes and open the dashboard](../guides/dashboard.md).
- Read the page for your agent: [Claude Code](../clients/claude-code.md), [Codex](../clients/codex.md) or [OpenCode](../clients/opencode.md).
