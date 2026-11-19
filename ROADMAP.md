# Kedvio future roadmap

[PLAN.md](PLAN.md) is the sole active v0.4.0 CLI release contract. This document records possible work beyond that release; it supplies no additional v0.4.0 gates. The previous roadmap is preserved in Git through `ddd7669:ROADMAP.md`.

## Platform and distribution expansion

- Linux builds, platform paths and installation qualification.
- Public repository/history topology, app privacy and download/update continuity.
- Public Homebrew/crates.io distribution after explicit launch authorization.
- A CI token-budget action with its own supported-input and budget contract.

These require separate approved implementation scope. Public distribution remains disabled until its explicit policy and authorization requirements are met.

## Optional app

App development, native graphical/accessibility/resource acceptance and any private-repository extraction remain separate from the CLI release. Preserve existing app files and interfaces; no app move or changes are authorized by the CLI contract.

## Deferred native IDE acceptance (after v0.4.0)

Cursor, Devin, legacy Windsurf and Claude Desktop retain existing configuration/protocol adapters. Native compatibility claims require their own pinned client acceptance before being advertised. The v0.4.0 contract retains the existing VS Code/Antigravity scope.

## New feature proposals

Additional semantic navigation, parser/codec replacements, exact runtime tokenization, model compression or new account/provider integrations require a demonstrated product need and an explicit new scope. No adoption version or unfinished v0.4.0 promise is assigned here. Existing experiments remain historical evidence.

### Codebase Memory on demand

Evaluate one workflow first: find callers across files using a local graph query. Keep Kedvio's built-in outline, map and pack as the default. Use a one-shot upstream command only after verifying first and repeated queries, index location and retention, and process exit without a detached daemon in a fresh home. Compare the result with Kedvio map on the same fixture to check whether the graph adds useful relationships. Keep daemon-backed MCP registration a separate explicit choice. Reuse a single qualified binary if both modes work.
