# Zero-Daemon Architecture

Kedvio is engineered as a **pure control plane**, not a background proxy. This document explains the architectural principles behind this design and why it provides superior reliability, performance, and privacy.

---

## The Problem with In-Path HTTP Proxies

Many token optimization tools operate as background HTTP proxies (e.g. listening on `http://localhost:8787`). In this proxy architecture:

```text
[Agent CLI] ---> (HTTP Proxy: localhost:8787) ---> [Anthropic / OpenAI API]
```

While functional, this model introduces severe trade-offs:

1. **Resident Memory Overhead:** A background Node or Python proxy consumes 150 MB to 500 MB of RAM continuously, even when you are not actively coding.
2. **Added Streaming Latency:** Every token sent and received must make a local TCP network hop, adding 20ms to 50ms of latency per token chunk.
3. **Session Failure Risk:** If the background proxy crashes, drops a connection, or runs out of memory, your agent session immediately hangs or errors out.
4. **Security & API Key Exposure:** The local HTTP proxy intercepts all raw authorization headers and secret keys in cleartext on your loopback interface.

---

## The Kedvio Model: Control Plane + Transient Hooks

Kedvio eliminates the background proxy entirely:

```text
+-------------------------------------------------------------------------+
|                      KEDVIO CONTROL PLANE (0 MB RAM)                    |
|  1. Configures format-preserving JSON/TOML settings                     |
|  2. Injects prompt-cache-aligned rules and schemas                      |
|  3. Registers native, transient sub-5ms hooks                           |
|  4. Exits immediately                                                   |
+-------------------------------------------------------------------------+
                                     |
                                     v
+-------------------------------------------------------------------------+
|                            RUNTIME PLANE                                |
|  [Agent CLI] ========================================> [LLM Provider]  |
|                       Direct HTTPS (0ms Latency)                        |
|                                                                         |
|  (Native Hook executes only when tool emits output; exits in <5ms)       |
+-------------------------------------------------------------------------+
```

### Key Architectural Invariants

1. **0 MB Resident RAM:** Kedvio never runs background daemons, cron daemons, or long-lived server processes. You execute `kedvio setup` or `kedvio optimize enable`, it mutates configuration files, and it terminates.
2. **0ms Added LLM Latency:** Your agent communicates directly with model endpoints over HTTPS. Kedvio never intercepts, routes, or buffers streaming LLM tokens.
3. **Sub-5ms Transient Execution:** When a tool runs (such as a Bash command in Claude Code), Kedvio's transient hook executes in sub-5ms, filters or folds the output, and immediately exits.
4. **Fail-Open Safety:** If a transient hook encounters malformed input or unexpected states, it fails open immediately, returning the raw output unmodified so your agent session is never interrupted.
