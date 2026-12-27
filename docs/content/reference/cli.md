---
title: 'Commands'
seoTitle: 'Kedvio CLI reference'
description: 'Every Kedvio command and option, with its default.'
slug: 'reference/cli'
---

This page covers Kedvio 0.5.5. For the version you have, run `kedvio <command> --help`.

| To                               | Use                                                         |
| :------------------------------- | :---------------------------------------------------------- |
| Read less code                   | `outline`, `map`, `pack`                                    |
| Install and look after tools     | `setup`, `tools`, `plan`, `update`, `rollback`, `uninstall` |
| Find and fix problems            | `doctor`, `repair`, `status`, `clients`, `inspect`          |
| Connect agents and MCP servers   | `mcp`, `serve`                                              |
| Shorten output and get it back   | `optimize`, `expand`, `artifacts`                           |
| See sizes and token counts       | `metrics`, `savings`, `dashboard`                           |
| Suggest rules for your agent     | `learn`                                                     |
| Script Kedvio, or test its speed | `manage`, `benchmark`                                       |

Every command accepts `--verbose`, which prints debug messages to stderr, and `--help`. `--client` takes `claude`, `codex` or `opencode` unless noted.

## Read code

### `kedvio outline <PATH>`

Lists what a source file declares, with line numbers. See [Outlines](../guides/symbol-outlines.md).

```sh
kedvio outline path/to/file.rs
```

- `--types-only`: Only types, structs, enums and interfaces.
- `--json`: Print JSON.

### `kedvio map [DIR]`

Lists the files that the rest of a folder depends on most. See [Maps](../guides/module-maps.md).

```sh
kedvio map . --max-tokens 1000
```

- `--max-tokens <N>`: Largest estimated size of the map. Default 500.
- `--focus <FILE>`: Put this file and its neighbours first. Repeatable.
- `--max-file-size <BYTES>`: Leave out larger source files. Default 1,048,576.
- `--json`: Print JSON.

### `kedvio pack [DIR]`

Puts a folder in one document, with recognised keys and passwords masked. See [Packs](../guides/workspace-packing.md).

```sh
kedvio pack path/to/folder --max-tokens 32000 --output context.xml
```

- `--output`, `-o <FILE>`: Where to write it. Default: print it.
- `--format <xml|markdown|json>`: Default `xml`.
- `--max-tokens <N>`: Largest estimated size. Source files become outlines until it fits. If it can't fit, nothing is written.
- `--include <PATTERN>`, `--exclude <PATTERN>`: Choose files by `.gitignore`-style pattern. Repeatable.
- `--changed-since <COMMIT>`: Only tracked files changed since a local commit. Run it from the root of the repository.
- `--max-file-size <BYTES>`: Skip the contents of larger files. Default 1,048,576.
- `--explain`: Print what would be included, as JSON, without the contents.
- `--no-redact`: Don't mask anything.

## Set up

### `kedvio setup`

Installs the tools you choose and connects them to the agents you choose. In a terminal it asks for both, lists the downloads with their sizes, and waits for you to confirm. Tools you installed earlier stay.

```sh
kedvio setup
kedvio setup --tools context7,rtk --client claude --dry-run
```

- `--tools <ID,...>`: Tools to install, by the names in `kedvio tools --json`.
- `--preset <NAME>`: A ready-made choice instead of `--tools`. See below.
- `--client <CLIENT>`: Set up only this agent. Default: every agent the tool supports.
- `--dry-run`: Show what would happen.
- `--yes`, `-y`: Don't ask. Needs `--tools` or `--preset`.
- `--json`: Print one JSON document. It doesn't imply `--yes`. With `full` or `focused` it only works together with `--dry-run`.
- `--compact`: Also run `mcp compact` for the chosen agents.

| Preset        | What it sets up                                                                                                              |
| :------------ | :--------------------------------------------------------------------------------------------------------------------------- |
| `recommended` | Every tool except Codebase Memory                                                                                            |
| `full`        | Every tool, including Codebase Memory and its background process                                                             |
| `focused`     | Every tool, with Codebase Memory as the only active MCP server. Also turns on recording and, for Codex, reading instructions |

If RTK or MarkItDown is already installed and its Claude Code hook has gone missing, choosing it again puts the hook back.

### `kedvio tools`

Lists the tools Kedvio can install, with their versions. It works offline. `--json` adds which agents each one supports and which version you have.

### `kedvio plan`

Shows what a preset would install. Nothing is changed.

- `--preset <recommended|full|focused>`: Default `recommended`.
- `--client <CLIENT>`: Only this agent.
- `--json`: Print JSON.

