#!/usr/bin/env python3
"""Compare fixed synthetic results through installed Kedvio and captured Headroom MCP calls."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time


def fixture(kind="json"):
    rows = [{"id": i + 1, "route": "/v1/jobs", "status": 503 if i == 97 else 200,
                       "latency_ms": 9041 if i == 97 else 12,
                       "request_id": "public-fixture-" + str(i + 1).zfill(3),
                       "message": "upstream unavailable; retry budget exhausted" if i == 97 else "completed"}
                      for i in range(120)]
    if kind == "json":
        return json.dumps(rows, indent=2)
    return "".join(("ERROR " + row["request_id"] if row["status"] == 503 else
                    "INFO " + (row["request_id"] if kind == "unique-log" else "completed")) +
                   " /v1/jobs status=" + str(row["status"]) + " latency_ms=" + str(row["latency_ms"]) +
                   " " + row["message"] + "\n" for row in rows)


def facts(text):
    required = ["public-fixture-098", "503", "9041", "upstream unavailable; retry budget exhausted"]
    return {"missing_literals": [value for value in required if value not in text],
            "outlier_fields_in_one_row": any(all(value in line for value in required) for line in text.splitlines())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kedvio", type=Path, required=True)
    parser.add_argument("--kind", choices=["json", "repeated-log", "unique-log"], default="json")
    parser.add_argument("--headroom-compressed", type=Path, required=True)
    parser.add_argument("--headroom-original", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    binary = args.kedvio.resolve(strict=True)
    source = fixture(args.kind)
    headroom = json.loads(args.headroom_compressed.read_text())
    original = json.loads(args.headroom_original.read_text())
    assert headroom["hash"] == original["hash"] and original["original_content"] == source
    with tempfile.TemporaryDirectory(prefix="kedvio-shared-compression-") as temporary:
        home = Path(temporary)
        env = {"HOME": str(home), "KEDVIO_ROOT": str(home / "state"), "PATH": "/usr/bin:/bin",
               "TMPDIR": str(home), "NO_COLOR": "1"}
        subprocess.run([str(binary), "optimize", "enable", "--client", "claude"], env=env,
                       capture_output=True, check=True, timeout=15)
        payload = json.dumps({"tool_name": "Bash", "tool_input": {"command": "fixture rows"},
                              "tool_response": {"stdout": source, "stderr": "", "interrupted": False}}).encode()
        start = time.monotonic()
        result = subprocess.run([str(binary), "optimize-hook"], env=env, input=payload,
                                capture_output=True, check=True, timeout=15)
        duration = time.monotonic() - start
        text = json.loads(result.stdout)["hookSpecificOutput"]["updatedToolOutput"]["stdout"] if result.stdout else source
        match = re.search(r"kedvio expand ([a-f0-9]{12})", text)
        if result.stdout:
            assert match, "recovery breadcrumb missing"
            retrieved = subprocess.run([str(binary), "expand", match[1]], env=env,
                                       capture_output=True, check=True, timeout=15).stdout
        else:
            retrieved = source.encode()
        assert retrieved == source.encode(), "Kedvio original retrieval differs"
    normalized = lambda value: len(json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode())
    report = {"schema": 1, "fixture": {"kind": args.kind, "description": "120 synthetic service results with one outlier",
               "sha256": hashlib.sha256(source.encode()).hexdigest(), "bytes": len(source.encode())},
              "kedvio": {"binary": str(binary), "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                         "mechanism": "installed optimize-hook TOON transformation with durable original",
                         "content_bytes": len(text.encode()), "serialized_result_bytes": len(result.stdout),
                         "replacement_emitted": bool(result.stdout),
                         "single_local_invocation_seconds": round(duration, 6),
                         "facts": facts(text), "exact_original_retrieval": True if result.stdout else "not needed: unchanged input",
                         "retrieval_response_bytes": len(retrieved)},
              "headroom": {"mechanism": "connected headroom_compress/headroom_retrieve MCP tools",
                           "implementation_version": "unavailable from tool response",
                           "content_bytes": len(headroom["compressed"].encode()),
                           "normalized_result_json_bytes": normalized(headroom),
                           "facts": facts(headroom["compressed"]), "exact_original_retrieval": True,
                           "normalized_retrieval_json_bytes": normalized(original),
                           "transforms": headroom.get("transforms"),
                           "captured_response": headroom,
                           "retrieval_hash": original["hash"],
                           "retrieved_original_sha256": hashlib.sha256(original["original_content"].encode()).hexdigest(),
                           "capture_sha256": hashlib.sha256(args.headroom_compressed.read_bytes()).hexdigest()},
              "limits": ["Fixed synthetic fixture; no broad winner, answer-quality, billing or cache claim",
                         "Headroom version/startup/dependency footprint and engine runtime were not exposed; MCP call time is not local engine time",
                         "Transport formats and persistence contracts differ; normalized JSON sizes are not measured MCP wire bytes",
                         "Headroom token/savings estimates are deliberately not mixed with byte counts or treated as billed savings",
                         "No raw RTK filtering is applied to this shared JSON-table input"]}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
