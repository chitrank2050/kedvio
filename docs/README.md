# Kedvio Documentation

Welcome to the Kedvio documentation. Kedvio is a control plane for AI coding agent tooling — it installs and manages MCP servers, hooks, and plugins for Claude Code, Codex, and OpenCode on macOS Apple Silicon.

> **New here?** Start with the [Quickstart](getting-started/quickstart.md) to go from zero to running in a few minutes.

---

## Getting started

- [Quickstart](getting-started/quickstart.md) — Install Kedvio and set up your first agent client.

## Client guides

Each guide covers how Kedvio configures the client, which files it manages, and how to customize the integration.

- [Claude Code](clients/claude-code.md) — MCP tools, workspace guidelines, hooks, and output folding.
- [OpenCode](clients/opencode.md) — Local model tuning, Serena profile pruning, and plugin setup.
- [Codex CLI](clients/codex.md) — TOML config, workspace instructions, and RTK integration.

## Addons

Addons are optional MCP servers and tools that Kedvio can install and manage. Toggle them on or off to control how much of your context window they consume.

- [Overview](addons/overview.md) — Why and how to manage addons dynamically.
- [Serena](addons/serena.md) — LSP-based code navigation via MCP.
- [RTK](addons/rtk.md) — Shell command output compression.

## Reference

- [CLI reference](reference/cli.md) — All subcommands, flags, and environment variables.
- [Troubleshooting](troubleshooting.md) — Diagnosing health issues, recovering configs, and repairing drift.

## Design and internals

These documents explain how Kedvio works under the hood and how to contribute.

- [Architecture](../ARCHITECTURE.md) — Module structure, design goals, and control plane vs. runtime plane.
- [Security model](../SECURITY.md) — Threat model, supply chain policy, and privacy guarantees.
- [Contributing](../CONTRIBUTING.md) — Development workflow, code style, and testing requirements.
- [Roadmap](../ROADMAP.md) — Planned post-public features, visual branding, and ecosystem distribution.

## Development

- [Local Cargo workflow](development/local-cargo.md) — Building, running, and installing from a Git checkout.

## Release

- [Maintainer runbook](release/maintainer-runbook.md) — Creating, verifying, and recovering releases.
- [Live acceptance](release/live-acceptance.md) — Manual acceptance testing procedure on clean hardware.
- [Changelog](../CHANGELOG.md) — Release history and list of notable changes.

## Archive

- [V1 Implementation Plan](archive/PLAN-v1-completed.md) — Completed V1 architecture and acceptance history.
- [V2 Implementation Plan](archive/PLAN-v2-completed.md) — Completed V2 metrics, ledger, and optimization milestones.

