# Context comparison method

Observed 2026-11-02 on this Apple Silicon Mac. The [manifest](../../../tools/context-comparison/manifest.json) freezes six public synthetic inputs reused from the earlier evaluation: two Rust snippets and four JSON tables. This is a small full-source control, not a representative repository benchmark or model-quality evaluation.

Kedvio was freshly installed from the local candidate into a disposable prefix. Repomix 1.18.1 (MIT, npm integrity `sha512-XtV1qD6akJSigQ3fBRex5v+rWcGa4i9cm2FL/M/PEtzO3u1uDiso3CtNbhlZiMIqJstAdy8mj2m1ynOzNnNB3g==`) was installed separately with lifecycle scripts disabled, using Node 24.14.0. No dependency was added to Kedvio's runtime or project. Its lockfile remains in the temporary prefix, not the product.

Both tools process the same temporary directory using default screening and XML output. Repomix uses documented parsable XML escaping; metadata remains enabled. Complete document overhead is included. One warm-up precedes five warm process runs measured with macOS `/usr/bin/time -l`. Different metadata/implementation defaults remain a confounder; the results do not isolate individual algorithms. No cold-cache claim is made.

The independent parser checks file inclusion, declared source substrings and exact JSON value/type/member/number-spelling preservation. These controls do not prove semantic source equivalence or redaction completeness. Token counts use tiktoken 0.12.0, cl100k_base and o200k_base. No provider/model API is called.

The [runner](../../../tools/context-comparison/README.md) reproduces the experiment. Resource rows are per-process RSS, not total application memory; installation footprint is recorded separately. Aider maps, Headroom request-pipeline optimization and ExtraHeadroom's desktop lifecycle are different tasks and are not assigned bundling scores.