### `kedvio update [TOOL]`

Updates one tool, or all of them except Ponytail, to the versions your copy of Kedvio knows. Name Ponytail to update it.

```sh
kedvio update serena
```

- `--check`, `-c`: Only look for a newer release of Kedvio itself.

It touches only the agents a tool is already set up for. A server you switched off stays off. If Kedvio can't tell which agents a tool belongs to, it stops and asks you to run `setup`.

### `kedvio rollback [TOOL]`

Goes back to a tool's older version. Name the tool: without a name, Kedvio picks one that has an older version, which may not be the one you updated last.

### `kedvio uninstall`

Removes the tools, their settings and Kedvio's data. [What it changes](../getting-started/what-it-changes.md#uninstall) lists what stays.

```sh
kedvio uninstall --dry-run
```

- `--keep-cache`: Keep the cache, recorded sizes, transcript counts, saved outputs, your Context7 key and the settings copies in `management/`.
- `--purge`: Also delete the `kedvio` program.
- `--yes`, `-y`: Don't ask. Without `--purge`, the program stays.
- `--dry-run`: Show what would go.

## Check and repair

### `kedvio doctor`

Checks installed tools, hooks and agent settings, and says how to fix what's wrong. It changes nothing.

```sh
kedvio doctor
```

- `--json`: Print JSON.

**Issues** are faults, each with a command or a note on fixing it by hand. **Advisories** (`ℹ`) are things you changed or that Kedvio couldn't confirm, and need no repair. In JSON their `kind` is `UserModified` or `Unverified`.

If you switched off a Claude Code or Codex server with `kedvio mcp disable`, `doctor` lists it as off, and `repair` won't bring it back. An entry you deleted by hand counts as missing.

### `kedvio repair`

Puts back missing hooks, hook scripts, agent settings and `PATH` entries. It leaves entries you edited alone. It can also sort an agent's MCP servers by name, without making a copy, and it deletes saved outputs past your limits. `--dry-run` shows this first. If a tool's own files are gone, use `kedvio update <tool>`.

- `--tool <ID>`: Repair only this tool. `metrics` repairs a damaged record of sizes.
- `--dry-run`: Show what would be done.
- `--yes`, `-y`: Don't ask. Needed when there is no terminal.

### `kedvio status`

Lists the installed tools and where each one is on, off or missing. `○` means off everywhere, and `!` means something needs a look. `--json` prints the same.

### `kedvio clients`

Lists the three agents with their versions. `version unknown` means Kedvio couldn't run that agent's command within 5 seconds.

### `kedvio inspect`

Shows which `kedvio` you're running, its data folder, and what is configured. It doesn't start any agent, and it can't tell whether a configured feature is being used. `--json` adds more detail.

## MCP servers

### `kedvio mcp`

`kedvio addon` is another name for it.

