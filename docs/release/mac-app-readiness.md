# Packaged candidate and Mac app readiness

This work closes the reproducible packaging and report-contract checks before a Mac companion design review. It does not authorize publication or implement the app. The package version remains 0.3.2; the final candidate receipt records exact bytes and source provenance separately from the older published release with that version.

## Artifact verification boundary

The published v0.3.2 archive and checksum were downloaded using authenticated GitHub access and verified before extracting a regression baseline into disposable state. Matching SHA-256 receipts prove integrity relative to the downloaded receipt; they do not independently establish publisher authenticity or attest a new release.

The current source is built with `cargo build --release --locked --target aarch64-apple-darwin`, then packaged with the release workflow's single-executable layout and checksum convention. The harness installs only the verified `kedvio` member into a fresh temporary prefix and tests those extracted bytes. It never replaces the normal Mac installation or client profiles, and does not invent a cargo installation receipt.

The machine-readable [readiness receipt](../../tools/mcp-acceptance/mac-readiness-result.json) records the candidate source, archive and executable hashes, published baseline, compiler/host, checks and limitations. Candidate packaging on this Mac is local evidence, not a GitHub-hosted build, attestation or official published release.

## Issues found and corrected

- macOS tar included an AppleDouble `._kedvio` member when the executable had a host extended attribute. A regression executing the actual workflow packaging command reproduced it. Both packaging paths now disable copyfile metadata; the archive guard rejects extra members, links, traversal and oversized compressed/decompressed data.
- Passive ordinary reports could migrate and remove legacy `metrics.json`. CLI and dashboard now use a bounded writer-serialized, non-migrating snapshot. Regression tests preserve the original bytes across repeated reads; a busy ledger reports unavailable. Existing write-side migration is unchanged. Report locking can create the ledger lock file.

## Acceptance and repeatability

The archive-input mode of [the existing harness](../../tools/mcp-acceptance/run.py) verifies the receipt, installs into a disposable prefix, checks the expected executable version and compares ordinary context commands with the verified published baseline. It exercises stdio tools, redaction, original-format data, access errors, explicit artifact grants, cancellation, EOF and termination cleanup. Its [snapshot checks](../../tools/mcp-acceptance/snapshot_contract.py) exercise the prospective companion inputs with invented local state and no provider requests.

Run from the repository checkout, substituting trusted archive/receipt paths and the separately extracted published baseline executable:

```sh
python3 -m unittest discover -s tools/mcp-acceptance -p 'test_*.py'
python3 tools/mcp-acceptance/run.py \
  --archive /path/to/kedvio-aarch64-apple-darwin.tar.gz \
  --archive-checksum /path/to/kedvio-aarch64-apple-darwin.tar.gz.sha256 \
  --expected-version 0.3.2 \
  --stable-kedvio /path/to/verified-v0.3.2/kedvio \
  --report /path/to/new-acceptance-report.json
```

The cargo-install mode remains available. The archive mode requires a trusted input source: an attacker can replace both an executable and its checksum. The expected version is an additional consistency check, not authentication or sufficient feature detection.

## Scope review and remaining gates

The raw acceptance receipt retains its historical `scope_review.document` path under v0.5. The companion documents have since moved to v0.4 following the user’s scope correction; the current link below is authoritative. Historical test results are unchanged.

The [Mac companion review](../plans/v0.4/mac-companion-readiness.md) documents current report meanings, compatibility gaps, privacy boundaries and required native tests. PLAN.md and ROADMAP.md link to it and leave app implementation unchecked.

Next, compare verified ExtraHeadroom and Headroom repositories plus at least ten other distinct relevant projects, with dated primary-source evidence distinguishing popularity from actual trending activity. Use that review to approve the app design, features and implementation plan. No app scaffold, UI or Swift dependency is included here.

The selected native IDE records retain their earlier exact-version/source provenance. These CLI/stdio checks do not requalify an IDE or resolve the inconclusive fresh VS Code workbench startups. No real transcripts, normal client configuration or model sessions are used.

Official published-artifact acceptance is still pending for a future explicitly approved release: verify its exact downloaded archive, receipt, executable/version and applicable behavior after publication. The current Release workflow publishes when dispatched, so it is not run to obtain a non-publishing candidate. Interim releases remain 0.3.x; v0.4.0 requires full milestone review and explicit approval. No tag, release, manifest/lockfile/CHANGELOG change, Homebrew or crates.io publication is included.
