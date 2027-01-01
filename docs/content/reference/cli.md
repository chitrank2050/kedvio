---
title: 'Commands'
seoTitle: 'Kedvio CLI reference'
description: 'Every Kedvio command, by what you want to do.'
slug: 'reference/cli'
---

These pages cover Kedvio 0.5.10. For the version you have, run `kedvio <command> --help`.

| To                                                          | Use                                                         |
| :---------------------------------------------------------- | :---------------------------------------------------------- |
| [Read less code](cli/read-code.md)                          | `outline`, `map`, `pack`                                    |
| [Install and look after tools](cli/set-up.md)               | `setup`, `tools`, `plan`, `update`, `rollback`, `uninstall` |
| [Find and fix problems](cli/check-and-repair.md)            | `doctor`, `repair`, `status`, `clients`, `inspect`          |
| [Connect agents and MCP servers](cli/mcp.md)                | `mcp`, `serve`                                              |
| [Shorten output and get it back](cli/output.md)             | `optimize`, `expand`, `artifacts`                           |
| [See sizes and token counts](cli/sizes.md)                  | `metrics`, `savings`, `dashboard`                           |
| [Suggest rules, or script Kedvio](cli/rules-and-scripts.md) | `learn`, `manage`, `licenses`, `benchmark`                  |

## In every command

- `--help`: Show the command's options.
- `--verbose`: Print debug messages to stderr. In MCP mode, this prints only worker process IDs.
- `--client`: Takes `claude`, `codex` or `opencode` unless its page says otherwise.

## Environment variables

| Variable                 | What it does                                                                                                        |
| :----------------------- | :------------------------------------------------------------------------------------------------------------------ |
| `KEDVIO_CLIENT`          | Agent name for metrics. If unset or empty, outline detects the agent and the RTK and MarkItDown hooks use `claude`. |
| `KEDVIO_ROOT`            | The full path of the folder for everything Kedvio stores. Default `~/Library/Application Support/Kedvio`            |
| `KEDVIO_INSTALL_DIR`     | Where the install and uninstall scripts put or look for the program. Default `~/.local/bin`                         |
| `KEDVIO_VERSION`         | The release the install script downloads. Default: the latest                                                       |
| `KEDVIO_NON_INTERACTIVE` | Set it to stop `kedvio metrics` from asking. `reset` and `prune` then need `--yes`                                  |
| `KEDVIO_METRICS_BIN`     | The `kedvio` program that hooks use to record sizes. Found automatically                                            |
| `KEDVIO_RTK_BIN`         | The `rtk` program that RTK's Claude Code hook uses. Default: Kedvio's own copy                                      |
