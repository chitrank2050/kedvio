# Storage Layout & Privacy Guarantees

Kedvio is designed from the ground up for strict offline operation and zero data leakage.

---

## Directory Layout (macOS Apple Silicon)

On macOS, Kedvio adheres to the platform standard application support directory (`~/Library/Application Support/Kedvio`):

```text
~/Library/Application Support/Kedvio/
├── runtimes/             # Isolated Python and Node toolchain runtimes
├── tools/               # Installed standalone tools (Serena, Context7, RTK)
├── receipts/            # Audit receipts of every config change per client
├── backups/             # Pre-modification backups for instant rollback
├── cache/               # Verified download archives (keyed by SHA-256)
├── artifacts/           # Local breadcrumb store for folded tool outputs
├── metrics.jsonl        # Local append-only token savings ledger
├── metrics.lock         # Process exclusivity lock for atomic writes
└── optimizer.enabled    # Opt-in marker for experimental output optimization
```

_(On Linux or custom environments, the root defaults to `~/.local/state/kedvio` or can be overridden via `KEDVIO_ROOT`.)_

---

## Privacy & Security Guarantees

### 1. Zero External Telemetry

Kedvio contains zero network telemetry code. It never connects to analytics services, phone-home servers, or third-party tracking endpoints.

### 2. Zero-Trust Metrics Ledger

When metrics recording is enabled (`kedvio metrics enable`), Kedvio logs only aggregate numeric measurements:

- Timestamp (RFC 3339)
- Client identifier (`claude`, `codex`, `opencode`)
- Tool/Category identifier (`outline`, `rtk`, `optimizer`)
- Uncompressed bytes and compressed bytes

**What never touches the ledger:**

- Prompts and model responses
- Source code contents and file paths
- Command arguments and environment variables
- API keys, credentials, and tokens

### 3. Reversible Local Artifacts

When Kedvio folds a massive log output (e.g. 10,000 lines of build errors), the raw output is stored strictly on your local disk in `artifacts/`. You can view or restore it at any time with `kedvio expand <id>`. Artifacts are never shared or uploaded.
