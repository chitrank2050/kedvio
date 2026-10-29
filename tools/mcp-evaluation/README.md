# SDK evaluation

This standalone probe evaluates official RMCP 3.8.0 on Rust 1.88. Build with `cargo +1.88.0 build --release --locked --manifest-path tools/mcp-evaluation/Cargo.toml`. Launch the binary with stdio pipes and send an initialize request for protocol 2025-11-25, followed by the initialized notification.

`result.json` records one local Mac sample, not a performance guarantee. The stock transport silently ignored malformed JSON in this probe. The product therefore retains official SDK lifecycle/messages with a bounded owned transport that returns explicit framing errors and enforces admission, write deadlines and output limits. The product process suite verifies these differences. Product costs and fresh-install provenance are recorded separately in `tools/mcp-acceptance/result.json`.
