# Native app journeys — November 11, 2026

This record continues the [earlier implementation evidence](2026-11-10-app-implementation.md). It records completed implementation and automated checks while keeping final graphical/resource acceptance open.

## Implemented journeys

- Setup shares an app-owned CLI/root draft and explicit official-release lookup with Settings. A verified bundled fallback is labeled separately. Installation continues to client choice; each selected capability has a separate review and actual operation receipt. Finish/Skip alone persists onboarding completion. Missing native client executables remain explicit prerequisites. Partial results retain completed steps and show recovery rather than claiming batch rollback.
- Tools reads the shared catalog, groups clients and exposes eligible per-tool lifecycle actions with unavailable reasons. App-owned client selections survive panel dismissal; connection changes invalidate discovery results. Native plugin versions/activity are not inferred from receipts.
- Context offers Pack, lexical Outline, conservative file Map, explicit artifact retrieval and generated guideline suggestions. One retained native window belongs to each task. Draft edits invalidate staged previews; stale replies are discarded. Copy, Export and guideline Apply remain explicit. Existing atomic export/preservation helpers are reused.
- Settings exposes independent output/Claude/Codex measurement controls, explicit transcript-root/history selection and reviewed ingestion/reset. Passive reads do not ingest sources. Storage cleanup previews pinned candidates and retains recovery backups. Advanced Settings offers selected managed removal, real operation history and an explicit cancellable local synthetic benchmark.
- Shared review requests now preserve the selected home even when no service override is supplied. Bundled bootstrap content is hash-verified before each subprocess. Apply shows core-reported prepare/commit stages without invented progress percentages.

## Automated evidence

- Required Rust gates: format clean, Clippy without warnings, **622 tests passed / three intentional skips in 72 suites**, documentation built without warnings. No Rust source changed during these native UI tasks.
- Fresh locked offline installation: `/private/tmp/kedvio-app-20261111/final-cli/bin/kedvio`, version `0.3.2`, SHA-256 `2987c917f7f43bbe01e4b7c0167d18a84df71e63381319fa99f299a0886fa699`. This matches the preceding frozen Rust source checkpoint. Initial online install stalled on unavailable registry DNS; it was stopped and replaced by a successful locked offline install.
- Native journey regression checks against this installed binary report zero failures. Tests use fresh synthetic homes, state, staging and preference suites. They cover real optimizer-plus-scoped-MCP ordered setup, deliberate onboarding completion, selected-home propagation, changed-bootstrap rejection, invalid budgets/IDs, staged outline/map invalidation and out-of-order catalog replies. Existing process cancellation, export races, one-instance locks, bootstrap durability and connection-preservation tests also pass.
- Development app checkpoint: `/private/tmp/kedvio-app-20261110/Journeys-Checkpoint.app`, isolated identity `com.kedvio.companion.test.journeys20261111`, synthetic home `/private/tmp/kedvio-app-20261111/journeys-home`. It compiled and launched. This checkpoint is not yet the final qualified artifact.

## Remaining acceptance

Native computer-use selection was blocked by automatic approval review for “Kedvio Dev.” The already-authorized fallback enumerated only the isolated test process's windows; its 620 × 640 panel was hidden, so no new screenshot or graphical pass is claimed. Opening the test panel is requested separately. Earlier screenshots and source renders do not qualify this final implementation.

Still pending: complete Light/Dark/System task matrix, keyboard/VoiceOver and accessibility settings, paired three-trial CPU/RSS/refresh measurements, accessible official-release download and user acceptance. Minimum-macOS support, signing/notarization and public distribution remain separate gates. No personal client profile, private conversation, provider request, release or public package publication was used or authorized by this work.

## Independent review

One fresh-context reviewer inspected the whole delivery, including uncommitted native screens. Four important findings were accepted and corrected: retained process cleanup across cancellation/restart, concurrent staging ownership and export lifetime, setup receipts scoped to the chosen connection, and replacement review IDs during regeneration.

`DeliveryReviewTests` covers connection-bound receipts, replacement completion and shutdown after superseding TERM-resistant fixture processes. `ArtifactConcurrencyTests` overlaps exports with stage/discard. The pre-fix staging implementation crashed inside `Set.contains` when run under Thread Sanitizer; the corrected synchronized implementation completes that test without sanitizer findings. Context exports retain their backing artifact until completion/cancel is joined, and block connection switching while active. All cancelled coordinator and model jobs remain joinable until their subprocess cleanup finishes.

The two remaining UI findings were corrected against already-approved requirements: focused Context windows now match the specified 900 × 640 / 720 × 540 dimensions, and the connection card explicitly marks stale cached inspection. These source changes do not substitute for completed visual acceptance. The reviewer declined graphical/accessibility quality, resource measurements, real official download access and provider behavior; those gates remain pending because source review and synthetic tests cannot establish them.

## Frozen candidate

Implementation commit: `51dc5c8`. Final build: `/private/tmp/kedvio-app-20261111/Kedvio-Acceptance.app`, identity `com.kedvio.companion.test.delivery20261111`, executable SHA-256 `8faacf6a2c6f9edfb314345c98fffa6542069705ee00a3e86f306104ad3ddb5b`. Native source/test fingerprint: `96bf05b1b0af637404cdd02258ed41514ef5b20a0ccb404af4380efefd93f39c`. Bundle payload is 10864490 bytes including the matching CLI; this is disk size, not an idle-memory or energy result. Host: macOS 27.0.1 (26A434), Apple Silicon arm64.

The final build replaces only the earlier isolated checkpoint process. Its fresh test home is `/private/tmp/kedvio-app-20261111/delivery-home` and explicitly seeded test state is `/private/tmp/kedvio-app-20261111/delivery-state`; personal Kedvio roots are not used. Launch does not select a discovered CLI or fetch a release automatically. The final frozen native checks report zero failures; Swift strict format lint, Markdown checks and `git diff --check` pass. Review fixes and both approved UI corrections are included. No new source change remains after that verified build.

This is a locally committed implementation candidate. The final native interaction/resource matrix and accessible official download are still open; the PR is not declared ready to merge or release. Nothing was pushed, merged or published.
