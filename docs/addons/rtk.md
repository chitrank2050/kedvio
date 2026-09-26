# RTK (RunTime Kit Output Compressor)

[RTK](https://github.com/rtk-ai/rtk) is a standalone CLI tool that rewrites and compresses verbose command output (e.g. `cargo test`, `git status`, `pytest`, `npm test`) before an AI agent reads it into context.

## How Kedvio Integrates RTK

1. **Standalone Binary**: Kedvio downloads and pins the verified native Apple Silicon RTK binary under `~/.kedvio/bin/rtk`.
2. **Hook Rewriting**:
   - For Claude Code: A `PreToolUse` hook intercepts bash commands matching verbose patterns and prefixes them with `rtk` (e.g. `cargo test` -> `rtk cargo test`).
   - For Codex & OpenCode: Hardened instructions in `AGENTS.md` direct the agent to use `rtk` when running verbose terminal commands.
3. **Fail-Open Design**:
   - If RTK is missing, disabled, or fails to execute, the original command executes untouched.
4. **Byte & Token Accounting**:
   - When opt-in metrics are enabled (`kedvio metrics enable`), Kedvio tracks the original command byte size vs. rewritten size.
   - Query global reduction with `kedvio savings --include-rtk`.
