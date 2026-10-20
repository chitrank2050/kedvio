#!/usr/bin/env python3
"""Reproduce synthetic fidelity and span probes; never loads user workspaces."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "tests/fixtures/pack-evaluation"


def strict_value(text):
    """Keep number spellings, object member order and duplicates independently of Rust."""
    return json.loads(text, parse_int=lambda s: ("number", s),
                      parse_float=lambda s: ("number", s), object_pairs_hook=lambda p: ("object", p))



def input_eligible(text):
    """Conservative source-only subset, before observing codec success or token counts."""
    def pairs(values):
        if len({key for key, _ in values}) != len(values):
            raise ValueError("duplicate member")
        return dict(values)

    def integer(value):
        number = int(value)
        if value == "-0" or not -(2 ** 63) <= number < 2 ** 63:
            raise ValueError("unsupported numeric spelling/range")
        return number

    def floating(_):
        raise ValueError("floating numeric lexemes outside this initial subset")

    try:
        value = json.loads(text, parse_int=integer, parse_float=floating, object_pairs_hook=pairs)
    except ValueError:
        return False
    return (isinstance(value, list) and len(value) >= 2 and isinstance(value[0], dict)
            and bool(value[0]) and all(isinstance(row, dict) and list(row) == list(value[0])
            and all(not isinstance(cell, (dict, list)) for cell in row.values()) for row in value))


def percentile(values, p):
    return sorted(values)[max(0, int(len(values) * p + 0.999999) - 1)]


def validate_manifest(manifest):
    seen = set()
    for record in manifest["records"]:
        path = CORPUS / record["path"]
        if (path.is_symlink() or not path.resolve().is_relative_to(CORPUS.resolve())
                or record["path"] in seen):
            raise ValueError("invalid or duplicate fixture path")
        seen.add(record["path"])
        if hashlib.sha256(path.read_bytes()).hexdigest() != record["sha256"]:
            raise ValueError(f"fixture hash mismatch: {record['path']}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--tokens", action="store_true")
    args = parser.parse_args()
    manifest = json.loads((CORPUS / "manifest.json").read_text())
    validate_manifest(manifest)
    tokenizers = {}
    if args.tokens:
        import tiktoken
        tokenizers = {name: tiktoken.get_encoding(name) for name in ("cl100k_base", "o200k_base")}
    output = {"schema": 1, "baseline": manifest["source_baseline"], "platform": platform.platform(),
              "binary_bytes": args.binary.stat().st_size, "source": [], "data": []}
    for record in manifest["records"]:
        path = CORPUS / record["path"]
        if record["path"].startswith("source/"):
            for engine in ("lexical", "syn", "tree-sitter"):
                env = dict(os.environ, EVALUATION_ENGINE=engine)
                result = subprocess.run([str(args.binary), "source", str(path)], env=env,
                                        capture_output=True, text=True, check=True, timeout=10)
                actual = json.loads(result.stdout)
                correct = (actual["status"] == "fallback") if record["fallback"] else (
                    actual["status"] == "parsed" and actual["spans"] == record["spans"])
                timings = actual.pop("latency_ns")
                output["source"].append(dict(path=record["path"], split=record["split"], engine=engine,
                    correct=correct, expected=record["spans"], expect_fallback=record["fallback"], actual=actual,
                    median_ns=statistics.median(timings), p95_ns=percentile(timings, .95)))
        else:
            result = subprocess.run([str(args.binary), "data", str(path)], capture_output=True,
                                    text=True, check=True, timeout=10)
            actual = json.loads(result.stdout)
            decoded = actual["decoded"]
            # Rust serializers may already have rounded values; compare against original lexemes.
            roundtrip = decoded["status"] == "decoded" and strict_value(path.read_text()) == strict_value(
                json.dumps(decoded["value"], ensure_ascii=False, separators=(",", ":")))
            measurements = {}
            for fmt, documents in actual["documents"].items():
                measurements[fmt] = {"estimated": {name: (len(text.encode()) + 3) // 4
                    for name, text in documents.items()}}
                for name, tokenizer in tokenizers.items():
                    measurements[fmt][name] = {key: len(tokenizer.encode(text, disallowed_special=()))
                        for key, text in documents.items()}
            output["data"].append(dict(path=record["path"], split=record["split"],
                roundtrip=roundtrip, hook_output=actual["hook"], input_eligible=input_eligible(path.read_text()), hook_eligible=actual["hook"] is not None,
                decoded=decoded, encoded=actual["encoded"], measurements=measurements))
    output["summary"] = {engine: {"exact_cases": sum(r["correct"] for r in output["source"] if r["engine"] == engine),
        "total": 40, "median_case_p95_ns": statistics.median(r["p95_ns"] for r in output["source"] if r["engine"] == engine)}
        for engine in ("lexical", "syn", "tree-sitter")}
    output["summary"]["toon"] = {"exact_roundtrips": sum(r["roundtrip"] for r in output["data"]), "total": len(output["data"])}
    controls = {row["path"]: row for row in output["data"]}
    output["summary"]["hook_root_collision"] = (controls["data/10-tiny.json"]["hook_output"] is not None and
        controls["data/10-tiny.json"]["hook_output"] == controls["data/17-root-object.json"]["hook_output"])
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(output["summary"], indent=2))


if __name__ == "__main__":
    main()
