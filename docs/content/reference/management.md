---
title: 'Reviewed changes'
seoTitle: 'Plan and apply changes with kedvio manage'
description: 'The versioned JSON interface the Mac app and scripts use to plan, review and apply changes.'
slug: 'reference/management'
---

This is the interface for programs. For everyday use, the ordinary commands do the same things.

`kedvio inspect --json` is a passive, versioned interface shared by terminal users and the Mac app. It does not launch clients, contact providers, refresh transcripts, enable collection or create Kedvio state directories.

Schema 1 identifies the running executable, compiled version and selected state root, then reports supported client mechanisms independently. A matching version string is not a substitute for checking advertised schemas. Unix cores advertising `management_schema: 1` support the reviewed operations described below. A null schema means that executable has no management contract; an empty `supported_actions` list must not be treated as an enabled control.

## Configuration and activity

The optimizer mechanisms are Claude Code's Bash output hook, Codex managed guidance and the OpenCode output plugin. Inspection compares expected content and owned receipts where that mechanism uses receipts. It reports `not_configured`, `configured`, `drifted` or `unavailable`; these describe configuration only. The shared optimizer enablement marker is reported separately as `enabled`, with null when it cannot be safely inspected.

`activity` remains null because these registrations do not establish attributed execution. In particular, Codex guidance does not prove the agent followed it. Missing, malformed, linked, inaccessible or oversized files do not become a healthy configuration claim. Inspection is bounded and does not print configuration bodies or private receipt contents.

Ordinary recording and Claude/Codex transcript consent remain independent of configuration. Status is `not_enabled`, `enabled`, `disabled` where the source distinguishes it, or `unavailable`. No raw source transcripts are inspected. Existing aggregate cache reports continue to own counts, coverage and freshness semantics; this interface adds no fabricated daily, session or per-client savings attribution.

For human-readable inspection, run `kedvio inspect` or `kedvio optimize status`. Both use the same inspection implementation. Existing explicit configuration commands remain available; inspect itself applies nothing.

## Reviewed management operations

Generate a plan, inspect its action, client, executable, root and exact affected paths, then apply only its opaque ID:

```sh
kedvio manage plan --action enable-optimizer --client codex --json
kedvio manage apply --id <reviewed-id> --json
kedvio manage operation --id <reviewed-id> --json
kedvio manage cancel --id <reviewed-id> --json
```

Supported targets are `claude`, `codex` and `opencode`. `disable-optimizer` removes only the selected verified owned mechanism. The direct CLI equivalent is `kedvio optimize disable --client codex`; omitting `--client` retains the explicit legacy global-disable route. Each mechanism's inspection controls which reviewed actions are available.

Client setup plans require explicit `--tools <ID,...>` or `--preset recommended` selection. Machine requests use the corresponding `tools` or `preset` field; missing/invalid selection is rejected before creating management state. Selection is bound into the reviewed plan. Migrate older unattended setup requests that relied on an implicit all-tool bundle. Unselected installed tools are retained. The explicit `manage apply --id <reviewed-id>` action already confirms that reviewed plan; `--json` supplies no additional consent. The direct `setup` path separately requires `--yes` for unattended application.

Plans expire after fifteen minutes and are authenticated in private core storage. Apply revalidates the selected home, root, executable and configuration fingerprints under the same core mutation lock used by management. Changes after preview require a new plan; arbitrary edited plan JSON is not accepted. Preview output contains effect descriptions, not existing configuration or backup contents. Backups are private.

A completed replay returns its recorded result without repeating effects or overwriting later user edits. An interrupted running operation requires inspection/recovery rather than automatic replay. Statuses distinguish pending, running, completed, cancelled and partial; a failed verification never becomes success. Cancellation prevents work not yet started, while a commit already in progress can finish and must be reported truthfully. Tool, installation and integration operations do not enable metrics or transcript collection; the independent measurement actions below require their own explicit review.

