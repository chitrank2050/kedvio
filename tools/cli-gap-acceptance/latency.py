#!/usr/bin/env python3
"""Check the user-approved warm Mac core-hook latency contract in disposable state."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time


def summarize(name, metrics, samples):
    if len(samples) != 50:
        raise ValueError("exactly 50 measured samples required")
    if name in ["disabled", "passthrough"]:
        limit = 10
    elif name in ["fold_reused", "fold_distinct", "toon_reused", "toon_distinct"]:
        limit = 50
    else:
        raise ValueError("unknown latency scenario")
    ordered = sorted(samples)
    return {"name": name, "metrics": metrics, "p50_ms": statistics.median(samples),
            "p95_ms": ordered[47], "maximum_ms": ordered[-1], "samples_ms": samples,
            "limit_ms": limit, "passed": ordered[47] <= limit}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("this contract qualifies the measured Mac only")
    binary = (args.prefix / "bin/kedvio").resolve(strict=True)
    receipt = args.prefix / ".crates2.json"
    assert receipt.is_file(), "fresh Cargo installation receipt required"
    result = {"schema": 1, "binary": str(binary), "version": subprocess.check_output([str(binary), "--version"], text=True).strip(),
              "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
              "install_receipt_sha256": hashlib.sha256(receipt.read_bytes()).hexdigest(),
              "platform": platform.platform(), "machine": platform.machine(),
              "contract": {"approval": "explicit user approval in chat on November 12, 2026",
                           "passthrough_p95_ms": 10, "durable_transformation_p95_ms": 50,
                           "samples_per_row": 50, "warmups_per_row": 3, "percentile": "nearest rank"},
              "rows": [], "scope": "Warm Mac core-process elapsed time on fixed synthetic fixtures; no cold-cache, every-input or native-client scheduling guarantee"}
    for metrics in [False, True]:
        with tempfile.TemporaryDirectory(prefix="kedvio-latency-") as temporary:
            home = Path(temporary)
            env = {"HOME": str(home), "KEDVIO_ROOT": str(home / "state"),
                   "PATH": "/usr/bin:/bin", "TMPDIR": str(home), "NO_COLOR": "1"}

            def command(*arguments):
                return subprocess.run([str(binary), *arguments], env=env, cwd=home,
                                      capture_output=True, check=True, timeout=15)

            if metrics:
                command("metrics", "enable")
            for name in ["disabled", "passthrough", "fold_reused", "fold_distinct", "toon_reused", "toon_distinct"]:
                if name == "passthrough":
                    command("optimize", "enable", "--client", "claude")
                samples = []
                for sample in range(-3, 50):
                    if name.startswith("toon"):
                        rows = [{"id": item, "name": "synthetic item", "ok": True} for item in range(120)]
                        if name.endswith("distinct"):
                            for row in rows:
                                row["sample"] = sample
                        text = json.dumps(rows)
                    elif name in ["disabled", "passthrough"]:
                        text = "\n".join("unique synthetic line " + str(item) for item in range(120))
                    else:
                        text = "error fixture.rs:42 retry limit exceeded\n" * 120
                        if name.endswith("distinct"):
                            text += "sample=" + str(sample) + "\n"
                    payload = json.dumps({"tool_name": "Bash", "tool_response": {
                        "stdout": text, "stderr": "KEEP", "exitCode": 7}}).encode()
                    start = time.perf_counter()
                    output = subprocess.run([str(binary), "optimize-hook"], env=env, cwd=home,
                                            input=payload, capture_output=True, check=True, timeout=15)
                    elapsed = (time.perf_counter() - start) * 1000
                    if sample >= 0:
                        samples.append(elapsed)
                    if name in ["disabled", "passthrough"]:
                        assert not output.stdout
                    else:
                        value = json.loads(output.stdout)["hookSpecificOutput"]["updatedToolOutput"]
                        assert value["stderr"] == "KEEP" and value["exitCode"] == 7
                        artifact = re.search(r"kedvio expand ([a-f0-9]{12})", value["stdout"])
                        assert artifact and command("expand", artifact[1]).stdout == text.encode(), "Original retrieval differs"
                row = summarize(name, metrics, samples)
                row["original_retrieval"] = "all 53 transforming invocations exact" if name.startswith(("fold", "toon")) else "not needed: no replacement"
                result["rows"].append(row)
                print(name, metrics, round(row["p95_ms"], 3), row["passed"], flush=True)
    result["original_5ms_target_met"] = all(row["p95_ms"] < 5 for row in result["rows"])
    result["approved_contract_passed"] = all(row["passed"] for row in result["rows"])
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(result, indent=2) + "\n")
    if not result["approved_contract_passed"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
