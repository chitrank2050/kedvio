---
title: 'Ponytail'
seoTitle: 'Install the Ponytail plugin with Kedvio'
description: 'A plugin for Claude Code and Codex that asks the agent to write less code.'
slug: 'tools/ponytail'
---

[Ponytail](https://github.com/DietrichGebert/ponytail) is a plugin that asks an agent to reuse existing code and make smaller changes. It's guidance, so keep running your usual tests and linters. It works with Claude Code and Codex, not OpenCode.

## Set up Ponytail

```text
kedvio setup --tools ponytail --client claude
```

Kedvio installs it through the agent's own plugin system. Restart the agent and look at its plugin list to confirm that it loaded.

## If it disappears

`kedvio status` and `kedvio doctor` read the agent's plugin files, so they notice when Ponytail was removed or switched off there. To put it back:

```text
kedvio repair --tool ponytail
```

## Remove it

In the app, open the tool's row in **Tools** and choose **Remove**. In the terminal, use your agent's own plugin commands.
