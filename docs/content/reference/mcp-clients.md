---
title: 'Connect an editor'
seoTitle: 'Connect Kedvio to VS Code, Cursor and other editors'
description: 'Let an editor outline, map and pack files in folders you choose.'
slug: 'reference/mcp-clients'
---

Kedvio can give VS Code, Cursor and other editors the same tools it gives coding agents. Name the editor and the folder it may read:

```sh
kedvio mcp connect --client vscode --root ~/code/my-project
```

Reload the editor and approve the server there. It can then outline, map and pack files in that folder, but not change them or see other folders. Repeat `--root` for up to eight folders.

The editor stores the full path of your `kedvio` program, so run this from the installed copy and not a development build.

To check that the server starts, or to remove it:

```sh
kedvio mcp check kedvio --client vscode
kedvio mcp disconnect --client vscode
```

`check` can't tell whether the editor has loaded or approved the server. Ask the editor to use one of the tools to be sure.

## Editors and their settings files

| `--client`       | File in your home folder                                        |
| :--------------- | :-------------------------------------------------------------- |
| `vscode`         | `Library/Application Support/Code/User/mcp.json`                |
| `cursor`         | `.cursor/mcp.json`                                              |
| `antigravity`    | `.gemini/config/mcp_config.json`                                |
| `windsurf`       | `.codeium/windsurf/mcp_config.json`                             |
| `devin`          | `.config/devin/mcp_config.json`                                 |
| `claude-desktop` | `Library/Application Support/Claude/claude_desktop_config.json` |
| `claude`         | `.claude.json`                                                  |
| `codex`          | `.codex/config.toml`                                            |
| `opencode`       | `.config/opencode/opencode.json`                                |

Kedvio's tests cover the settings file and the protocol for all of these. The connection was also tried inside VS Code 1.144.0 and Antigravity IDE 2.5.5.

Kedvio always uses these paths. It doesn't look for custom profiles, remote workspaces, Insiders builds or a moved XDG folder.

**Windsurf and Devin** are separate. `windsurf` writes the older Cascade settings file, and `devin` writes the one Devin 3.11.238 uses. Check which file your version reads: the makers describe [Cascade](https://docs.devin.ai/desktop/cascade/mcp) and [Devin](https://docs.devin.ai/cli/extensibility/mcp/configuration).

## If it won't connect or disconnect

Kedvio keeps comments and other servers in the file, and won't overwrite or remove a `kedvio` entry you've changed. `kedvio mcp list` shows such an entry as customized. Delete it by hand and run `connect` again.

Don't edit the settings file while `connect` runs. Kedvio checks for changes just before it writes, but it can't stop an editor from saving at the same moment.

Kedvio copies the file before changing it. If your settings hold keys for other servers, so does the copy.
