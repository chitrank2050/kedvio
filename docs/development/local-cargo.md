# Local development

This guide is for development from a Git checkout. It separates running the
checkout, installing that build as a local command, and installing a published
release. For the published Apple Silicon binary, follow the [README quickstart](../../README.md#quickstart).

## Check the product

Run `./scripts/dev-local.sh check` for fmt, warnings-denied Clippy, Rust tests,
rustdoc and the offline release/acceptance regressions. It invokes the existing
tests from the repository root and stops on failure. Installed/native-client
qualification and artifact publication remain the release procedure's separate
steps; this command does not install tools or inspect normal client profiles.

Closed research crates are preserved in Git at `6e165d0:tools/pack-evaluation`,
`6e165d0:tools/mcp-evaluation` and `6e165d0:tools/transcript-evaluation`. Recover
the tooling from that revision and use each receipt's recorded source/toolchain
for historical reproduction. The fixture corpus and dated results remain available; the current product/release pipeline does not depend on the
research crates or their lockfiles.

## Run the checkout without installing it

From the repository root, `cargo run -- ...` builds and runs this checkout. It
does not replace or install the `kedvio` command in your Cargo or release-binary
directory:

```bash
cargo run -- plan --client codex
cargo run -- setup --client codex
cargo run -- doctor
cargo run -- status
```

Use `--client` to target one supported client (`claude`, `codex`, or
`opencode`). Omit it to plan or set up all supported CLI
clients. Interactive setup asks you to select tools and clients, initially
unchecked. For unattended setup, select exact tools or the named recommended
bundle and confirm explicitly, for example:

```bash
kedvio setup --tools context7,rtk --client codex --yes --json
kedvio setup --preset recommended --client claude --dry-run --json
```

`--json` controls output only; it does not provide confirmation. `plan` remains
a read-only recommended-bundle preview. Unselected installed tools are retained.

## Install this checkout as the local `kedvio` command

The helper replaces the Cargo-installed executable, usually at `~/.cargo/bin/kedvio`,
with a build from this checkout:

```bash
./scripts/dev-local.sh install
kedvio plan --client codex
kedvio setup --client codex
kedvio doctor
```

These `kedvio ...` commands now run the installed checkout build. They are not
the source-run form (`cargo run -- ...`) and are not the downloaded GitHub
release binary. Re-run `install` after source changes when you want the installed
command to use the new build.

## Optional features

Recording and output optimization are off by default and independent of each other.
The [recording](../content/guides/dashboard.md) and [optimization](../content/guides/token-optimization.md)
guides cover both. They use the same Kedvio folder as an installed copy; set `KEDVIO_ROOT`
to a full path to keep a test separate. Agent settings are still the real ones.

`kedvio benchmark` times commands, hooks and the ledger with synthetic input. It
changes no settings and says nothing about token savings.

## Remove local development state

Preview the managed-state removal before confirming it:

```bash
kedvio uninstall --dry-run
./scripts/dev-local.sh reset-managed
```

`reset-managed` invokes this checkout's uninstaller interactively. It removes
Kedvio-managed components and application-support state while preserving
unrelated client configuration.

To remove the executable as well, first run `kedvio mcp disconnect --client <client>` for
each agent or editor you connected with `kedvio mcp connect`, then:

```bash
kedvio uninstall --purge
```

During local Cargo development, if you installed the binary into `~/.cargo/bin`
via `cargo install`, remove only that Cargo-installed executable with:

```bash
./scripts/dev-local.sh uninstall-binary
```

## Cargo build cache

Cargo build artifacts are separate from both the executable and Kedvio-managed
state. Check their size and clear them only when you need the disk space:

```bash
du -sh target
./scripts/dev-local.sh clean-build
```

`clean-build` (or `cargo clean`) deletes compiled dependencies, debug data, test
binaries, and incremental artifacts under this checkout's `target/` directory.
It does not delete source files, the installed `kedvio` executable, or Kedvio
application data. The next build will take longer while Cargo rebuilds them.

## Quality checks

Run the repository checks before committing:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
```

## Check CLI source-package contents

```sh
python3 tests/release/package-contents.py
cargo package --allow-dirty --offline
```

The manifest scopes source archives to CLI source, assets, Rust tests/fixtures, release history and licenses. The guard checks the actual Cargo file list; `cargo package` also builds the extracted archive. These commands create a local candidate only. `--allow-dirty` records the dirty source state; do not describe it as a published or clean release artifact. Public distribution remains governed by the release policy and explicit launch authorization.
