# CLI v4 closeout and repository separation

**Historical record.** The approved November 12 CLI-only [release contract](../../PLAN.md) supersedes this document as a release authority. Preserve its original decisions/evidence below; its older requirements and checkboxes are not a second active plan.

Status: proposed for review, November 11, 2026. This is the single forward plan for CLI stabilization, documentation consolidation and app extraction. The completed CLI changes are committed as `5d1a4ec`; their [acceptance record](../evaluations/cli-gap-closure/acceptance.md) remains evidence, not another roadmap. No version bump, publication, history rewrite or repository creation is authorized by this document.

**Goal:** finish a trustworthy standalone CLI, make its documentation easy to use, move the app to a separate private repository, and then reconsider public CLI distribution. Resume app feature development only after CLI closeout.

**Version interpretation:** “v4” means the existing `v0.4.0` milestone. Confirm this interpretation during review; do not silently change the package to `4.0.0`.

**Architecture:** retain the independent Rust core, bounded transient hooks, explicit client-launched stdio MCP sessions, ClientAdapter configuration ownership and local opt-in aggregate metrics. The app consumes the CLI's versioned machine-readable interfaces across a repository boundary. Monoline is a documentation build dependency only, never a CLI runtime requirement.

## Decisions and alternatives

Choose consolidation followed by measured CLI repairs and app extraction. Keeping the mixed roadmap would continue to make app acceptance a CLI blocker. Rebuilding the docs site first would improve presentation while leaving contradictory content and release boundaries intact. Consolidation costs migration and link repair, but establishes a single release checklist before either product grows further.

The user's November 11 direction supersedes the earlier requirement to finish the app as part of CLI v0.4.0 and the earlier “deferred evaluation” of a repository split. Preserve previous plans as dated records; do not reinterpret their checkboxes as current release requirements. Moving the app does not mark its unfinished native acceptance complete.

The public distribution hold stays enabled. GitHub Releases retain their separate existing process. Neither CLI milestone completion nor app extraction permits publication without explicit launch authorization. Linux and the CI token-budget action are existing later commitments: either finish them before the full master plan is called complete or explicitly rescope them with the user. Do not quietly waive them to lift the hold.

## Release boundary

| Required for CLI closeout                                        | Separate or deferred                                                                           |
| ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Correct config ownership, preservation, recovery and removal     | App design, graphical/accessibility/resource acceptance                                        |
| Measured hook latency and safe failure behavior                  | Provider quota dashboards and new account integrations                                         |
| Installed standalone setup/update/repair/rollback/uninstall      | Broader native IDE versions beyond the agreed matrix                                           |
| Honest context budget, screening and compatibility documentation | AST/TOON default adoption and semantic search                                                  |
| Reproducible context/output preservation evidence                | Optional exact tokenizer and exhaustive omitted-file explanations, unless review promotes them |
| Clean CLI package contents and reproducible artifact checks      | Unsubstantiated provider-billed savings or answer-quality claims                               |

The sub-5ms hook target remains a committed gap. The latest transforming spawned optimizer p95 is about 13.7–15.2ms, and non-document added-over-control p95 is 6.0ms. First optimize and remeasure; if the target cannot be met without breaking recovery or bounds, bring back a measured contract revision for review. Do not relabel it passed. Provider effectiveness claims require their own evidence; omitting unsupported claims is an acceptable release choice, inventing savings is not.

## One documentation system

Current tracked inventory: 24 files under `docs/plans`, 85 under `docs/evaluations`, plus three historical root plans. File counts include assets and machine-readable receipts, not just prose. `PLAN.md`, `ROADMAP.md` and `docs/README.md` also contain overlapping or outdated status/claims.

Target ownership:

```text
PLAN.md                         # short current checklist and release decisions
ROADMAP.md                      # short future direction; no duplicate completion ledger
docs/
  README.md                     # source entry point and contributor orientation
  content/                      # only publishable user documentation
    index.md
    getting-started/
    guides/
    clients/
    addons/
    concepts/
    reference/
    troubleshooting.md
  engineering/
    plans/                      # active detailed work only
    evidence/                   # immutable, dated receipts and concise conclusions
    decisions/                  # durable choices, only when a separate record is needed
    release/                    # maintainer procedures and artifact readiness
    archive/                    # superseded plans and historical evaluations
site/
  package.json                  # later, pinned Monoline dependency and scripts
  monoline-docs.yml              # later, contentDirectory: ../docs/content
```

