---
title: 'Check and repair'
seoTitle: 'Kedvio commands: check and repair'
description: 'Find out what is wrong with a setup, and put it right.'
slug: 'reference/cli/check-and-repair'
---

## doctor

`kedvio doctor` checks installed tools, hooks and agent settings, and says how to fix what's wrong. It can create Kedvio's storage folders and restrict access to their owner.

```text
kedvio doctor
```

- `--json`: Print JSON.

A successful exit means the checks finished. To check installation health in a script, use `kedvio doctor --json` and check the issues, excluding advisories.

**Issues** are faults, each with a command or a note on fixing it by hand. **Advisories** (`ℹ`) are things you changed or that Kedvio couldn't confirm, and need no repair. In JSON their `kind` is `UserModified` or `Unverified`.

If you switched off a Claude Code or Codex server with `kedvio mcp disable`, `doctor` lists it as off, and `repair` won't bring it back. An entry you deleted by hand counts as missing.

## repair

`kedvio repair` puts back missing hooks, hook scripts, agent settings and `PATH` entries. It leaves entries you edited alone. It can also sort an agent's MCP servers by name, after copying the file to Kedvio's `backups` folder, and it deletes saved outputs past your limits. `--dry-run` shows this first. If a tool's own folder is gone, use `kedvio update <tool>`.

- `--tool <ID>`: Repair only this tool. `metrics` repairs a damaged record of sizes.
- `--dry-run`: Show what would be done.
- `--yes`, `-y`: Don't ask. Needed when there is no terminal.

## status

`kedvio status` lists the installed tools and where each one is on, off or missing. `○` means off everywhere, and `!` means something needs a look. `--json` prints the same.

## clients

`kedvio clients` lists the three agents with their versions. `version unknown` means Kedvio couldn't run that agent's command within 5 seconds.

## inspect

`kedvio inspect` shows which `kedvio` you're running, its data folder, and what is configured. It doesn't start any agent, and it can't tell whether a configured feature is being used. `--json` adds more detail.
