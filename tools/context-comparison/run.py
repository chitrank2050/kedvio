#!/usr/bin/env python3
"""Offline, explicit-binary comparison on hashed public synthetic inputs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]


def strict_json(text):
    """Preserve numeric spelling, duplicate members, types and ordering."""
    return json.loads(text, parse_int=lambda x: ("int", x),
                      parse_float=lambda x: ("float", x),
                      object_pairs_hook=lambda x: ("object", x))


def check_facts(text, required):
    return {"retained": [fact for fact in required if fact in text],
            "omitted": [fact for fact in required if fact not in text]}


def decode_bundle(text, fmt):
    if fmt == "json":
        records = json.loads(text)
        if not isinstance(records, list) or any(not isinstance(r, dict) or
                not isinstance(r.get("path"), str) or not isinstance(r.get("content"), str) for r in records):
            raise ValueError("unexpected bundle shape")
        return {r["path"]: r["content"] for r in records}
    if fmt == "xml":
        root = ET.fromstring(text)
        return {node.attrib["path"]: "".join(node.itertext()) for node in root.iter("file")}
    raise ValueError("unsupported format")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_for(manifest, manifest_path, record):
    base = manifest_path.parent / manifest["source_base"] if "source_base" in manifest else ROOT
    return base / record["source"]


def destination(workspace, relative):
    path = Path(relative)
    if path.is_absolute() or ".." in path.parts or "\\" in relative or not path.parts:
        raise ValueError("fixture destination must be a workspace-relative path")
    return workspace / path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, default=Path(__file__).with_name("manifest.json"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--kedvio", type=Path, required=True)
    parser.add_argument("--repomix", type=Path, help="Explicit isolated executable; never downloaded by this runner")
    parser.add_argument("--node-bin", type=Path, help="Isolated node directory for Repomix's env shebang")
    args = parser.parse_args()
    manifest = json.loads(args.manifest.read_text())
    tokenizers = {}
    tokenizer_version = None
    try:
        import tiktoken
        import importlib.metadata
        tokenizer_version = importlib.metadata.version("tiktoken")
        tokenizers = {n: tiktoken.get_encoding(n) for n in ("cl100k_base", "o200k_base")}
    except ImportError:
        pass
    result = {"schema": 1, "platform": platform.platform(), "manifest_sha256": sha(args.manifest),
              "cache_policy": "one warm-up; five warm process runs; no cold-cache claim",
              "tokenizer_version": tokenizer_version, "corpus": manifest.get("scope"), "provenance": manifest.get("provenance"), "cases": [],
              "unsupported": {"aider": "Agent-integrated identifier selection is not full-source packaging",
                              "headroom": "Request-pipeline optimization is not full-source workspace packaging",
                              "extraheadroom": "Desktop/runtime UX reference; no bundler benchmark"}}
    with tempfile.TemporaryDirectory(prefix="kedvio-comparison-") as temporary:
        base = Path(temporary)
        workspace = base / "workspace"
        workspace.mkdir()
        for record in manifest["fixtures"]:
            source = source_for(manifest, args.manifest, record)
            if sha(source) != record["sha256"]:
                raise ValueError("fixture hash mismatch")
            target = destination(workspace, record["path"])
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(source.read_bytes())
        for name, binary in (("kedvio", args.kedvio), ("repomix", args.repomix)):
            if binary is None or not binary.is_file():
                result["cases"].append({"tool": name, "status": "unavailable", "reason": "No explicit executable supplied"})
                continue
            binary = binary.resolve()
            (base / "home").mkdir(exist_ok=True)
            env = {"HOME": str(base / "home"), "PATH": str(args.node_bin or "/usr/bin") + ":/usr/bin:/bin",
                   "KEDVIO_ROOT": str(base / "state"), "NO_COLOR": "1", "CI": "1"}
            version = subprocess.run([str(binary), "--version"], env=env, capture_output=True,
                                     text=True, timeout=20, check=True).stdout.strip()
            runtime = None
            if name == "repomix" and args.node_bin:
                node = (args.node_bin / "node").resolve(strict=True)
                runtime = {"version": subprocess.run([str(node), "--version"], env=env, capture_output=True, text=True, timeout=10, check=True).stdout.strip(), "sha256": sha(node)}
            output = base / (name + ".xml")
            command = ([str(binary), "pack", str(workspace), "--format", "xml", "--output", str(output)]
                       if name == "kedvio" else [str(binary), str(workspace), "--style", "xml", "--parsable-style", "--output", str(output)])
            timings, rss = [], []
            for sample in range(6):
                start = time.monotonic()
                run = subprocess.run(["/usr/bin/time", "-l", *command], env=env, cwd=base,
                                     capture_output=True, timeout=60, check=True)
                if sample:
                    timings.append(time.monotonic() - start)
                    match = re.search(rb"(\d+)\s+maximum resident set size", run.stderr)
                    if match:
                        rss.append(int(match[1]))
            document = output.read_bytes().decode("utf-8")
            files = decode_bundle(document, "xml")
            facts = []
            for record in manifest["fixtures"]:
                content = files.get(record["path"])
                source_bytes = (workspace / record["path"]).read_bytes()
                source = source_bytes.decode("utf-8")
                facts.append({"path": record["path"], "included": content is not None,
                              "byte_preserved": content.encode("utf-8") == source_bytes if content is not None else False,
                              "source_text_retained": source in content if content is not None else False,
                              "equal_except_boundary_newlines": content.strip("\n") == source.strip("\n") if content is not None else False,
                              "data_preserved": (strict_json(content) == strict_json(source))
                              if content is not None and record["path"].endswith(".json") else None,
                              **check_facts(content or "", record.get("required", []))})
            result["cases"].append({"tool": name, "status": "measured", "version": version,
                "executable_sha256": sha(binary), "runtime": runtime, "mode": "full-source/default-screening/xml",
                "wall_seconds": {"median": statistics.median(timings), "min": min(timings), "max": max(timings)},
                "peak_rss_bytes": max(rss) if rss else None, "serialized_bytes": len(document.encode()),
                "tokens": {n: len(t.encode(document, disallowed_special=())) for n, t in tokenizers.items()} or None,
                "runtime_footprint_bytes": None, "runtime_footprint_reason": "Measure entire isolated prefix separately",
                "facts": facts})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
