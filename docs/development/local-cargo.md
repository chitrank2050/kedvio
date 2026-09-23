# Local Cargo Workflow

Use this workflow when running Kedvio directly from a source checkout.

## Run from source

```bash
cd /Users/chitrank/dev/github-chitrank2050/kedvio
cargo run -- plan --client codex
cargo run -- setup --client codex --yes
cargo run -- doctor
cargo run -- status
```

## Reset managed state

```bash
cargo run -- uninstall --dry-run
cargo run -- uninstall --yes
rm -rf "$HOME/Library/Application Support/Kedvio"
```

The final command removes Kedvio's local runtimes, tools, cache, receipts,
backups, logs, state, and metrics. It does not remove Claude, Codex, or
OpenCode.

## Cargo build cache

Cargo artifacts are separate from Kedvio state:

```bash
du -sh target
cargo clean
```

`cargo clean` deletes compiled dependencies, debug data, test binaries, and
incremental artifacts under `target/`. It does not delete source files or
Kedvio application data.
