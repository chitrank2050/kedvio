# RTK (command output compression)

[RTK](https://github.com/rtk-ai/rtk) is a CLI utility that reduces noisy command line output (like `cargo test`, `git status`, or `pytest`) before your agent reads it into context.

## Integration details

1. Standalone binary: Kedvio downloads and pins a native Apple Silicon RTK binary into `~/.kedvio/bin/rtk`.
2. Automatic command rewriting:
   - For Claude Code: A native `PreToolUse` hook intercepts matching verbose shell commands and prefixes them with `rtk` (e.g., `cargo test` becomes `rtk cargo test`).
   - For Codex and OpenCode: Rules in `AGENTS.md` tell the model to use `rtk` for commands known to produce long output.
3. Fail-open behavior: If RTK is missing, disabled, or exits with an error, the original command runs without modification.
4. Local accounting: If you enable metrics with `kedvio metrics enable`, Kedvio tracks input and output byte sizes. You can check the global reduction anytime with `kedvio savings --include-rtk`.
