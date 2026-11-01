# Scoped MCP client integration

This implements the approved client-setup contract after the server PR. Continue in the existing checkout on a dedicated feature branch. Keep versions and CHANGELOG pipeline-owned; public distribution remains held.

## Contract

Add explicit `mcp connect --client <id> --root <dir>...`, `mcp disconnect --client <id>` and `mcp check kedvio --client <id>`. Connect stores the absolute currently running executable and explicit roots; no cwd grant, artifact-history grant, telemetry consent or editor trust approval is inferred. Check executes only a receipt-verified Kedvio entry, negotiates the supported protocol and lists tools; it does not claim that an editor reloaded configuration.

Support the four planned configuration targets (Cursor, legacy Windsurf Cascade, VS Code user profile and Claude Desktop), preserving existing CLI-client behavior. New editor adapters implement ClientAdapter and use the shared JSON utilities; VS Code uses `servers` and explicit `type: stdio`, unlike `mcpServers` clients. Preserve comments, formatting and unrelated keys; reject malformed/ambiguous document shapes. Existing customized/external entries must not be overwritten or executed. Back up before writes, verify/retry changes and retain receipt authority for safe removal. Scope setup to one explicitly selected client at a time.

Current vendor documentation differentiates legacy Windsurf Cascade from Devin Local; do not silently apply the former schema to the latter. Do not extend ordinary catalog setup/detection to these editors in this change.

## Implementation and verification

1. Add a maintained JSONC syntax-tree editing utility and editor ClientAdapter implementations; tests cover formatting/comments, raw extra-field drift, duplicate keys, receipt loss, idempotence, backups, malformed input and safe disconnect.
2. Add scoped connect/disconnect and a bounded receipt-verified handshake check. Tests use synthetic homes and roots, missing/invalid grants, external entries, configuration round trips and the installed server.
3. Run all Rust gates and dependency checks. Install to a new isolated prefix on this Mac; verify binary provenance, configuration and protocol checks for all adapters. Probe available actual clients only with separate synthetic profiles/configuration, preserving real settings. Record exact versions and distinguish configuration/protocol evidence from actual editor tool invocation; missing clients/auth/interactive reload gates remain pending.
4. Review the whole branch, fix important findings with regression tests, and publish one feature PR with multiple coherent code commits. Do not mark Task 2.4 or v0.4.0 complete without the full real-client matrix and official-artifact acceptance.

## Implementation rulings and review

The independent review reproduced three gaps in reusing older adapters: unknown fields were discarded during ownership checks, malformed Desktop containers could be normalized destructively, and a failed Desktop receipt write left an unmanaged entry. The scoped path now uses one strict adapter implementation for all seven client dialects, with complete logical-entry receipts and shape checks before any write. Ordinary catalog adapters/receipts are unchanged. Review regressions demonstrate rejection of raw extra fields, malformed documents and unusable receipt destinations without destructive edits.

JSONC editing uses pinned MIT `jsonc-parser` 0.34.0 with CST and serde-json support (one additional lockfile package), rather than implementing a new tokenizer. It builds on Rust 1.88. Parser defaults permit JSON5, so the utility explicitly disables those extensions, rejects duplicate decoded keys, bounds files to 1 MiB and validates a maximum syntax depth of 64. TOML edits reuse existing helpers, with complete logical TOML values retained for ownership checks.

Scoped setup serializes its same-client writers and verifies/retries observed document races; ordinary catalog operations and unrelated editors do not participate in that scoped lock. This does not promise atomic compare-and-swap with arbitrary external writers or a crash-atomic two-file config/receipt transaction. Unowned crash residue fails closed and backups remain available.

The original RTK baseline summary reported 535 passing tests and two ignored but returned a nonzero wrapper status with an unavailable recall store. Final verification retains raw cargo output and checks its actual exit status, instead of accepting that summary as a successful baseline gate.

Native acceptance exposed a server compatibility bug: Node/libuv launches use Unix stream socket pairs for stdin/stdout, whereas the prior server accepted FIFO descriptors only. A synthetic descriptor probe confirmed both native Claude descriptors were sockets, and a Rust process regression failed before initialization. The fix supports owned nonblocking Unix streams alongside FIFOs, with domain/type checks and unchanged framing, admission, write deadlines and teardown. No listener is created. It is isolated in a server-fix commit; the final transport extension is validated by process/native tests rather than claimed as independently re-reviewed.

The final self-review also removed a verify-then-reread execution race: local checks now execute the exact complete-entry snapshot matched against the receipt, not a later config read. A snapshot regression verifies subsequent edits cannot replace the approved executable.

## Final local evidence

All required Rust gates pass: formatting, all-target Clippy with warnings denied, all-features tests (546 passed, two intentionally ignored), documentation and locked all-target Rust 1.88 checks. RustSec audit and dependency license/source checks pass; existing unused license allowances remain warnings, not suppressed rejections.

The [fresh-install report](../../../tools/mcp-client-acceptance/result.json) records absolute executable/roots, idempotent configuration, local protocol checks, listing and safe disconnect for seven client dialects, without enabling metrics. Native Claude Code 2.1.285 and OpenCode 1.18.34 report connected; Codex 0.160.0 discovers its isolated configuration. The harness strips terminal color codes before interpreting native status; raw ANSI sequences initially hid OpenCode's successful status from its assertion. These checks make no model requests and use synthetic homes. The [server regression report](../../../tools/mcp-client-acceptance/server-regression.json) repeats the verified official v0.3.2 command comparisons and active-worker cancellation/EOF/termination checks using the same final installed binary.

VS Code 1.138.0 completed isolated native discovery and all three tool calls, with workspace trust approved through its UI, original nested JSON preserved, session shutdown/reconnection, and managed disconnect followed by reload removing the native server entry. The [editor report](../../../tools/mcp-client-acceptance/vscode-result.json) records fresh-install provenance, synthetic results and limitations. Calls used the documented global `vscode.lm.invokeTool` API from a disposable extension without provider requests; this does not certify model-driven chat. A follow-up fresh-install run approved native per-tool confirmation dialogs and passed path/symlink/budget rejection, synthetic credential redaction, active-worker cancellation and a successful subsequent tool call. The follow-up exposed a native confirmation not present in the browser snapshot; the original timeout alone did not establish server failure. The isolated editor reported an unavailable OS keyring; encryption settings were not weakened.

Claude Desktop 1.40609.0 is installed but isolated acceptance remains pending; Cursor and Windsurf are absent. Task 2.4 remains open for the remaining editor checks and official release-artifact acceptance. Normal client profiles and the installed Kedvio binary were not modified.
