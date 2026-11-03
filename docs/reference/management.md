# Core inspection and optional native management

`kedvio inspect --json` is a passive, versioned interface shared by terminal users and the optional Mac app. It does not launch clients, contact providers, refresh transcripts, enable collection or create Kedvio state directories.

Schema 1 identifies the running executable, compiled version and selected state root, then reports supported client mechanisms independently. A matching version string is not a substitute for checking advertised schemas. Unix cores advertising `management_schema: 1` support the reviewed operations described below. A null schema means that executable has no management contract; an empty `supported_actions` list must not be treated as an enabled control.

## Configuration and activity

The initial mechanisms are Claude Code's Bash output hook, Codex managed guidance and the OpenCode output plugin. Inspection compares expected content and owned receipts where that mechanism uses receipts. It reports `not_configured`, `configured`, `drifted` or `unavailable`; these describe configuration only. The shared optimizer enablement marker is reported separately as `enabled`, with null when it cannot be safely inspected.

`activity` remains null because these registrations do not establish attributed execution. In particular, Codex guidance does not prove the agent followed it. Missing, malformed, linked, inaccessible or oversized files do not become a healthy configuration claim. Inspection is bounded and does not print configuration bodies or private receipt contents.

Ordinary recording and Claude/Codex transcript consent remain independent of configuration. Status is `not_enabled`, `enabled`, `disabled` where the source distinguishes it, or `unavailable`. No raw source transcripts are inspected. Existing aggregate cache reports continue to own counts, coverage and freshness semantics; this interface adds no fabricated daily, session or per-client savings attribution.

For human-readable inspection, run `kedvio inspect` or `kedvio optimize status`. Both use the same inspection implementation. Existing explicit configuration commands remain available; inspect itself applies nothing.

## Reviewed optimizer operations

Generate a plan, inspect its action, client, executable, root and exact affected paths, then apply only its opaque ID:

```sh
kedvio manage plan --action enable-optimizer --client codex --json
kedvio manage apply --id <reviewed-id> --json
kedvio manage operation --id <reviewed-id> --json
kedvio manage cancel --id <reviewed-id> --json
```

Supported targets are `claude`, `codex` and `opencode`. `disable-optimizer` removes only the selected verified owned mechanism. The direct CLI equivalent is `kedvio optimize disable --client codex`; omitting `--client` retains the explicit legacy global-disable route. Each mechanism's inspection controls which reviewed actions are available.

Plans expire after fifteen minutes and are authenticated in private core storage. Apply revalidates the selected home, root, executable and configuration fingerprints under the same core mutation lock used by management. Changes after preview require a new plan; arbitrary edited plan JSON is not accepted. Preview output contains effect descriptions, not existing configuration or backup contents. Backups are private.

A completed replay returns its recorded result without repeating effects or overwriting later user edits. An interrupted running operation requires inspection/recovery rather than automatic replay. Statuses distinguish pending, running, completed, cancelled and partial; a failed verification never becomes success. Cancellation prevents work not yet started, while a commit already in progress can finish and must be reported truthfully. Core operations do not enable metrics or transcript collection.

Only optimizer actions are currently advertised. Durable bootstrap, terminal linking, broader reviewed setup and the revised native controls are still being implemented; their unsupported controls must not be shown as ready.

## Native app boundary

The app remains opt-in. CLI-only onboarding remains supported, and the revised native control-center implementation is being delivered in PR #31 for v0.4.0. The app must consume machine contracts rather than scrape human text or edit client configurations. See [the design](../plans/v0.4/mac-companion-design.md) and [implementation plan](../plans/v0.4/mac-companion-implementation.md) for management/bootstrap work not yet advertised by this command.
