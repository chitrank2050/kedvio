# Installed client optimizer acceptance

Run from the repository root after a fresh isolated Cargo installation:

```sh
python3 tools/optimizer-acceptance/run.py --kedvio /private/tmp/kedvio-cli-ready-20261111/bin/kedvio --install-prefix /private/tmp/kedvio-cli-ready-20261111 --claude /opt/homebrew/bin/claude --opencode /opt/homebrew/bin/opencode --codex /opt/homebrew/bin/codex --report /private/tmp/optimizer-result.json
```

Requires those installed clients and loopback socket permission. The harness uses disposable client homes, synthetic input, dummy credentials and a local provider fixture that does not forward requests. It checks Claude/OpenCode output folding, preserved diagnostics and original retrieval; Codex is guidance-only. Receipts include exact executable versions and hashes. It does not measure provider billing, caching or answer quality.
