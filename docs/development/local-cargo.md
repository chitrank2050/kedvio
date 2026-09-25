# Local Cargo Workflow

Use this workflow when running Kedvio directly from a source checkout.

## Local development helper

Use the helper to rebuild the Cargo-installed executable or clean local build
artifacts without mixing those actions with managed application data:

```bash
./scripts/dev-local.sh install
./scripts/dev-local.sh clean-build
./scripts/dev-local.sh uninstall-binary
```

`install` replaces the `kedvio` executable in Cargo's install directory (usually
`~/.cargo/bin`) with a build from this checkout. `clean-build` removes only this
checkout's `target/` directory; Cargo will rebuild dependencies the next time.
`uninstall-binary` removes only the Cargo-installed executable.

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
./scripts/dev-local.sh reset-managed
```

The helper invokes the source checkout's uninstaller interactively. Review the
dry run first; confirm in Kedvio when ready. It removes Kedvio-managed
components and its application-support state while preserving unrelated client
configuration. This is separate from uninstalling the Cargo binary or cleaning
Cargo's build cache.

## Cargo build cache

Cargo artifacts are separate from Kedvio state. Inspect their size and clear
them only when you need the disk space:

```bash
du -sh target
cargo clean
```

`cargo clean` (or `./scripts/dev-local.sh clean-build`) deletes compiled
dependencies, debug data, test binaries, and incremental artifacts under
`target/`. It does not delete source files, the Cargo-installed `kedvio`
executable, or Kedvio application data. This can free substantial disk space,
but subsequent builds will take longer while dependencies are rebuilt.