Keep ordinary Markdown as the content format. Each published page gains `title` and `description` frontmatter, optional stable `slug`, and authored H2 sections because the Monoline shell renders the H1. Use explicit navigation with Getting started, Guides, Integrations, Concepts and Reference. Preserve source-relative links and map moved routes/fragments. Do not convert everything to MDX or introduce interactive components without a user need.

Only `docs/content` is a publication input. Plans, raw receipts, app screenshots and release operations are not mounted. Explicit navigation is not an exclusion mechanism: Monoline still builds and searches included pages omitted from its sidebar. Do not rely on `noindex` to keep engineering material private.

### Migration rules

- One canonical page per behavior. Merge duplicated prose; retain original dated evidence and hashes. Old reports describe the binary they tested, not the newest HEAD.
- Classify every existing document as public content, active engineering, immutable evidence, archive or app-owned before moving it. Mixed app/core contracts stay with CLI; app-only plans, Swift acceptance and screenshots move with the app.
- Preserve evidence relative paths and machine-readable manifests together. Keep reproducible fixtures/harnesses in `tests`/`tools`; receipts should reference them instead of duplicating implementation instructions.
- Maintain an old-to-new source/route map during migration. Repair README, ARCHITECTURE, SECURITY, scripts, tests, workflow references and heading links before deleting old entry points.
- `PLAN.md` becomes the sole completion ledger; `ROADMAP.md` links to it. End each meaningful acceptance task with an updated result in its existing evidence directory, not a new general report.
- Remove blanket 40–95% savings, guaranteed 90% cache hits, zero-memory and achieved sub-5ms language unless directly supported. Document ordinary CLI exit behavior separately from active MCP memory/session lifetime and optional app processes.
- Do not delete useful history or recovery files to make the repository look clean. `.kedvio-compact-recovery-*`, personal client homes, indexes, transcripts and installed tools are outside repository cleanup.

## Monoline contract checked

