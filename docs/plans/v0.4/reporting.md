# Cache telemetry reporting

Implement the agreed reporting contract in this feature PR. Source data remains separately consented and client-specific. Reports read private aggregate snapshots only; an optional explicit root requests one bounded refresh. No automatic private-directory discovery.

1. Add counts/coverage reporting and `savings --cache` JSON/text. Preserve ordinary savings output. Reject unsupported filters rather than silently ignoring them. Report covered token share, unknown versus zero, conflicts, refresh/backlog, and unavailable source intervals/model attribution.
2. Add explicit offline pricing assumptions with decimal USD rates per million input/read/write tokens, model/provider/date and TTL/tier scope. Calculate checked fixed-point baseline minus observed input cost, including negative estimates; missing counts leave money unavailable. Assumptions apply to all selected observations and are displayed, never inferred. No compression-total addition or billing claim.
3. Dashboard reads both aggregate snapshots and renders separate client cache shares, consent and coverage; no source refresh on repaint. Add tests for consent isolation, partial denominators, unknown/zero, failures, strict profiles, signed arithmetic, compatibility and headless rendering.
4. Run repository quality gates, independent branch review, clean installation on this Mac and installed-binary acceptance with isolated synthetic client homes and the verified stable artifact. Commit in coherent code steps; no version/changelog edits.

Ruling: observation interval and model identity are unavailable in existing snapshots. Do not reinterpret consent/refresh timestamps as source event times. Reject time filters and require explicit whole-selection pricing assumptions. Cost: model-specific automatic pricing remains unavailable.
