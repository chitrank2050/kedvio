# Context7 Codex onboarding stabilization

Goal: remove the need for a separate ctx7 setup command for Kedvio-managed Codex installations, while preserving externally configured MCP entries, rules, skills and credentials.

Execution: inline on codex/fix-context7-onboarding from main. No host config mutation or release publication. The v0.4 contracts remain on their own branch at b2e0c96.

- [x] Adapter-owned Context7 guidance and skill lifecycle: scoped markers separate from RTK; back up/verify writes; receipt-owned cleanup; preserve upstream/custom files. Integration setup, enable and repair sync through ClientAdapter.
- [x] Explicit API-key onboarding without upstream setup mutating client files: masked prompt or bounded stdin into a private managed dotenv file, Node's env-file-if-exists option in managed MCP configuration. No keys in arguments, receipts or diagnostics. Existing external config remains external. Human account sign-in/key creation remains explicit.
- [x] MCP verification command: distinguish static installation/guidance from handshake/tool discovery and an explicitly requested online documentation call. Bound process time, frames and output, suppress raw server output, and kill/reap all probe processes. Ordinary doctor stays offline. A --help check never means documentation access succeeded.
- [x] Regression tests: idempotency, missing guidance repair, independent RTK instructions, customized/upstream config preservation, credential privacy/permissions, malformed input, handshake/tool-error/network outcomes, bounded output and cleanup.
- [x] Documentation and final verification: explain setup/auth/check workflow, anonymous vs authenticated access, preservation, offline health limits; run repository gates and one independent whole-branch review, commit fix separately.

Ruling: use an explicit key prompt/file instead of reimplementing OAuth or calling ctx7 setup — upstream setup writes outside ClientAdapter, while an API key is the documented stdio authentication mechanism. The user may need to sign into Context7 to create a key, but does not need npx to configure Kedvio. Do not claim that lack of a key caused the original symptom without the original error.

Ruling: target Codex guidance first, matching the reported command. Existing Context7 MCP installation for other clients stays supported; do not imply their skill onboarding is complete.

Verified focused suites: onboarding, credentials, protocol probes, integration, Codex adapter, setup and doctor. No host setup/auth command was run; live checking is read-only apart from standard runtime process activity. Source and docs now identify local checks as local-only.

Review closure: the independent review found three issues, each reproduced by a failing regression before correction. Registration rollback now restores prior successful entries and leaves an untouched failing adapter alone; Codex rolls back its own entry if guidance fails. API-key migration updates the active install receipt as well as the adapter receipt so recovery retains the credential-file launcher. Guidance writes compare their original snapshot before replacement and preserve intervening edits.

Verification: formatting, warnings-denied Clippy, full test suite and rustdoc passed. The live MCP initialization, tool discovery and fixed public Rust documentation lookup passed. Hashes of the existing Codex config, instructions and Context7 skill were unchanged after the live check. No public release, account login, credential onboarding or host configuration mutation was performed.
