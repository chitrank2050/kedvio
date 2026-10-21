# v0.4.0 contract review

Status: proposed design for human review. No transcript reader, MCP server, client compatibility or SDK adoption is implemented by this PR. This consolidates and supersedes the earlier unmerged `codex/v0.4-contracts` proposal; that branch is preserved as research history.

## Intent and scope

The feature names are **Prompt-cache telemetry** and **Headless, client-launched stdio MCP server**. Telemetry reports observed provider usage; it does not inspect internal KV-cache state. Headless means no graphical interface, while client-launched describes process ownership and lifetime.

Observe provider-reported prompt-cache activity from explicitly approved local logs, and expose Kedvio's existing context tools through a client-launched stdio process. These are separate implementation and review units. Provider cache observations do not prove hardware KV-cache behavior, billing completeness or savings caused by Kedvio.

v0.3.2 is the published baseline. Original-format pack data, lexical outlines, approximate module maps and estimated token budgets remain unchanged. TOON/AST adoption is outside this milestone. Existing compression savings remain available and labeled according to their measured/estimated inputs.

## Consent, ingestion and state

- Transcript ingestion is separately opt-in; ordinary metrics consent, MCP setup and tool calls do not enable it. Proposed controls extend `metrics enable/disable/reset` with `--transcripts`, preserving existing behavior without that flag. Enable requires an explicit history choice and displays the selected client roots. Disable stops reads without deleting aggregates; reset confirms deletion of transcript-derived state only, never source logs or ordinary metrics.
- `savings --cache` may perform a bounded refresh only while transcript consent is enabled, then reports its coverage/backlog. The dashboard reads aggregate snapshots; it does not scan transcripts on every repaint. Disabled reporting performs no transcript reads. No daemon, hook instrumentation, network collection or private-session reads are introduced during development/testing.
- Persist only validated aggregate counts, controlled client/model labels (unknown labels collapse to unknown) and private operational metadata needed for consent, checkpoints and deduplication. Original paths/IDs, prompts, messages, command arguments and credentials must not enter aggregate exports, diagnostics or metric observations. Operational source/event identities use a private keyed digest rather than a predictable unkeyed path hash. Identity secrets are never exported. Bounded transient parsing buffers may contain source bytes; discard them after selective extraction and never include malformed-line excerpts in diagnostics.
- State lives under the existing platform-aware `KedvioPaths` root, respecting `KEDVIO_ROOT`; do not hardcode a Linux state path on macOS. Use private owned locations, reject symlinks/non-regular state files, and provide no shared temporary fallback.
- Totals, checkpoints, cumulative baselines and deduplication commit in one versioned atomic snapshot under a writer lock. Failed writes preserve the prior valid snapshot. A post-replacement durability failure requires reloading actual state before retry; atomic rename alone is not a power-loss durability promise. Unknown/corrupt schemas or missing identity secrets preserve existing state and require explicit recovery/reset rather than silent re-import.
- Bound discovery, bytes read, retained record size, parse depth, work per invocation and persisted state. Freeze numeric defaults and exhaustion behavior in the ingestion implementation plan after a representative fixture probe. Oversized lines must be discarded through their terminator without interpreting a suffix as another record; partial tails remain uncommitted. Caps report skipped work/backlog, never silent completion.
- Repeated observations, retries and copies must not inflate totals. Rotation, truncation, same-inode rewrites, counter decreases and fork/resume inheritance require supported identities or an explicit uncertain segment. Never claim exactly-once accounting for arbitrary concurrent rewrites. Capacity exhaustion stops ingestion without evicting identities and subsequently recounting history.
- Ingestion failures leave coding-client execution unaffected. Explicit cache commands expose unavailable/incomplete/error status without leaking source content; fail-open hooks do not justify silently reporting fabricated cache data.

## Accounting and reporting

Each production adapter requires a pinned client/schema reference and reviewed fixtures for its on-disk envelope. API documentation and synthetic arithmetic fixtures alone are not evidence of live transcript compatibility. Tests use invented fixtures or explicitly approved sanitized exports; never implicitly inspect private session directories.

| Observation                      | Normalization contract                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Claude API-shaped usage          | Total input = ordinary input + cache reads + cache writes. Deduplicate supported completed message usage; conflicting repeated identities are excluded and surfaced as incomplete coverage. The transcript envelope still needs independent evidence.                                                                                                                             |
| Codex candidate cumulative usage | Input includes cached input. Supported cumulative counters contribute checked monotonic deltas, not repeatedly summed totals or a mixture of total/last usage. Establish the first baseline from a supported original-session start; inherited or regressed counters remain uncertain until safely baselined. Display-oriented `total_tokens` overrides are not a billing source. |
| Missing/invalid fields           | Unknown cache reads/writes remain null, distinct from known zero. Reject negative/overflow/contradictory counts. Reasoning/output subtotals are not added twice. Unsupported records affect coverage instead of inventing counts.                                                                                                                                                 |
| Cache-read share                 | Known reads divided by corresponding known total input. Mixed coverage uses its own covered denominator and a partial label. Empty/zero-denominator observations are unavailable; positive known input with zero reads is 0%. This is token share, not request hit rate.                                                                                                          |

Reports identify the observed interval, client/schema coverage, skipped/uncertain segments, backlog and refresh status. Incremental scans report observation windows honestly; they do not promise complete historical or live billing coverage.

