# Acceptance checks

These checks run a freshly installed build outside the ordinary test suite. Run them when you change transcript reading or the MCP server. They use temporary folders and leave your agents' settings alone. For a release on a clean Mac, follow [live acceptance](../release/live-acceptance.md).

## Transcript reading

Create a clean candidate installation and obtain the published v0.3.2 Apple Silicon artifact with its matching checksum file. Verify the archive before extracting it into a temporary directory. Then run:

```sh
install_prefix=$(mktemp -d /private/tmp/kedvio-acceptance-install.XXXXXX)
cargo install --path . --locked --root "$install_prefix"
python3 tools/transcript-acceptance/run.py --kedvio "$install_prefix/bin/kedvio" --clean-install-prefix "$install_prefix" --stable-kedvio /path/to/verified-v0.3.2/kedvio --report /tmp/kedvio-acceptance.json
```

The harness fails when installed client versions differ from its pins. It creates fresh client and Kedvio state, uses only dummy credentials against a non-forwarding loopback fixture, reads only those newly generated sessions, and leaves the installed clients/configuration untouched. Claude emits two content blocks with repeated final usage; the test verifies one accepted message. It checks independent consent, replay/copies, privacy sentinels, disable/reset and new-history behavior. It also checks client-separated cache shares, explicitly reported write counts, explicit pricing assumptions, and disabled cache reporting without source access. Ordinary savings and outline/map/pack outputs must match the published stable binary exactly on the scratch project; budget failure must preserve an existing destination. The result contains binary hashes and counts, while raw fresh captures stay in a private temporary directory. Thinking/tool-execution workflows and real API billing are not claimed by this fixture.

## MCP server

The process suite is `cargo test --test mcp_stdio_test`. Repeat the isolated Mac acceptance against a **fresh install**, preserving existing client settings:

```sh
prefix=$(mktemp -d /private/tmp/kedvio-mcp-install.XXXXXX)
cargo install --path . --locked --root "$prefix"
python3 tools/mcp-acceptance/run.py --install-prefix "$prefix" \
  --stable-kedvio /path/to/verified/stable/kedvio \
  --report /private/tmp/kedvio-mcp-acceptance.json
```

The report records the binary, the requests, start-up times and sampled memory. It doesn't show that a particular editor works; test that in the editor.
