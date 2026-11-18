---
title: "Process architecture"
description: "Process architecture usage, behavior and limits for the Kedvio CLI."
slug: "concepts/zero-daemon-architecture"
---

Ordinary Kedvio CLI commands and transient hooks exit after their work. Kedvio core does not install an in-path HTTP proxy or detached daemon. Separately selected Codebase Memory 0.10.8 is an explicit third-party exception: its own detached local daemon is disclosed before apply. It is excluded from the recommended bundle. The coding client retains its own provider connection.

## Process lifetimes

| Operation                               | Lifetime and resources                                                                                                           |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| Setup, diagnostics, packing and mapping | A command process uses CPU and memory while running, then exits.                                                                 |
| Output hook                             | A transient process inspects one bounded payload; supported transformations may also persist an original artifact.               |
| `serve --mcp`                           | An explicit client-launched stdio child stays alive for its session and consumes memory while active.                            |
| Managed tools                           | Their own processes and language servers have independent resource requirements; Codebase Memory starts a detached local daemon. |

Avoiding an in-path proxy removes a Kedvio network interception layer. It does not imply zero local processing time, zero active memory or a universal performance advantage over other architectures.

## Latency and failure behavior

The approved warm Mac core-hook acceptance limits are p95 ≤10ms for passthrough and ≤50ms for durable transformations on fixed fixtures. The historical sub-5ms target was not achieved by all measured paths. These results do not guarantee cold-start, native-client scheduling or other-machine latency. Artifact persistence, encoding, process startup and optional metrics contribute to execution time. Measure the installed binary and distinguish first invocation, warm invocation and no-op work from transforming work.

Malformed or unsupported optimizer payloads produce no replacement. Original output retrieval depends on the local artifact store; bounded credential screening does not turn stored artifacts into aggregate metrics. See [output optimization](../guides/token-optimization.md) and [storage](storage-and-privacy.md).

## Explicit stdio access

The [MCP server](../reference/mcp-server.md) exposes scoped workspace tools with explicit roots and separate artifact grants. It is a session process, not a detached service. No network listener or provider credential is needed for those local stdio tools.