Counts work without pricing. Dollar estimates require an explicit offline profile with provider/model, currency USD, effective date, ordinary-input/cache-read/cache-write rates and applicable TTL/tier assumptions. Existing `--cost-per-million` retains its compression-report meaning; one ordinary-input rate cannot price cache activity.

For eligible counts, compare all-input-at-ordinary-rate against observed ordinary/read/write input costs. Preserve negative net cache estimates. Missing model, write/TTL/tier evidence or rates makes money unavailable unless explicit user assumptions are displayed in text and JSON. Use checked fixed-point/decimal arithmetic. Do not infer subscription quota or invoice savings, or add provider estimates to overlapping Kedvio compression savings.

## MCP lifecycle and access

`kedvio serve --mcp` is explicitly launched by a client and stays attached only for its session. It consumes memory while active. No HTTP/socket listener, proxy, detached service or installed background process is allowed.

Prefer a maintained Rust MCP SDK to a handwritten protocol stack. Before adoption, an isolated probe must pin its version/features, build on Rust 1.88, verify licenses/advisories and measure dependency count, stripped binary size, startup and active memory. Test bounded framing, negotiation and process shutdown rather than assuming SDK defaults provide them. No product dependency or MSRV change belongs to this contract PR.

The reviewed `2025-11-25` specification is a conformance candidate, not a claim of latest-version or universal client support. Freeze the actual negotiated version allowlist with the SDK probe and client matrix before server implementation. Unsupported combinations must not advertise capabilities they cannot provide.

- Stdout contains only newline-delimited MCP JSON-RPC messages, including protocol/tool error responses; diagnostics use sanitized stderr. Preserve request IDs, distinguish protocol errors from known-tool execution errors, and never answer notifications as requests. Honor initialization and advertise only supported capabilities.
- Bound input frames before allocation, queue/concurrency, file reads, traversal and the complete encoded response. Freeze and test numeric limits in the server implementation plan. Limit/budget failures are explicit; never truncate a successful result silently. Pack/map token estimates and MCP response-byte limits are separate constraints.
- EOF, cancellation, broken stdout and termination must stop admission and active work. Cancellation must reach synchronous traversal, graph building and rendering; moving work to a blocking task does not cancel it. Require process-level deadline tests with active tools before claiming bounded shutdown.
- Startup requires explicit approved workspace roots; absence fails closed. Editor cwd, client root notifications and model arguments do not grant access. Enforce containment at actual file access, reject symlink components/non-regular files, and test concurrent path replacement. Canonicalizing a string once is insufficient evidence of safe access.
- Expose outline, pack and map through scoped builders rather than stdout-printing CLI wrappers. No output-file writes, shell execution, network fetches or model-controlled redaction bypass. Redact supported credential patterns before outlines/graph extraction and verify final representations; coverage remains targeted, not a zero-leak promise. Errors must not reveal private paths or arguments.
- Expand requires explicit process-start grants for exact full artifact IDs, separate from workspace-root grants. No prefix enumeration or artifact listing. Validate the owned artifact store and apply the same redaction/output bounds. Without artifact grants, omit expand from `tools/list`; four-tool support does not grant automatic access to historical command output.

## Client setup and acceptance

Cursor, Windsurf, VS Code and Claude Desktop remain the v0.4 target matrix. Claude Desktop already has an adapter; the other three require verified client-specific paths/schemas and adapter work. All writes use `ClientAdapter`, format-preserving utilities, backups, receipts, verification and rollback. Setup stores an absolute executable and approved roots, preserves customized entries, and never silently enables ingestion.

Each supported client needs a recorded handshake, tool invocation, lifecycle and configuration rollback test against an exact client version. Installation alone, a generic stdio test or a successful probe does not establish that an already-running client reloaded configuration or granted access. Unsupported/unverified clients remain explicitly unclaimed.

## Evidence gates before completion

| Review unit                | Evidence required before its implementation can be accepted                                                                                                                                                                                                    |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Transcript ingestion       | Pinned envelope provenance; production-adapter arithmetic; replay/copy/rotation/truncation/fork tests; partial/oversized records; bounded/fair scans; concurrent writers and crash-boundary recovery; content sentinels absent from state, exports and errors. |
| Reports/pricing            | Unknown versus zero and mixed denominators; filters/intervals matching stored precision; negative estimates; missing rates/TTL/model handling; existing savings compatibility.                                                                                 |
| MCP tools                  | Pinned SDK/protocol and measured costs; malformed/oversized framing; stdout purity; notification/error semantics; cancellation/EOF deadlines; all-tool root escape, symlink/race, redaction, artifact-grant and encoded-response-limit tests.                  |
| Client integration/release | Versioned acceptance for all four clients, config conflict/rollback tests, documented limitations, full Rust quality gates, published artifact/version/checksum verification. No public-distribution change.                                                   |

## Reviewed references and limits

- [Claude usage accounting](https://platform.claude.com/docs/en/build-with-claude/prompt-caching) defines API categories, not Claude Code transcript compatibility.
- [Codex protocol source](https://github.com/openai/codex/blob/main/codex-rs/protocol/src/protocol.rs) and [usage presentation](https://github.com/openai/codex/blob/main/codex-rs/tui/src/token_usage.rs) motivate candidate cumulative accounting. Rolling source is not a pinned production adapter or an on-disk compatibility guarantee.
- MCP [lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), [stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) and [tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) define the conformance candidate. Exact SDK/client compatibility still requires the probes above.
