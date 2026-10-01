# Ponytail Plugin Integration Guide

Ponytail is an automated structural syntax and code-formatting assistant plugin developed for AI coding environments.

---

## Overview

Ponytail integrates directly into agent client toolchains (Claude Code and Codex CLI) to provide:
- **Syntax validation:** Verifies code blocks before applying multi-file edits.
- **Formatting conformance:** Ensures agent-generated diffs adhere to repository style guidelines without running separate formatting passes.
- **Token reduction:** Prevents syntax retry loops by catching syntax errors before test execution.

---

## Management with Kedvio

Ponytail is registered in the Kedvio tool catalog as a marketplace plugin (not an stdio MCP server). It is configured automatically during client setup:

```bash
# Install and register Ponytail during client setup
kedvio setup --client claude
kedvio setup --client codex

# Verify tool catalog status
kedvio tools
kedvio doctor
```