- `connect --client <CLIENT> --root <DIR>`: Let an agent or editor read a folder through Kedvio. Repeat `--root` for up to eight. See [Let your agent use it](../getting-started/using-with-your-agent.md) and [Connect an editor](mcp-clients.md).
- `disconnect --client <CLIENT>`: Undo that.
- `check <kedvio|context7> --client <CLIENT>`: Start the server and list its tools. For Context7, `--online` also does one lookup.
- `auth context7 --client <CLIENT>`: Save a Context7 API key. `--api-key-stdin` reads it from a pipe. See [Context7](../addons/context7.md#add-an-api-key).
- `list [--json]`: Show each server and whether it's on for each agent.
- `enable <TOOL> [--client <CLIENT>]`, `disable <TOOL> [--client <CLIENT>]`: Switch Context7, Serena or Codebase Memory on or off. It stays installed.

```sh
kedvio mcp disable serena --client claude
```

### `kedvio mcp compact`

Shortens tool descriptions written into an agent's settings file. Most setups have none, because servers send their descriptions when they start, and Kedvio can't shorten those. Codex's file is never changed. This is an experiment, and whether it saves tokens hasn't been measured.

- `--client <CLIENT>`: Only this agent.
- `--aggressive`: Remove descriptions of tools as well as of their parameters.

`kedvio mcp uncompact` puts the old settings back. If you've edited the file since, it stops and keeps both versions for you to compare. Uncompact before switching to or from `--aggressive`. Files named `.kedvio-compact-recovery-*` are full copies of your settings, and you can delete them once the agent is closed.

### `kedvio serve --mcp --root <DIR>`

The server that agents and editors start. See [MCP server](mcp-server.md).

## Command output

### `kedvio optimize`

Shortens command output for Claude Code and OpenCode, and adds reading instructions for Codex. See [Shorten command output](../guides/token-optimization.md).

- `enable --client <CLIENT>`: Turn it on for one agent.
- `disable [--client <CLIENT>]`: Turn it off for one agent, or for all. Saved outputs stay.
- `status`: Show what is set up for each agent.

### `kedvio expand <ID>`

Prints the original of a shortened output.

```sh
kedvio expand 847817e1437e --head 25
```

- `--head <N>`, `--tail <N>`: Only the first or last lines.
- `--meta`: The agent, time and size instead of the text.

### `kedvio artifacts`

- `list [--json]`: List the saved outputs.
- `limits [--days <1-90>] [--max-mb <10-500>]`: Show or change how long they're kept. Default 7 days and 50 MB.
- `prune [--days <N>] [--max-mb <MB>]`: Delete old ones now. `--days 0` deletes all of them.

## Sizes and token counts

### `kedvio metrics`

- `enable`, `disable`, `status`: Turn the recording of sizes on or off, or check it.
- `prune --before <TIME> [--yes]`: Delete records from before a time such as `2026-12-01T00:00:00Z`.
- `reset [--yes] [--all]`: Delete all records. `--all` also clears RTK's totals.
- `tool-calls enable --client <claude|codex>`: Record the server, tool, size and failures of MCP calls. Needs `metrics enable`. Codex also asks you to [approve the hook](../clients/codex.md#record-mcp-calls).
- `tool-calls disable [--client <claude|codex>]`, `tool-calls status [--json]`: Stop, or check.
- `transcripts`: Read token counts from transcripts. See [Transcripts](transcripts.md).

### `kedvio savings`

Reports the recorded sizes. See [See the sizes](../guides/dashboard.md).

```sh
kedvio savings --client claude --since 2026-12-01T00:00:00Z
```

- `--client`, `--source`, `--tool`, `--category`: Count only matching records. A category is a kind of command, such as `cargo` or `git`.
- `--since <TIME>`, `--until <TIME>`: Limit the period.
- `--include-rtk`: Add RTK's own totals.
- `--include-rtk-commands`: List the commands RTK handled, by name only. Those it leaves out of its totals because they were very large are marked.
- `--cost-per-million <USD>`: Price per million input tokens. Default 3.
- `--cache`: Show prompt-cache use from [transcripts](transcripts.md#see-the-results) instead. `--cache-root` refreshes the counts first, and `--cache-pricing` uses your own prices.
- `--watch`, `-w`: Open the dashboard.
- `--json`: Print JSON. `ledger_skipped_lines` appears if damaged records were left out.

### `kedvio dashboard`

Shows the same in a live view. See [its keys](../guides/dashboard.md#watch-it-live).

- `--interval-ms <MS>`: How often it refreshes. Default 1000.
- `--cost-per-million <USD>`: Default 3.

## Everything else

### `kedvio learn`

Suggests rules for `AGENTS.md` or `CLAUDE.md` from recent commit subjects and saved outputs. See [Suggest rules](../guides/adaptive-learning.md).

- `--commits <N>`: How many commits to read. Default 20.
- `--target <PATH>`: The file to add rules to, at most 1 MiB.
- `--dry-run`: Only print the rules.
- `--yes`, `-y`: Add them without asking.

### `kedvio manage`

A versioned JSON interface for programs, used by the Mac app. A program makes a plan, shows it to you, and applies it by its ID. The [maintainer notes](https://github.com/chitrank2050/kedvio/blob/main/docs/development/management-interface.md) describe it.

### `kedvio benchmark`

Measures how fast Kedvio's own hooks and commands run on your Mac. It works offline with made-up data.

## Environment variables

| Variable                 | What it does                                                                    | Default                                |
| :----------------------- | :------------------------------------------------------------------------------ | :------------------------------------- |
| `KEDVIO_ROOT`            | The folder for everything Kedvio stores. Must be a full path                    | `~/Library/Application Support/Kedvio` |
| `KEDVIO_INSTALL_DIR`     | Where the install and uninstall scripts put or look for the program             | `~/.local/bin`                         |
| `KEDVIO_VERSION`         | The release the install script downloads                                        | The latest                             |
| `KEDVIO_NON_INTERACTIVE` | Set to stop `kedvio metrics` from asking. `reset` and `prune` then need `--yes` | Unset                                  |
| `KEDVIO_METRICS_BIN`     | The `kedvio` program that hooks use to record sizes                             | Found automatically                    |
| `KEDVIO_RTK_BIN`         | The `rtk` program that RTK's Claude Code hook uses                              | Kedvio's own copy                      |
