# Core inspection and optional native management

`kedvio inspect --json` is a passive, versioned interface shared by terminal users and the optional Mac app. It does not launch clients, contact providers, refresh transcripts, enable collection or create Kedvio state directories.

Schema 1 identifies the running executable, compiled version and selected state root, then reports supported client mechanisms independently. A matching version string is not a substitute for checking advertised schemas. `management_schema: null` means reviewed plan/apply is not yet available in that executable; an empty `supported_actions` list must not be treated as an enabled control.

## Configuration and activity

The initial mechanisms are Claude Code's Bash output hook, Codex managed guidance and the OpenCode output plugin. Inspection compares expected content and owned receipts where that mechanism uses receipts. It reports `not_configured`, `configured`, `drifted` or `unavailable`; these describe configuration only. The shared optimizer enablement marker is reported separately as `enabled`, with null when it cannot be safely inspected.

`activity` remains null because these registrations do not establish attributed execution. In particular, Codex guidance does not prove the agent followed it. Missing, malformed, linked, inaccessible or oversized files do not become a healthy configuration claim. Inspection is bounded and does not print configuration bodies or private receipt contents.

Ordinary recording and Claude/Codex transcript consent remain independent of configuration. Status is `not_enabled`, `enabled`, `disabled` where the source distinguishes it, or `unavailable`. No raw source transcripts are inspected. Existing aggregate cache reports continue to own counts, coverage and freshness semantics; this interface adds no fabricated daily, session or per-client savings attribution.

For human-readable inspection, run `kedvio inspect` or `kedvio optimize status`. Both use the same inspection implementation. Existing explicit configuration commands remain available; inspect itself applies nothing.

## Native app boundary

The app remains opt-in. CLI-only onboarding remains supported, and the revised native control-center implementation is being delivered in PR #31 for v0.4.0. The app must consume machine contracts rather than scrape human text or edit client configurations. See [the design](../plans/v0.4/mac-companion-design.md) and [implementation plan](../plans/v0.4/mac-companion-implementation.md) for management/bootstrap work not yet advertised by this command.
