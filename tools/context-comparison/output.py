#!/usr/bin/env python3
"""Compare replayed raw command output, a pinned RTK and RTK plus installed Kedvio."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kedvio", type=Path, required=True)
    parser.add_argument("--rtk", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    binary = args.kedvio.resolve(strict=True)
    rtk = args.rtk.resolve(strict=True)
    fixtures = Path(__file__).resolve().parents[2] / "tests/fixtures/optimizer"
    cases = [
        ("cargo-warnings", ["cargo", "build"], fixtures / "cargo_build_warnings.txt", 0,
         ["unused variable", "src/parser/context.rs:24:9", "unused_counter", "src/state/metrics.rs:18:5"]),
        ("pytest-failure", ["pytest"], fixtures / "pytest_output.txt", 1,
         ["test_stream", "tests/test_stream.py:42", "expected chunk", "1 failed", "11 passed"]),
    ]
    result = {"schema": 1, "platform": platform.platform(), "cases": [],
              "kedvio": {"path": str(binary), "sha256": digest(binary)},
              "rtk": {"path": str(rtk), "sha256": digest(rtk)},
              "scope": "replayed synthetic stdout through actual pinned command filters; no real build, model or billing evaluation",
              "samples": "one warm-up, five warm runs per mode; serialized bytes/4 rounded up is an estimate"}
    with tempfile.TemporaryDirectory(prefix="kedvio-output-comparison-") as directory:
        home = Path(directory)
        executable_dir = home / "fixture-bin"
        executable_dir.mkdir()
        for name in ["cargo", "pytest"]:
            command = executable_dir / name
            command.write_text('#!/bin/sh\n/bin/cat "$FIXTURE_PATH"\nexit "$FIXTURE_EXIT"\n')
            command.chmod(0o700)
        state = home / "state"
        state.mkdir()
        (state / "optimizer.enabled").write_text("enabled\n")
        env = {"HOME": str(home), "PATH": str(executable_dir) + ":/usr/bin:/bin",
               "KEDVIO_ROOT": str(state), "XDG_DATA_HOME": str(home / "data"),
               "XDG_CONFIG_HOME": str(home / "config"), "TMPDIR": directory,
               "NO_COLOR": "1", "TERM": "dumb"}
        for name, record in [("kedvio", binary), ("rtk", rtk)]:
            result[name]["version"] = subprocess.check_output([str(record), "--version"], env=env, text=True).strip()
        for name, command, fixture, exit_code, facts in cases:
            case_env = {**env, "FIXTURE_PATH": str(fixture), "FIXTURE_EXIT": str(exit_code)}
            rows = []
            for mode in ["raw", "rtk", "rtk-plus-kedvio"]:
                samples = []
                retrieval = None
                for sample in range(6):
                    start = time.perf_counter()
                    invocation = ([str(rtk)] if mode != "raw" else []) + command
                    run = subprocess.run(invocation, env=case_env, cwd=home, capture_output=True, timeout=10)
                    response = {"stdout": run.stdout.decode(), "stderr": run.stderr.decode(), "exitCode": run.returncode}
                    before = response["stdout"]
                    if mode == "rtk-plus-kedvio":
                        payload = json.dumps({"tool_name": "Bash", "tool_input": {"command": "synthetic replay"},
                                              "tool_response": response}).encode()
                        transformed = subprocess.run([str(binary), "optimize-hook"], input=payload,
                                                     env=env, cwd=home, capture_output=True, timeout=10, check=True)
                        if transformed.stdout:
                            response = json.loads(transformed.stdout)["hookSpecificOutput"]["updatedToolOutput"]
                    elapsed = time.perf_counter() - start
                    if sample:
                        samples.append(elapsed)
                    if mode == "rtk-plus-kedvio" and response["stdout"] != before:
                        # Verify the original at this boundary: filtered RTK output,
                        # not the command output already discarded by RTK.
                        identifier = hashlib.sha256(before.encode()).hexdigest()
                        expanded = subprocess.check_output([str(binary), "expand", identifier], env=env, cwd=home, timeout=10)
                        retrieval = expanded == before.encode()
                        assert retrieval, "filtered original must be recoverable"
                text = response["stdout"] + "\n" + response["stderr"]
                serialized = json.dumps(response, separators=(",", ":"), ensure_ascii=False).encode()
                rows.append({"mode": mode, "exit_code": response["exitCode"],
                             "exit_preserved": response["exitCode"] == exit_code,
                             "serialized_bytes": len(serialized), "estimated_tokens": (len(serialized) + 3) // 4,
                             "median_ms": round(statistics.median(samples) * 1000, 3),
                             "retained": [fact for fact in facts if fact in text],
                             "omitted": [fact for fact in facts if fact not in text],
                             "filtered_original_retrieval": retrieval,
                             "output_sha256": hashlib.sha256(serialized).hexdigest()})
            result["cases"].append({"name": name, "command": command, "fixture_sha256": digest(fixture),
                                    "required_facts": facts, "rows": rows})
    result["limits"] = ["No provider-billed savings or model answer quality measured",
                       "RTK is the managed pin, not the latest upstream release",
                       "Null retrieval means no Kedvio transformation required retrieval",
                       "Headroom/LLMLingua executions and broader command coverage remain unavailable"]
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps([{"case": c["name"], "rows": c["rows"]} for c in result["cases"]]))


if __name__ == "__main__":
    main()
