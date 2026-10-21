# Security

Kedvio installs third-party tooling and edits client configuration on the user's machine. This document defines the security model and how to report vulnerabilities.

## Threat model

| Threat                                                       | Mitigation                                                                                                                                                   |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Malicious or tampered download                               | HTTPS for production sources, pinned versions, SHA-256 checksum from catalog; HTTP is limited to loopback fixtures                                           |
| Archive traversal (`../` in archive)                         | Staged extraction, reject paths that escape the staging root                                                                                                 |
| Malicious symlinks in archives                               | Symlinks validated; links pointing outside the staging root are rejected                                                                                     |
| Partial/corrupt install left behind                          | Transactional install with rollback; staging cleaned on exit                                                                                                 |
| Concurrent Kedvio runs corrupting state                      | File lock (`state/lock`) acquired for all mutating operations                                                                                                |
| Unbounded download                                           | Size limits and timeouts on all downloads                                                                                                                    |
| Remote code execution via installer                          | Kedvio never executes remote installation scripts                                                                                                            |
| Secrets leaking into logs                                    | Logs contain no tokens, API keys, or environment contents; paths are logged, contents are not                                                                |
| Drift detection reading user data                            | Doctor reads only Kedvio-owned entries and client config metadata, not document contents                                                                     |
| Savings ledger retaining user content                        | V2 metrics store aggregate counts and metadata only; prompts, documents, command arguments, and MCP payloads are excluded                                    |
| Metrics failure blocking agent work                          | Ledger writes are best effort and fail open; dashboard/reporting is offline and on demand                                                                    |
| Experimental output optimizer changing client-visible output | Disabled by default; one Claude Code Bash `PostToolUse` hook, bounded input, two-second timeout, no originals retained, and a direct no-replacement fallback |

## Supply chain

- Production downloads use HTTPS with TLS (rustls, OS trust store). Plain HTTP is
  accepted only for loopback fixtures; redirects from that boundary cannot target
  external plain HTTP hosts.
- Versions are pinned in `assets/catalog.toml`; there is no `latest`.
- Every artifact carries a SHA-256 checksum verified before staging.
- Tool versions are immutable on disk under `tools/<tool>/versions/<version>/`.
- Managed Python/Node runtimes are downloaded, checksummed, and stored under `runtimes/`; system runtimes are never used or modified.

## Filesystem safety

- Writes to client configs are idempotent, preserve unrelated user entries, and are backed up to `state/backups/` before mutation.
- Installs stage into `state/staging/` and move into place atomically; `tools/<tool>/current` is a symlink swapped atomically.
- Archive extraction rejects paths outside the staging root and symlinks that escape it.
- Download size and time limits are enforced.
- The file lock prevents two Kedvio processes from mutating state concurrently.

## Secrets

- Kedvio does not read, store, or log user API keys, tokens, or environment variables.
- Tool configurations written by Kedvio contain no secrets. Tools that require keys read them from their own native mechanisms (client-managed or environment-provided by the user).
- Log output must never contain secrets; treat any log line containing a credential as a bug.

## V2 metrics privacy

Savings metrics are disabled until the user runs `kedvio metrics enable`. When
enabled, Kedvio stores a `schema_version: 2` metrics envelope with aggregate
counts and metadata under its existing state directory. Byte counts describe
processing volume; Kedvio does not currently derive token estimates or claim
token savings. Raw prompts, documents, MCP payloads, command arguments, API
keys, and transcripts are not stored. `kedvio metrics disable` stops future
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
original tool result path. The adapter does not inspect MCP payloads, persist
original output, or send data to a service. Aggregate byte counts are sent to a
short-lived local recorder only when the separate metrics preference is
enabled; the write is best effort and may finish just after the hook exits.
Disable the optimizer with `kedvio optimize disable`.

`kedvio savings --include-rtk` is a separate, per-command opt-in. It invokes the
managed RTK binary for its aggregate JSON summary, labels its token figures as
estimates, and does not persist the summary in Kedvio's ledger or import RTK's
per-command history. RTK failures leave the local Kedvio report available.

## Runtime posture

- No daemon, no background process, no network listener after setup.
- No proxy or gateway in the runtime path; tools run directly under the client.
- Idle resource usage of Kedvio itself: 0.

## Vulnerability reporting

Please do **not** open a public issue for security vulnerabilities.

Report privately via GitHub Security Advisories:

1. Submit a confidential report at [GitHub Security Advisories](https://github.com/chitrank2050/kedvio/security/advisories/new).
2. Include: affected Kedvio version, minimal reproduction steps, and impact assessment.

We aim to acknowledge reports within 48 hours and coordinate fixes privately before publishing a security advisory and patched release.

## Security requirements checklist (V1)

- [x] HTTPS-only external downloads; loopback-only HTTP is reserved for local fixtures
- [x] SHA-256 verification of every downloaded release artifact and prebuilt binary
- [x] Pinned versions, no `latest`
- [x] Atomic writes for state, configs, and version switches
- [x] Archive traversal protection
- [x] Symlink validation in extraction
- [x] Download size limits and timeouts
- [x] No secrets in logs
- [x] No remote installation script execution
- [x] File lock for all mutating operations

Package-manager installs are resolved by exact package version and performed with
the package manager's own registry integrity checks. They are not represented as
archive SHA-256 receipts because Kedvio does not download a single immutable
package archive for those integrations. Release readiness must therefore keep the
package-manager and prebuilt-binary integrity policies distinct.