Additional advertised actions share the same plan/apply boundary:

- `install-core --seed /absolute/trusted/kedvio --expected-sha256 HASH` copies the running seed to `ROOT/bin/kedvio` after hash/capability checks. Private staging and authenticated ownership prevent replacement of an unmanaged binary. App-bundle and staging roots are rejected. A bundled/staging executable may review bootstrap only; ordinary reviewed management requires a durable executable. Removing the app leaves this core intact.
- `link-terminal --destination /absolute/HOME/.local/bin/kedvio` explicitly links the owned durable core. Existing unmanaged destinations are preserved; PATH and other installations are unchanged.
- `setup-client --client CLIENT` reviews existing catalog installers, network effects, configuration paths and private backups. Claude/Codex recipes additionally require `--client-executable /absolute/trusted/client`; its canonical entrypoint hash is bound before downloads. Native marketplace plugins are not version-pinned and can partially complete in the client store. Setup checks cancellation/deadline between steps; native plugin child commands additionally check cancellation while running, cap captured output and have a 120-second command limit. Stopping such a child can leave partial plugin-store changes, so inspect the client before retrying. Other in-progress installer commits can finish. Shell-metacharacter home/root paths are rejected for this action because existing shell templates interpolate those paths.
- `connect-mcp --client CLIENT --workspace-root /absolute/workspace` accepts one to eight explicit read-only workspace grants and optional repeated `--artifact-id ID` grants. `disconnect-mcp` removes only a verified owned entry. Targets are `claude`, `codex`, `opencode`, `vscode` and `antigravity`. These are global client entries using the existing scoped server, not project-local configuration or native-client qualification.

Inspection exposes MCP configuration separately from optimizer mechanisms, along with bounded authenticated recent operation results. Neither configuration nor completed setup proves live invocation or authentication. A typed failure renders a controlled JSON error with `--json`; diagnostic logs use stderr. Interrupted or partial operations retain committed step IDs and backup evidence rather than claiming rollback.

### Update installed tools

Use `kedvio manage query --kind tools --json` for inventory. If `kedvio inspect --json` advertises `update-all` in `management_actions`, review and apply a batch:

```sh
kedvio manage plan --action update-all --json
kedvio manage apply --id <reviewed-id> --json
```

The preview's `tools` array lists exact catalogue pins and marks each tool `ready` or `skipped` with a reason. Only managed, already installed tools with a newer embedded pin and intact existing registrations qualify. Missing tools, disabled integrations, and client-owned plugins are skipped. Planning records a private, expiring review; it does not download or install tools.

Apply reports per-tool `updated`, `skipped`, or `failed` results. Changes after review can cause a skip. This includes shared client files changed by an earlier tool in the batch; review again to update any remaining tools. An earlier successful update is not rolled back when another tool fails. Read `manage operation --id <reviewed-id> --json` for the persisted result. Use `update-tool` for a review with explicitly selected clients. `update-tool` and `repair-tool` leave an MCP tool off for a selected client where it is switched off; `install-tool` switches it on.

## Measurement and artifact contracts

Passive reports use `kedvio manage query --kind measurement-settings|storage --json`. Their schema-1 envelope binds `kind`, `executable`, `root` and `data`. These queries neither create state/locks nor open transcript sources. Measurement settings retain independent output, Claude and Codex consent, history and aggregate coverage. A source path is remembered only after an explicit source action, in authenticated private management preferences bound to the selected home and consent; legacy source paths are not inferred.

All mutations use the same fifteen-minute plan/apply boundary:

