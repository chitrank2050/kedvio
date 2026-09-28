# Kedvio Documentation

Welcome to the Kedvio documentation. Kedvio is a zero-daemon context optimization control plane for AI coding agents on macOS Apple Silicon. It manages tools, registers transient hooks, and slashes prompt and tool output tokens for Claude Code, Codex, and OpenCode.

> **New here?** Start with the [Quickstart Guide](getting-started/quickstart.md) to install Kedvio and configure your first client in minutes.

---

## Getting Started

- [Quickstart Guide](getting-started/quickstart.md) — Install Kedvio, configure agents, and run your first optimization.

## Context Optimization & Telemetry

- [CLI Reference Manual](reference/cli.md) — Reference for all 19 subcommands including `dashboard`, `outline`, `learn`, `expand`, `artifacts`, and `mcp compact`.
- [Addons & Context Economy](addons/overview.md) — Dynamic MCP tool toggling and schema minification strategies.
- [RTK Shell Compression](addons/rtk.md) — Shell command output repetition folding and token reduction.
- [Serena Code Navigation](addons/serena.md) — Deep semantic LSP navigation vs. lightweight `kedvio outline`.

## Client Guides

Each guide covers how Kedvio configures the client, which files it manages, and how to customize the integration.

- [Claude Code Integration](clients/claude-code.md) — MCP tools, transient `PostToolUse` Bash optimizer, TOON array compacting, and reversible breadcrumbs.
- [OpenCode & Local Models](clients/opencode.md) — Local model tuning (Qwen 27B), output folding plugin, and outline-based surgical file reads.
- [Codex CLI Setup](clients/codex.md) — TOML configuration, managed instruction sequences, and prompt cache alignment.

## Reference & Operations

- [CLI Reference Manual](reference/cli.md) — All subcommands, options, exit codes, and environment variables.
- [Troubleshooting & Diagnostics](troubleshooting.md) — Diagnosing health issues, repairing drifted configs, and recovering artifacts.

## Architecture & Engineering Invariants

These documents explain how Kedvio functions under the hood and its architectural constraints.

- [Architecture & Design Invariants](../ARCHITECTURE.md) — Zero-daemon design, module structure, and control plane vs. runtime plane.
- [Security Model & Threat Boundaries](../SECURITY.md) — Threat model, zero-trust metrics, and supply chain safeguards.
- [Contributing Guidelines](../CONTRIBUTING.md) — Development workflow, quality gates, and code standards.
- [Strategic Roadmap](../ROADMAP.md) — Planned post-public features, cross-platform support, and packaging.

## Development & Maintainers

- [Local Cargo Workflow](development/local-cargo.md) — Building, running, and installing from a local Git checkout.
- [Maintainer Release Runbook](release/maintainer-runbook.md) — Creating, verifying, and recovering releases.
- [Live Acceptance Testing](release/live-acceptance.md) — Acceptance testing procedures on clean hardware.
