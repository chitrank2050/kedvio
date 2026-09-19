# Security

Kedvio installs third-party tooling and edits client configuration on the user's machine. This document defines the security model and how to report vulnerabilities.

## Threat model

| Threat | Mitigation |
|---|---|
| Malicious or tampered download | HTTPS only, pinned versions, SHA-256 checksum from catalog |
| Archive traversal (`../` in archive) | Staged extraction, reject paths that escape the staging root |
| Malicious symlinks in archives | Symlinks validated; links pointing outside the staging root are rejected |
| Partial/corrupt install left behind | Transactional install with rollback; staging cleaned on exit |
| Concurrent Kedvio runs corrupting state | File lock (`state/lock`) acquired for all mutating operations |
| Unbounded download | Size limits and timeouts on all downloads |
| Remote code execution via installer | Kedvio never executes remote installation scripts |
| Secrets leaking into logs | Logs contain no tokens, API keys, or environment contents; paths are logged, contents are not |
| Drift detection reading user data | Doctor reads only Kedvio-owned entries and client config metadata, not document contents |

## Supply chain

- All downloads over HTTPS with TLS (rustls, OS trust store).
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

## Runtime posture

- No daemon, no background process, no network listener after setup.
- No proxy or gateway in the runtime path; tools run directly under the client.
- Idle resource usage of Kedvio itself: 0.

## Vulnerability reporting

Please do **not** open a public issue for security vulnerabilities.

Report privately:

1. Email: <security contact — set before release>
2. Include: affected Kedvio version, minimal reproduction, and impact assessment.

We aim to acknowledge reports within 48 hours and to release fixes in a point release as soon as they are ready.

## Security requirements checklist (V1)

- [ ] HTTPS-only downloads
- [ ] SHA-256 verification of every artifact
- [ ] Pinned versions, no `latest`
- [ ] Atomic writes for state, configs, and version switches
- [ ] Archive traversal protection
- [ ] Symlink validation in extraction
- [ ] Download size limits and timeouts
- [ ] No secrets in logs
- [ ] No remote installation script execution
- [ ] File lock for all mutating operations
