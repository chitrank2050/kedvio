# Security

Kedvio installs tools made by others and edits your agents' settings. This page explains how it does that safely and how to report a problem. To report one, go to [Vulnerability reporting](#vulnerability-reporting); please don't open a public issue.

## Threat model

| Threat                                                       | Mitigation                                                                                                                                                |
| ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Malicious or tampered download                               | HTTPS for production sources, pinned versions, SHA-256 checksum from catalog; HTTP is limited to loopback fixtures                                        |
| Archive traversal (`../` in archive)                         | Staged extraction, reject paths that escape the staging root                                                                                              |
| Malicious symlinks in archives                               | Symlinks validated; links pointing outside the staging root are rejected                                                                                  |
| Partial/corrupt install left behind                          | Transactional install with rollback; staging cleaned on exit                                                                                              |
| Concurrent Kedvio runs corrupting state                      | File lock (`lock`) for installs and agent settings, a separate one for recorded sizes, and atomic writes                                                  |
| Unbounded download                                           | Size limits and timeouts on everything `kedvio` downloads                                                                                                 |
| Remote code execution via installer                          | `kedvio` never runs remote installation scripts. The install line in the README does run one; read it first if you prefer                                 |
| Secrets leaking into logs                                    | Logs contain no tokens, API keys, or environment contents; paths are logged, contents are not                                                             |
| Drift detection reading user data                            | Doctor reads only Kedvio-owned entries and client config metadata, not document contents                                                                  |
| Savings ledger retaining user content                        | Metrics store aggregate counts and metadata only; prompts, documents, command arguments, and MCP payloads are excluded                                    |
| Metrics failure blocking agent work                          | Ledger writes are best effort and fail open; dashboard/reporting is offline and on demand                                                                 |
| Experimental output optimizer changing client-visible output | Disabled by default; bounded client-specific transformations retain local originals for recovery; storage failure leaves original client output unchanged |

## Supply chain

- Production downloads use HTTPS with TLS (rustls, OS trust store). Plain HTTP is
  accepted only for loopback fixtures; redirects from that boundary cannot target
  external plain HTTP hosts.
- Versions are pinned in `assets/catalog.toml`; there is no `latest`.
- Downloaded release archives and prebuilt binaries carry a SHA-256 checksum verified before staging. Package-manager integrations use the distinct integrity policy below.
- Tool versions live under `tools/<tool>/versions/<version>/`; repair can replace a damaged installation after verification.
- Managed Python/Node runtimes are downloaded, checksummed, and stored under `runtimes/`; system runtimes are never used or modified.

## Filesystem safety

- Writes to client configs are idempotent, preserve unrelated user entries, and are copied before mutation, to `receipts/`, `management/backups/` or a `.kedvio-backup` file beside the original. The exception is `kedvio repair`, which can sort MCP servers by name without a copy.
- Downloaded archives are unpacked in `staging/` and moved into place atomically. Python tools are installed straight into their own version folder; `tools/<tool>/current` is a symlink swapped atomically.
- Archive extraction rejects paths outside the staging root and symlinks that escape it.
- Download size and time limits are enforced.
- The file lock prevents two Kedvio processes from mutating state concurrently.

## Secrets

- Ordinary setup does not collect prompts or tool output. Installation state, ownership receipts and configuration backups support management and recovery; backups can contain credentials already present in a user configuration.
- Output retention belongs to the separately enabled optimizer, not aggregate metrics. Originals can contain sensitive output. New optimizer artifacts omit tool-command metadata; older artifacts may retain it. Omitting metadata does not redact command text printed in stdout. Disabling the optimizer stops future processing without deleting existing artifacts, and stops their automatic deletion; delete them explicitly then with `kedvio artifacts prune --days 0`. While it is on, saving an original deletes those past the limits in `kedvio artifacts limits` (7 days and 50 MB unless changed).
- Context7 authentication reads a key from a hidden prompt or standard input, and can store the validated credential locally in `credentials/context7.env` (private directory and file). Other managed tools and clients have their own credential mechanisms and privacy boundaries.
- Log output must never contain secrets; treat any log line containing a credential as a bug.

## Metrics privacy

Savings metrics are off until the user runs `kedvio metrics enable`, or sets up
with `--preset focused`, which turns them on. When enabled, Kedvio stores a `schema_version: 2` metrics envelope with aggregate
counts and metadata under its existing state directory. Byte counts describe
processing volume. Reports turn them into token estimates at four bytes per token,
labelled as estimates. Raw prompts, documents, MCP payloads, command arguments, API
keys, and transcripts are not stored. MCP tool-call recording is a second opt-in per client
(`kedvio metrics tool-calls enable --client claude|codex`). It adds a `PostToolUse`
hook for `mcp__*` tools that stores the server and tool names, the response's
text size, the reported duration and whether the call failed; it never stores
tool arguments or response content, never writes to the hook's output and does
nothing while metrics recording is disabled. `kedvio metrics disable` stops future
writes and keeps existing events; `kedvio metrics reset` deletes stored events
after confirmation, and `kedvio metrics prune --before` removes older events.
The MarkItDown hook starts its recorder only when the opt-in marker exists and
uses a one-second watchdog; accounting cannot delay its response. On a recorder
failure or timeout, it makes one additional bounded, aggregate-only attempt to
record the outcome while consent remains enabled. That outcome is best effort if
the ledger itself is unavailable. Hooks continue if metrics cannot be recorded.
Future schema migrations operate on a copy and
replace the ledger atomically only after successful validation;
unknown fields are preserved and unsupported future versions remain read-only.
A corrupt or incompatible ledger is reported or rebuilt without affecting
client execution.

