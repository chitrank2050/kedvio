<div align="center">
  <img src="assets/logo.svg" width="140" height="auto" alt="Kedvio Logo">
  <h1>Kedvio</h1>
  <p><strong>Context optimization control plane with a zero-daemon core.</strong></p>

  <p>
    <!-- Project Health & Status -->
    <a href="https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI&style=for-the-badge" alt="CI Status">
    </a>
    <img src="https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-black?style=for-the-badge" alt="Platform">
    <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-orange?style=for-the-badge" alt="License">
    <br/>
    <br/>
    <a href="https://ko-fi.com/D1D71U581P" target="_blank">
      <img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Buy me a coffee at ko-fi.com">
    </a>
  </p>

  <p>
    <a href="#quickstart"><b>Quickstart</b></a> •
    <a href="#opt-in-vs-automatic-safeguards"><b>Opt-In Matrix</b></a> •
    <a href="#command-directory"><b>Commands</b></a> •
    <a href="./docs/content/reference/cli.md"><b>CLI Reference</b></a> •
    <a href="./docs/README.md"><b>Documentation</b></a>
  </p>
</div>

![Kedvio workspace map and pack demo](assets/demo.gif)

---

**Kedvio** helps Claude Code, Codex, and OpenCode work with smaller, more useful context on macOS Apple Silicon. Use lexical symbol outlines, structural repository maps, and budgeted workspace packs immediately. Enable tool integrations, reversible output optimization, or local measurement when you need them.

> [!IMPORTANT]
> Ordinary Kedvio commands exit when their work finishes. Kedvio's optional stdio MCP server runs while its client session is attached. [Codebase Memory](docs/content/addons/codebase-memory.md) is a separate, explicit selection outside the recommended bundle and starts its own local daemon.

---

## Quickstart

### Install on Apple Silicon

Install the latest stable release:

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

The script verifies the release checksum and installs to `$HOME/.local/bin`. Add that directory to your `PATH` if needed.

### Try the core CLI

Run these from a repository you want to inspect:

```sh
kedvio map . --max-tokens 500
kedvio pack . --format json --max-tokens 12000
```

### Add integrations if you need them

Run `kedvio setup` to select tools and clients. Nothing is preselected. Run `kedvio doctor` to check the resulting configuration. Output optimization has its own opt-in; see the [full quickstart](docs/content/getting-started/quickstart.md) for setup and verification.

---

## Opt-In vs Automatic Safeguards

Top developer tools are transparent about what runs automatically versus what requires explicit user opt-in. Kedvio adheres to strict local-first, opt-in safeguards:

| Capability                         | Default State | Safeguards & Boundary                                                   | Command                   |
| :--------------------------------- | :------------ | :---------------------------------------------------------------------- | :------------------------ |
| **Tool & Client Management**       | **Opt-In**    | Explicit tool/client selection, required runtimes only, private backups | `kedvio setup`, `status`  |
| **Health & Integrity Audits**      | **On Demand** | Read-only checks; repairs are explicit                                  | `kedvio doctor`, `repair` |
| **Deterministic Workspace Output** | **On Demand** | Stable packing; no provider cache-hit guarantee                         | `kedvio pack`, `map`      |
| **Lexical Symbol Outlines**        | **On Demand** | Foreground surgical file reading; runs and exits immediately            | `kedvio outline <path>`   |
| **Interactive TUI Dashboard**      | **On Demand** | Foreground Ratatui UI; 0 background RAM after pressing `q`              | `kedvio dashboard`        |
| **MCP Schema Compacting**          | **Opt-In**    | Backup-backed restoration; later configuration drift is rejected        | `kedvio mcp compact`      |
| **Client Output Hooks**            | **Opt-In**    | Transient `PostToolUse` Bash hooks and proactive steering               | `kedvio optimize enable`  |
| **Local Metrics Recording**        | **Opt-In**    | Zero-trust local byte ledger; prompts, code, and keys are never logged  | `kedvio metrics enable`   |
| **Adaptive Failure Learning**      | **Opt-In**    | Pattern mining from git commits; requires confirmation or `--yes`       | `kedvio learn`            |
| **Local Performance Benchmarks**   | **Opt-In**    | Evaluates local disk and outline throughput                             | `kedvio benchmark`        |

---

## Command Directory

The [CLI Reference Manual](docs/content/reference/cli.md) describes command syntax, behavior and limits.

| Category                    | Available Subcommands                                                    | Documentation                                                                                    |
| :-------------------------- | :----------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------- |
| **Agent Setup & Discovery** | `kedvio setup` • `kedvio clients` • `kedvio tools` • `kedvio plan`       | [Setup Reference](docs/content/reference/cli.md#core-management-commands)                        |
| **Diagnostics & Health**    | `kedvio doctor` • `kedvio status` • `kedvio repair` • `kedvio benchmark` | [Diagnostics Reference](docs/content/reference/cli.md#core-management-commands)                  |
| **Module Maps**             | `kedvio map [DIR] --max-tokens 500`                                      | [Module Maps](docs/content/guides/module-maps.md)                                                |
| **Workspace Bundles**       | `kedvio pack [DIR] --max-tokens 32000 --format xml`                      | [Workspace Packing](docs/content/guides/workspace-packing.md)                                    |
| **Optimization & Outlines** | `kedvio optimize` • `kedvio outline` • `kedvio learn`                    | [Optimization Reference](docs/content/reference/cli.md#context-optimization--telemetry-commands) |
| **MCP Server Management**   | `kedvio mcp list` • `compact` • `uncompact` • `enable` • `disable`       | [MCP Addons Reference](docs/content/reference/cli.md#addon--mcp-management-commands)             |
| **Telemetry & Metrics**     | `kedvio dashboard` • `kedvio savings` • `kedvio metrics`                 | [Metrics Reference](docs/content/reference/cli.md#metrics--savings-commands)                     |
| **Output & Artifacts**      | `kedvio expand` • `kedvio artifacts list` • `artifacts prune`            | [Artifacts Reference](docs/content/reference/cli.md#context-optimization--telemetry-commands)    |
| **Lifecycle & Maintenance** | `kedvio update` • `kedvio rollback` • `kedvio uninstall`                 | [Lifecycle Reference](docs/content/reference/cli.md#maintenance--lifecycle-commands)             |

Explicitly opted-in Codex and Claude transcript accounting is available through `kedvio metrics transcripts`; see [counts, consent and limitations](docs/content/reference/transcripts.md).

---

## Safeguards & Privacy

- **Network use:** Kedvio does not upload local metrics as product analytics. Setup, updates and selected managed tools can use the network.
- **Local metrics:** When metrics are enabled, Kedvio records only aggregate byte numbers in a local ledger (`metrics.jsonl`). Prompts, documents, command arguments, and API keys never touch the ledger.
- **Format-Preserving Edits:** Configuration edits preserve existing comments, indentation, and custom keys using `toml_edit` and format-preserving JSON engines.
- **Config recovery:** Managed configuration mutations use backups and ownership receipts. Installs use staged verification and recovery; concurrent user edits can require manual resolution.

---

## Documentation

- [User documentation](docs/content/index.md)
- [CLI reference](docs/content/reference/cli.md)
- [Managed integrations](docs/content/addons/overview.md)
- [Storage and privacy](docs/content/concepts/storage-and-privacy.md)
- [Architecture](ARCHITECTURE.md)
- [Security policy](SECURITY.md)

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

<br/>

<p align="center">
  Developed with ❤️ by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
