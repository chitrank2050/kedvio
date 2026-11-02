#!/usr/bin/env python3
"""Deterministic large-table fidelity trials; no product mode or model calls."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import random
import subprocess
import tempfile
import time

spec = importlib.util.spec_from_file_location("controls", Path(__file__).with_name("run.py"))
controls = importlib.util.module_from_spec(spec)
spec.loader.exec_module(controls)
eligible = controls.input_eligible


def cases():
    rng = random.Random(61102)
    result = []
    scalars = [None, True, False, "true", "null", "", "a,b", "line\nbreak", 'a"b', "世界", "a\\b", 0, -123]
    for index in range(100):
        rows = [{"id": row, "value": rng.choice(scalars), "label": f"record-{row}"} for row in range(2 + index * 2)]
        result.append({"id": f"flat-{index:03}", "source": json.dumps(rows, ensure_ascii=False, indent=2)})
    for index, source in enumerate(['{"items":[1]}', '[{"a":1,"a":2},{"a":2}]',
            '[{"a":1e30},{"a":2}]', '[{"a":null},{"a":{}}]', '[{"a":-0},{"a":0}]',
            '[{"a":9007199254740993000000000},{"a":1}]', '[{"a":[]},{"a":[]}]']):
        result.append({"id": f"guard-{index:03}", "source": source})
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    import tiktoken
    import importlib.metadata
    encodings = {name: tiktoken.get_encoding(name) for name in ("cl100k_base", "o200k_base")}
    records = []
    for record in cases():
        row = {"id": record["id"], "sha256": hashlib.sha256(record["source"].encode()).hexdigest(),
               "eligible": eligible(record["source"]), "fidelity": None, "tokens": None, "wall_seconds": None}
        if row["eligible"]:
            with tempfile.TemporaryDirectory(prefix="toon-followup-") as temporary:
                fixture = Path(temporary) / "data.json"
                fixture.write_text(record["source"])
                start = time.monotonic()
                trial = subprocess.run([str(args.binary.resolve()), "data", str(fixture)], capture_output=True,
                                       text=True, timeout=10, check=True)
                row["wall_seconds"] = time.monotonic() - start
                actual = json.loads(trial.stdout)
                decoded = actual["decoded"]
                row["fidelity"] = decoded["status"] == "decoded" and controls.strict_value(record["source"]) == controls.strict_value(
                    json.dumps(decoded["value"], ensure_ascii=False, separators=(",", ":")))
                row["tokens"] = {fmt: {name: {kind: len(encoding.encode(document, disallowed_special=()))
                    for kind, document in documents.items()} for name, encoding in encodings.items()}
                    for fmt, documents in actual["documents"].items()}
        records.append(row)
    result = {"schema": 1, "seed": 61102, "generator": "tools/pack-evaluation/followup.py",
              "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "binary_sha256": hashlib.sha256(args.binary.read_bytes()).hexdigest(),
              "binary_bytes": args.binary.stat().st_size, "tokenizer": "tiktoken " + importlib.metadata.version("tiktoken"),
              "records": records, "summary": {"total": len(records), "eligible": sum(r["eligible"] for r in records),
              "exact_roundtrips": sum(r["fidelity"] is True for r in records),
              "guards_rejected": sum(not r["eligible"] for r in records)},
              "limits": ["Synthetic homogeneous tables only", "No model reconstruction or official conformance qualification",
                         "Subprocess probe timings are not integrated production pack costs", "No runtime selection policy adopted"]}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result["summary"]))


if __name__ == "__main__":
    main()
