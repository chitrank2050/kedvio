# Context7 client onboarding parity

Complete the remaining Context7 onboarding gap before starting v0.4 implementation. The merged Codex flow is extended through the existing Claude Code and OpenCode adapters; v0.4 telemetry/MCP feature work remains separate. Pipeline-owned changelog and release versions are unchanged.

## Contract

- Use native global instructions and skill locations: Claude's `.claude/CLAUDE.md` and `.claude/skills`, Codex's `.codex/AGENTS.md` and `.agents/skills`, and OpenCode's `.config/opencode/AGENTS.md` and `.config/opencode/skills`.
- Share guidance logic while retaining the existing Codex receipt schema/path. Keep each client's receipts, backups and cleanup independent. Preserve upstream/customized files, external MCP entries and RTK blocks.
- Setup, enable and repair synchronize guidance through ClientAdapter. Auth and check select the requested client. Authentication migrates both receipt layers, uses the private shared credential file, and preserves OpenCode's disabled state. A disabled OpenCode entry is not probed.
- Local checks establish file/configuration presence. Explicit MCP checks establish protocol/tool readiness; online checks also request public documentation. They do not prove a running client has reloaded instructions or granted permissions. No live configuration changes are part of validation.

## Decisions and verification

Use separate native skill files instead of shared ownership of one physical skill: uninstalling one client must not remove another client's receipt-owned guidance. The cost is a small duplicated instruction file. Existing upstream files remain untouched.

Independent review found that OpenCode's launcher serializer could enable a disabled entry during auth or rollback. Preserve the raw disabled flag during entry updates; only explicit enable toggles it. Regression tests cover auth migration and a forced late guidance failure.

Cross-client tests cover idempotency, repair, independent removal, preservation of upstream rules/skills/custom configuration, malformed markers, credential-launcher recovery, and real child-process MCP discovery/documentation calls through the check command. Client sessions and their permission prompts are not automated.

Final gates passed: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (479 passed, 2 ignored), and `cargo doc --no-deps`.