## Experimental output optimization

The Claude Code Bash output optimizer is disabled until explicitly enabled with
`kedvio optimize enable --client claude`. It folds consecutive identical stdout
lines and replaces them with a repetition count, which is intentionally a
lossy display transformation. Input is limited to 256 KiB and the Claude hook
timeout is two seconds. Unsupported, malformed, oversized, timed-out, or
non-reducing cases do not provide replacement output, leaving the client on its
original tool result path. Successful transformations persist original stdout
locally before returning replacement output, without copying the tool command into
new artifact metadata. Older metadata remains readable and is not silently purged.
Storage failure
leaves the original client output unchanged. The Claude adapter handles Bash
results, not arbitrary MCP payloads, and does not upload them to a service.
OpenCode has a separate opt-in plugin with a bounded core helper; Codex uses
managed guidance rather than enforced output interception. Artifact retrieval can
disclose original content to the requesting client; scoped MCP expansion requires
separate exact-artifact grants. Aggregate byte counts are sent to a
short-lived local recorder only when the separate metrics preference is
enabled; the write is best effort and may finish just after the hook exits.
Disable the optimizer with `kedvio optimize disable`; this retains existing
artifacts. Metrics and per-client transcript-ingestion consent are separate
preferences. Transcript ingestion reads approved local logs and stores bounded
aggregate/checkpoint metadata, not raw transcripts. See [storage and privacy](https://docs.kedvio.chitrankagnihotri.com/concepts/storage-and-privacy)
and [transcript consent](https://docs.kedvio.chitrankagnihotri.com/agents/transcripts).

`kedvio savings --include-rtk` is a separate, per-command opt-in. It invokes the
managed RTK binary for its aggregate JSON summary, labels its token figures as
estimates, and does not import RTK's per-command history into Kedvio. The dashboard
also shows RTK aggregates.

`kedvio savings --include-rtk-commands` is a second, separate opt-in. It opens RTK's
local command database read-only (`RTK_DB_PATH`, else RTK's configured or default
location, and on macOS Kedvio's private Codex sandbox database) and reports each
command within `--since`/`--until` as a label, its time, duration and RTK's token
estimates. Labels come only from fixed lists of common developer programs and their
subcommands (for example `git push`, `cargo test`); any other program is `other` and
any other second word is dropped, so arguments, script or alias names, file names,
project paths and the command text are never output. Nothing from the database is
stored. A closed database is read without creating files beside it; while RTK holds a
write-ahead log open, the reader uses RTK's existing shared-memory file. A symlinked
database is not followed, and an unreadable one leaves the rest of the report
available. On macOS, a separate local checkpoint can retain
sandbox RTK totals; it is not part of the Kedvio event ledger. RTK failures
leave the local Kedvio report available.

## Runtime posture

- Ordinary core commands exit after completion. Kedvio core installs no detached daemon or HTTP/socket listener. Codebase Memory is a third-party exception. It starts its own background process, is left out of the recommended preset, and is only installed when you choose it or the `full` or `focused` preset. Optional local metric recorders are short-lived; an explicitly client-launched stdio MCP child stays active for its session and consumes memory until shutdown.
- No proxy or gateway in the runtime path; tools run directly under the client.
- Managed directories and language environments isolate installations, not operating-system permissions. Third-party tools run with the permissions of their launching client/process.
- Setup and updates can download tools. Managed tools and coding clients retain their own network behavior; Kedvio does not upload local metrics as product analytics.

## Vulnerability reporting

Please do **not** open a public issue for security vulnerabilities.

Report privately via GitHub Security Advisories:

1. Submit a confidential report at [GitHub Security Advisories](https://github.com/chitrank2050/kedvio/security/advisories/new).
2. Include: affected Kedvio version, minimal reproduction steps, and impact assessment.

We aim to acknowledge reports within 48 hours and coordinate fixes privately before publishing a security advisory and patched release.

## Security requirements

- [x] HTTPS-only external downloads; loopback-only HTTP is reserved for local fixtures
- [x] SHA-256 verification of every downloaded release artifact and prebuilt binary
- [x] Pinned versions, no `latest`
- [x] Atomic writes for state, configs, and version switches
- [x] Archive traversal protection
- [x] Symlink validation in extraction
- [x] Download size limits and timeouts
- [x] No secrets in logs
- [x] No remote installation scripts run by `kedvio`
- [x] File locks for installs, agent settings and recorded sizes

Package-manager installs are resolved by exact package version and performed with
the package manager's own registry integrity checks. They are not represented as
archive SHA-256 receipts because Kedvio does not download a single immutable
package archive for those integrations. For
the versions Kedvio ships, the tool and every package it depends on are pinned by hash in
`assets/locks`, which `scripts/update-tool-locks.sh` writes: npm installs them from
its lock file, and pip with `--require-hashes`. A pip constraint or a private package index
that rules out one of these versions makes the install fail. A tool version without a bundled list falls back
to its declared ranges, so a new release of a dependency could arrive with that install.
npm runs without install scripts, and pip takes built packages only, except `proxy_tools`,
which Serena needs and which is published as source. The two kinds of check are therefore
described separately.
