---
title: "Ponytail Plugin Integration Guide"
description: "Ponytail Plugin Integration Guide usage, behavior and limits for the Kedvio CLI."
slug: "addons/ponytail"
---

Ponytail is an optional Claude Code and Codex plugin that encourages agents to reuse existing code and make smaller changes. It is not a compiler, formatter, or linter. Keep running your project's normal checks.

## Install with Kedvio

Preview an explicit selection, then apply it for your client:

```bash
kedvio setup --tools ponytail --client claude --dry-run
kedvio setup --tools ponytail --client claude
kedvio doctor
```

Use `--client codex` for Codex. Reload the client and check its plugin list to confirm it loaded Ponytail. Kedvio uses the native marketplace; the client owns the installed plugin version. The catalogue recipe version does not verify which plugin version the client loaded.

`kedvio status` and `kedvio doctor` read each client's own plugin files, so they show when the plugin was removed or switched off there. To put a removed plugin back, run `kedvio repair --tool ponytail`.