- `set-output-recording --enabled true|false` changes only future local output recording. It preserves existing observations and independent transcript consent.
- `enable-transcript-accounting --client claude|codex --source-root /absolute/source --history existing|new` grants separate provider consent. Existing history adds no counts until explicit refresh. New history performs bounded baselining of existing source files and usage identities, then counts only subsequent eligible observations.
- `refresh-transcript-accounting --client claude|codex --source-root /absolute/source` reads one bounded slice from the previously consented root. Disabled consent refuses refresh before probing that source. `disable-transcript-accounting --client CLIENT` stops ingestion and preserves observations.
- `reset-measurements --target output|claude|codex` clears only the selected observations, preserving consent and original source logs. Transcript resets retain history, source checkpoints and bounded excluded response identities so old responses cannot be counted again. They do not free that identity-capacity limit. This differs from the legacy transcript reset command, which deletes the complete consent snapshot. `--include-rtk` is explicitly unavailable: the existing RTK history reset path has no verified ownership/result contract. Settings expose that limitation. The reviewed management reset leaves RTK history alone; the separate [CLI metrics reset](cli.md#kedvio-metrics) has an explicit `--all` option.
- `prune-measurements --before TIMESTAMP` removes output observations before a normalized RFC 3339 or Unix-second cutoff. Output reset/prune recheck the reviewed ledger while holding its existing writer lock; a concurrent new observation requires a new review.
- `prune-artifacts --days N --max-mb N` reviews exact active-store candidates. New/replaced entries require a fresh review. Apply moves selected files into a private per-operation recovery backup, records committed files and preserves measurements/source data. This removes artifacts from the active store, **does not reclaim backup disk space**, and creates no background cleanup job.

Explicit artifact preview uses `manage query --kind artifact --artifact-id ID --json`. IDs are exact SHA-256 identifiers or unambiguous hexadecimal prefixes of at least eight characters. Discovery is bounded to 65,536 directory entries, rejects linked/non-regular content, verifies the content hash and returns at most 1 MiB of UTF-8 content inside the bounded query envelope. Missing, ambiguous or oversized artifacts produce controlled errors. Storage summaries expose counts/bytes, the default limits, the chosen limits (`retentionDays`, `maxMb`; null when the limits file is damaged), their allowed ranges and whether automatic cleanup is active, never artifact contents.

## Explicit Context tasks

`manage query --kind outline --path /absolute/file --json` returns a lexical outline. `--kind map --workspace /absolute/workspace --max-tokens 500` returns a conservative import-based file map: PageRank ranks files, not symbol calls. Both return schema/kind/content/estimated-token/warning fields. Credential patterns are screened before deriving source results; this is bounded detection, not a no-secret guarantee. Native content is capped at 1 MiB. Native Map additionally caps source reads at eight MiB and 4,096 visited entries; larger jobs can use the ordinary CLI. Those ordinary traversal defaults are unchanged.

`--kind learn-preview --workspace /absolute/workspace --target /absolute/workspace/AGENTS.md --commit-count 50` analyzes at most 200 local commit subjects and 20 artifacts from the explicitly selected state, with eight MiB aggregate input. Git lazy fetch and transports are disabled; unavailable history becomes an explicit warning. This manual task retains an authenticated, fifteen-minute generated-rule snapshot in private core storage, and leaves the instruction file unchanged. It is not a launch/refresh report.

Apply only selected generated IDs using `manage plan --action apply-learned-rules --snapshot-id ID --rule-id RULE --json`, then the usual opaque Apply. The core revalidates workspace and target identity/content, selection and expiry. It retains a private backup and updates the existing managed block through shared instruction helpers, preserving surrounding instructions and ordinary permission bits. New targets use no-replace publication; existing targets use atomic exchange and verification. Detected races restore the concurrent version when safely identifiable; uncertain recovery retains both versions for inspection. Arbitrary replacement text is not an accepted request.

`--kind benchmark --json` returns named local sample counts and timings using the ordinary command, hook, optimizer and ledger benchmark fixtures. Unsupported local dependencies produce unavailable rows, never invented timings. Inputs and state are synthetic and temporary; no provider request is made. Native query deadlines are 30 seconds for source/guideline tasks and 120 seconds for benchmark, using the shared bounded process/cancellation runner. These are explicit work tasks, not periodic measurement collection.
