# Core inspection and optional native management

`kedvio inspect --json` is a passive, versioned interface shared by terminal users and the optional Mac app. It does not launch clients, contact providers, refresh transcripts, enable collection or create Kedvio state directories.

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

Plans expire after fifteen minutes and are authenticated in private core storage. Apply revalidates the selected home, root, executable and configuration fingerprints under the same core mutation lock used by management. Changes after preview require a new plan; arbitrary edited plan JSON is not accepted. Preview output contains effect descriptions, not existing configuration or backup contents. Backups are private.

A completed replay returns its recorded result without repeating effects or overwriting later user edits. An interrupted running operation requires inspection/recovery rather than automatic replay. Statuses distinguish pending, running, completed, cancelled and partial; a failed verification never becomes success. Cancellation prevents work not yet started, while a commit already in progress can finish and must be reported truthfully. Core operations do not enable metrics or transcript collection.

Additional advertised actions share the same plan/apply boundary:

- `install-core --seed /absolute/trusted/kedvio --expected-sha256 HASH` copies the running seed to `ROOT/bin/kedvio` after hash/capability checks. Private staging and authenticated ownership prevent replacement of an unmanaged binary. App-bundle and staging roots are rejected. A bundled/staging executable may review bootstrap only; ordinary reviewed management requires a durable executable. Removing the app leaves this core intact.
- `link-terminal --destination /absolute/HOME/.local/bin/kedvio` explicitly links the owned durable core. Existing unmanaged destinations are preserved; PATH and other installations are unchanged.
- `setup-client --client CLIENT` reviews existing catalog installers, network effects, configuration paths and private backups. Claude/Codex recipes additionally require `--client-executable /absolute/trusted/client`; its canonical entrypoint hash is bound before downloads. Native marketplace plugins are not version-pinned and can partially complete in the client store. Setup checks cancellation/deadline between steps; native plugin child commands additionally check cancellation while running, cap captured output and have a 120-second command limit. Stopping such a child can leave partial plugin-store changes, so inspect the client before retrying. Other in-progress installer commits can finish. Shell-metacharacter home/root paths are rejected for this action because existing shell templates interpolate those paths.
- `connect-mcp --client CLIENT --workspace-root /absolute/workspace` accepts one to eight explicit read-only workspace grants and optional repeated `--artifact-id ID` grants. `disconnect-mcp` removes only a verified owned entry. Targets are `claude`, `codex`, `opencode`, `vscode` and `antigravity`. These are global client entries using the existing scoped server, not project-local configuration or native-client qualification.

Inspection exposes MCP configuration separately from optimizer mechanisms, along with bounded authenticated recent operation results. Neither configuration nor completed setup proves live invocation or authentication. A typed failure renders a controlled JSON error with `--json`; diagnostic logs use stderr. Interrupted or partial operations retain committed step IDs and backup evidence rather than claiming rollback.

## Native app boundary

The app remains opt-in. CLI-only onboarding remains supported, and the native control-center implementation is delivered in PR #31 for v0.4.0, with acceptance limits recorded separately. The app must consume machine contracts rather than scrape human text or edit client configurations. See [the design](../plans/v0.4/mac-companion-design.md) and [implementation plan](../plans/v0.4/mac-companion-implementation.md) and [acceptance evidence](../evaluations/mac-companion/native-acceptance.md) for implemented scope and remaining qualification gates.