Context7 did not return a matching Monoline package. The primary source inspected is [monoline-ui at a33b547](https://github.com/chitranklabs/monoline-ui/tree/a33b54737baa57ad21e6e17ffbb37abd9493ed37), whose `packages/docs/package.json` identifies `@chitrank2050/monoline-docs` 0.3.0 and Node >=24.14.0. This is a source snapshot, not a registry-install qualification.

The [package README](https://github.com/chitranklabs/monoline-ui/blob/a33b54737baa57ad21e6e17ffbb37abd9493ed37/packages/docs/README.md), [navigation guide](https://github.com/chitranklabs/monoline-ui/blob/a33b54737baa57ad21e6e17ffbb37abd9493ed37/apps/docs-demo/content/navigation.md) and [migration guide](https://github.com/chitranklabs/monoline-ui/blob/a33b54737baa57ad21e6e17ffbb37abd9493ed37/docs/docs-migration.md) support the proposed Markdown directory and explicit navigation. Redirects require host configuration; they are not generated by Monoline. During the later site task, pin and validate the actual installed release and its schema, build with staging indexing disabled, verify direct nested links/search/exports, and keep the CLI build independent. No site is scaffolded or deployed during this planning pass.

## Competitive relevance without feature chasing

Kedvio's proposed position is a safe cross-client CLI for setup, recovery, focused context, bounded local transformations and honest reporting. Treat managed tools as complementary where appropriate. Rebuilding an agent, proxy, semantic engine or provider-account manager would enlarge the product and trust boundary.

The following primary repositories and default-branch commits were checked on November 11, 2026. They are relevant references, not a verified daily/weekly Trending ranking. Stars and recent pushes alone do not establish a trend or product superiority. Existing Repomix measurements remain pinned to the tested version rather than these moving heads.

| Reference                                                                                                    | Observed commit | Closeout question                                                                                                                                                             |
| ------------------------------------------------------------------------------------------------------------ | --------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [RTK](https://github.com/rtk-ai/rtk/tree/8bc263a9bf52071c8de15a861b3c23caa909094d)                           | `8bc263a`       | Does the currently managed pin preserve diagnostics/exit status, and does adding Kedvio improve recovery or context usefulness? Review component licensing before an upgrade. |
| [Repomix](https://github.com/yamadashy/repomix/tree/758c3d716907abff2b902aff0447c347e455a2da)                | `758c3d7`       | Are selection, budget estimates, preservation and exports predictable? Keep exact tokenizer accounting distinguishable from byte estimates.                                   |
| [Aider](https://github.com/Aider-AI/aider/tree/5dc9490bb35f9729ef2c95d00a19ccd30c26339c)                     | `5dc9490`       | Does focused mapping help users find required files within a fixed budget? File import adjacency is not symbol-level semantic mapping.                                        |
| [LLMLingua](https://github.com/microsoft/LLMLingua/tree/01b9e9481d7395e1e83a48df4a062b11f6304325)            | `01b9e94`       | Would model-based compression preserve required facts after runtime/setup cost? Research only until evidence justifies adoption.                                              |
| [ccusage](https://github.com/ccusage/ccusage/tree/d06f55bb8937479fea5014fd36a0e7b9286fb630)                  | `d06f55b`       | Are cache categories, coverage, assumptions and unknown states as clear as raw usage counts? Usage accounting does not prove causal savings.                                  |
| [Headroom engine](https://github.com/headroomlabs-ai/headroom/tree/200c838c7393d20ae56a0c338f832ed27133c398) | `200c838`       | Compare retained facts, original retrieval, cache effects and total runtime cost on shared applicable inputs; do not copy a proxy architecture.                               |

Use fixed build/test/log fixtures for raw vs managed RTK vs RTK plus Kedvio. Include failure diagnostics, exit codes, retrieval tokens and repeated versus unique output. For context usefulness, freeze questions and required files/facts before testing selection. Headroom/LLMLingua executions need isolated dependency environments and appropriate inputs; missing runs remain unavailable. Refresh repository identity/commit observations at closeout, but do not continually restart development whenever a repository gains stars. Real-provider/model evaluations require a separate bounded cost/data scope; no private conversation access is assumed.

## App extraction and history privacy

Move the app into a new **private** `kedvio-app` repository before public CLI package distribution. Preserve `apps/kedvio-bar`, `scripts/mac`, app-only acceptance tools, app plans/evidence and their licenses/provenance. Inventory cross-references before separating them. Do not copy secrets, generated build products or personal state.

Keep Rust `manage` operations, their tests and stable schema contracts in CLI. The app must discover a supported installed CLI or obtain a verified released artifact; it must not need `../kedvio`, a sibling checkout or an unpinned `target/debug` executable. Test old-app/new-core and new-app/minimum-core behavior, schema incompatibility, missing/offline engine, cancellation and app removal preserving core/client configuration. Give app and CLI independent versions/releases.

Deleting app files from the current branch does not remove them from previous commits or tags. If app source must remain private when CLI becomes public, prefer retaining this history as a private archive and exporting reviewed CLI-only history/tree to a clean public repository at launch. Cost: repository identity, release asset URLs and update/bootstrap provenance need an explicit migration. Keeping this repository and its full history public would expose historical app source. Rewriting existing release history is not the default and would need a separate reviewed migration/authorization. Choose the publication topology before creating repositories or changing visibility.

Verify every reachable public ref, package archive, workflow artifact, generated docs export and release asset against the chosen boundary. Separate current-tree package hygiene from Git history privacy. Keep old private release assets and checksum provenance intact; plan any download-source transition instead of moving old tags.

## Ordered work and acceptance

Execute on the current branch unless the user changes that preference. Each task ends in a small reviewable commit; keep file moves separate from behavior changes. Do not add more app features during CLI closeout.

### 1. Establish one current checklist

- [x] Commit completed CLI fixes and focused-context work: `5d1a4ec`.
- [x] Inventory document families, contradictory app/release scope and Monoline's real content contract.
- [ ] Review this proposed closeout scope, v4 interpretation and publication/history topology.
- [ ] Replace duplicated root status with a concise CLI checklist and future-only roadmap; archive superseded plans while preserving evidence links.

Acceptance: `PLAN.md`, `ROADMAP.md`, agent guidance and v0.4 overview agree on CLI/app separation and the public-distribution hold. Every remaining commitment is completed, explicitly deferred with approval, or visibly open.

### 2. Consolidate documentation and remove unsupported claims

- [ ] Move public Markdown families into `docs/content`; move engineering material as mapped above, with app-owned files marked for extraction.
- [ ] Correct `docs/README.md`, `concepts/prompt-caching.md`, `concepts/zero-daemon-architecture.md`, `clients/codex.md` and `guides/token-optimization.md` against actual behavior. Sweep remaining publishable pages for the same claims.
- [ ] Preserve source/route mappings and run Markdown formatting/lint plus local file-and-fragment checks. Update script/workflow paths in a separate scoped commit where needed.

Acceptance: users can find install, client setup, pack/map/outline, recovery, metrics limits and troubleshooting without opening an engineering report. Existing receipts retain hashes and scope. Public docs contain no guaranteed cache/savings/latency claims unsupported by evidence. Monoline adoption remains a later build task after content is correct.

### 3. Close measured CLI stability gaps

- [ ] Profile the fresh installed release binary on repetitive, mixed and unique outputs, metrics on/off and first/warm invocation. Attribute serialization, artifact persistence and metrics costs before changing `src/optimizer.rs`, `src/optimizer/toon.rs` or client plugin paths.
- [ ] Make the smallest measured latency fix while retaining bounded input/output, fail-open behavior, original retrieval, credential handling and process-exit guarantees. Re-run transformation/lifecycle/integrity regressions before the full suite.
- [ ] Extend existing `tools/cli-gap-acceptance` and optimizer acceptance for installed setup/update/repair/rollback/uninstall, consent changes, malformed state, races, partial failure and retry. Use isolated client homes only.
- [ ] Record exact core/client versions and checksums; compare relevant unchanged behavior to the verified stable artifact. Test the production OpenCode encoder deadline and fallback, beyond the relaxed debug integration deadline.

Acceptance: required latency target passes under the agreed measurement definition or a measured contract change is explicitly approved. No config drift is overwritten, no failed cleanup destroys recovery state, and no hook failure breaks the coding session. Installed lifecycle tests, not source tests alone, qualify the supported paths.

### 4. Finish the bounded competitive evidence

- [ ] Extend `tools/context-comparison` and the existing `cli-gap-closure` evidence directory rather than add another general report.
- [ ] Run raw/managed-RTK/combined-output controls and fixed context-selection questions with required facts and retrieval overhead.
- [ ] Record unavailable Headroom/LLMLingua/real-provider cases honestly; make a release decision to qualify a claim or omit it. Keep optional tokenizer/semantic/AST work deferred unless separately accepted.

Acceptance: published claims describe the exact tested mechanisms, inputs and versions. No synthetic byte reduction is presented as invoice savings or model answer quality. The 44-file source preservation control continues to pass.

### 5. Extract the app after CLI contracts settle

- [ ] Review the exact app/core ownership map and chosen Git-history privacy strategy, then create the private app destination with user-approved ownership/name.
- [ ] Transfer app source, scripts and evidence with preserved provenance. Establish independent CI/release and exact core compatibility checks; verify a fresh clone works without a sibling CLI checkout.
- [ ] Remove verified migrated app files from CLI only after private destination contents and build checks pass. Repair references and package includes/excludes. Do not rewrite tags or public history as an incidental cleanup step.

Acceptance: CLI builds/tests/packages independently; app repository is private and reproducible; shared JSON schemas remain in CLI with compatibility tests. App development stays paused until CLI closeout is accepted. Publication-history privacy is verified separately from this tree extraction.

### 6. Release cleanup and final CLI decision

- [ ] Remove only proven generated/duplicate artifacts; use package file listings to verify CLI-only contents. Audit licenses, dependency policy, secret patterns and release/recovery fixtures. Do not prune unrelated branches, caches or user data.
- [ ] Build a fresh installed CLI candidate; verify executable provenance and the same bytes through setup, context workflows and failure recovery. Run fmt, warnings-denied Clippy, full tests, rustdoc and relevant packaging/workflow checks.
- [ ] Obtain independent final review and close every committed CLI gate. Keep the current evidence ledger concise and link detailed receipts. Prepare v0.4.0 only after explicit release authorization; do not edit pipeline-owned CHANGELOG.md manually.

Acceptance: no open correctness/regression blockers, no mixed app publication payload, accurate docs and reproducible candidate provenance. `.release-policy.toml` remains held until the complete agreed plan and explicit public-launch authorization permit a separate distribution action. After CLI closeout, resume app work in its private repository and adopt the Monoline site with a pinned dependency, validated build and separate deployment decision.
