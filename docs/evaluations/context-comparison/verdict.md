# Small synthetic comparison results

On the frozen six-file control, both tools included every expected file and preserved all four JSON fixtures and the declared source facts. No model reconstruction, repository relevance or broad security result is inferred.

| Full-source XML        | Median warm wall time | Maximum sampled process RSS | Complete bytes | cl100k_base / o200k_base |
| ---------------------- | --------------------- | --------------------------- | -------------- | ------------------------ |
| Kedvio candidate 0.3.2 | 17.9 ms               | 11,190,272                  | 16,366         | 4,944 / 4,944            |
| Repomix 1.18.1         | 182.1 ms              | 169,525,248                 | 18,153         | 5,294 / 5,294            |

These observations support low startup overhead for this small Kedvio workload, not a universal speed or savings claim. The outputs have different default metadata. Larger public repositories, structural modes and downstream answer quality are unqualified. Both encodings coincidentally returned identical counts on these inputs.

See [raw records](results.json) for versions, executable hashes, timing ranges, file controls and unknown fields, and [method](method.md) for reproduction and limitations. Any UI or product claim must preserve that scope.
