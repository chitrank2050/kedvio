#!/usr/bin/env python3
"""Opt-in stable-installer to candidate lifecycle qualification in a disposable home."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import sqlite3
import subprocess
import tempfile
import time


STABLE_SHA256 = "e1313ef9f762974e13c51161ec05dd1a9ec7683ea61440e5f8d99d9833b49ea0"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--stable", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--allow-network", action="store_true")
    parser.add_argument("--catalogue-matrix", action="store_true", help="Exercise all declared non-plugin client configuration routes")
    args = parser.parse_args()
    if not args.allow_network:
        parser.error("--allow-network required: the real installers download managed runtimes/packages")
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this qualification is scoped to macOS arm64")
    assert sha256(args.stable) == STABLE_SHA256, "published stable binary checksum mismatch"
    binary = (args.prefix / "bin/kedvio").resolve(strict=True)
    installation = args.prefix / ".crates2.json"
    assert installation.is_file(), "fresh Cargo installation receipt required"
    home = Path(tempfile.mkdtemp(prefix="kedvio-stable-lifecycle-"))
    root = home / "state"
    private_history = home / "explicit-private-rtk.db"
    with sqlite3.connect(private_history) as connection:
        connection.execute("CREATE TABLE fixture_marker (value TEXT)")
        connection.execute("INSERT INTO fixture_marker VALUES ('PRESERVE')")
    private_history.chmod(0o600)
    private_history_sha256 = sha256(private_history)
    fixture_bin = home / "fixture-bin"
    fixture_bin.mkdir()
    claude = fixture_bin / "claude"
    claude.write_text('#!/bin/sh\nif [ "$1" = "--version" ]; then echo "fixture-claude 0.0.0"; fi\nexit 0\n')
    claude.chmod(0o700)
    settings = home / ".claude/settings.json"
    settings.parent.mkdir()
    settings.write_text('{"user_setting":"KEEP"}\n')
    env = {"HOME": str(home), "KEDVIO_ROOT": str(root), "PATH": f"{fixture_bin}:/usr/bin:/bin",
           "TMPDIR": str(home), "SHELL": "/bin/zsh", "NO_COLOR": "1", "RTK_DB_PATH": str(private_history),
           "CLAUDE_CONFIG_DIR": str(home / ".claude"), "CODEX_HOME": str(home / ".codex")}
    report = {"schema": 1, "status": "running", "home": str(home), "binary": str(binary),
              "binary_sha256": sha256(binary), "installation_sha256": sha256(installation),
              "stable_binary": str(args.stable), "stable_binary_sha256": STABLE_SHA256,
              "explicit_rtk_history": str(private_history), "explicit_rtk_history_sha256": private_history_sha256,
              "commands": [], "checks": [], "tools": {},
              "limitations": ["The published stable installer creates the initial state; receipts are not seeded",
                              "Claude is an invented executable for configuration/plugin protocol only; no native client or provider is qualified",
                              "Only installed catalog pins on macOS arm64; same-version repair/removal is not cross-version package rollback",
                              "Third-party package installation uses registry integrity rather than Kedvio archive checksum receipts",
                              "Published stable setup stdout includes smoke-test/log text before its JSON; this harness captures it verbatim without claiming JSON purity"]}

    def save():
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2) + "\n")

    def run(executable, *arguments, timeout=300, expected=0, env_override=None, cwd_override=None, input_text=None):
        start = time.monotonic()
        try:
            result = subprocess.run([str(executable), *arguments], env={**env, **(env_override or {})}, cwd=cwd_override or home,
                                    capture_output=True, text=True, timeout=timeout, input=input_text)
        except subprocess.TimeoutExpired as error:
            report["commands"].append({"executable": str(executable), "arguments": list(arguments),
                                       "error": f"timeout after {timeout}s"})
            save()
            raise RuntimeError("bounded installer timeout") from error
        report["commands"].append({"executable": str(executable), "arguments": list(arguments),
                                   "exit_code": result.returncode, "seconds": round(time.monotonic() - start, 3),
                                   "stdout": result.stdout, "stderr": result.stderr})
        save()
        assert result.returncode == expected, report["commands"][-1]
        return json.loads(result.stdout) if result.stdout.strip().startswith("{") else result.stdout.strip()

    def plan(action, tool):
        return run(binary, "manage", "plan", "--action", action, "--tool-id", tool,
                   "--managed-client", "claude", "--json")

    def apply(preview):
        result = run(binary, "manage", "apply", "--id", preview["id"], "--json", timeout=600)
        assert result["status"] == "completed", result

    def tool_evidence(tool):
        current = root / "tools" / tool / "current"
        if tool == "context7":
            package = current / "node_modules/@upstash/context7-mcp"
            entry = package / "dist/index.js"
            version = json.loads((package / "package.json").read_text())["version"]
            assert version == "4.0.6"
            runtime = root / "runtimes/node/bin/node"
            runtime_version = run(runtime, "--version")
            run(binary, "mcp", "check", "context7", "--client", "claude")
        elif tool == "markitdown":
            entry = current / "venv/bin/markitdown"
            runtime = current / "venv/bin/python"
            runtime_version = run(runtime, "--version")
            version = run(runtime, "-c", "import importlib.metadata; print(importlib.metadata.version('markitdown'))")
            assert version == "0.1.2"
            run(entry, "--version")
        else:
            entry = current / "rtk"
            runtime = current / "rtk-bin"
            runtime_version = run(runtime, "--version")
            version = run(entry, "--version")
            assert version == runtime_version == "rtk 0.49.0"
        return {"version": version, "entrypoint": str(entry), "entrypoint_sha256": sha256(entry),
                "runtime": str(runtime), "runtime_sha256": sha256(runtime), "runtime_version": runtime_version}

    try:
        report["stable_version"] = run(args.stable, "--version")
        report["candidate_version"] = run(binary, "--version")
        run(args.stable, "setup", "--client", "claude", "--yes", "--json", timeout=1200)
        assert json.loads(settings.read_text())["user_setting"] == "KEEP"
        assert sha256(private_history) == private_history_sha256
        report["checks"].append("published_stable_setup_preserves_unrelated_config")
        if args.catalogue_matrix:
            env["PATH"] = f"/opt/homebrew/bin:{fixture_bin}:/usr/bin:/bin"
        setup_selection = ("--preset", "recommended") if args.catalogue_matrix else ("--tools", "markitdown,context7,rtk")
        setup_result = run(binary, "setup", *setup_selection, "--client", "claude", "--yes", "--json", "--compact", timeout=120)
        assert isinstance(setup_result, dict), "candidate setup stdout must be exactly one JSON object"
        report["checks"].append("candidate_setup_compact_completes_with_pure_json")
        if args.catalogue_matrix:
            report["limitations"][1] = "Published stable setup uses a fixture Claude executable; catalogue native plugin operations use explicit real Claude/Codex executables. No native LLM/provider session is qualified."
            from catalogue_matrix import qualify
            qualify(report, binary, home, root, env, run, save)
            assert all(row["status"] == "passed" for row in report["catalogue_routes"])
        for tool in (() if args.catalogue_matrix else ("context7", "markitdown", "rtk")):
            receipts = list((root / "receipts").glob(f"{tool}-*.json"))
            assert receipts, f"stable installer created no {tool} receipt"
            report["tools"][tool] = {"stable_receipts": [p.name for p in receipts],
                                      "stable_receipt_hashes": [sha256(p) for p in receipts],
                                      "before_repair": tool_evidence(tool)}
            if tool == "rtk":
                wrapper = root / "tools/rtk/current/rtk"
                assert "/tmp/rtk-history.db" in wrapper.read_text()
                report["tools"][tool]["stable_wrapper_has_shared_fallback"] = True
            stale = plan("repair-tool", tool)
            value = json.loads(settings.read_text())
            value[f"after_{tool}_review"] = "PRESERVE"
            settings.write_text(json.dumps(value))
            refused = run(binary, "manage", "apply", "--id", stale["id"], "--json", expected=1)
            assert refused["error"]["code"] == "stale_plan", refused
            apply(plan("repair-tool", tool))
            report["tools"][tool]["after_repair"] = tool_evidence(tool)
            if tool == "rtk":
                assert "RTK_DB_PATH" not in wrapper.read_text()
                assert "/tmp/rtk-history.db" not in wrapper.read_text()
                assert sha256(private_history) == private_history_sha256
                report["checks"].append("explicit_rtk_repair_replaces_legacy_wrapper_without_changing_private_storage")
            assert json.loads(settings.read_text())[f"after_{tool}_review"] == "PRESERVE"
            report["checks"].append(f"{tool}_stable_receipt_repair_and_stale_plan_refusal")
            apply(plan("remove-tool", tool))
            assert not list((root / "receipts").glob(f"{tool}-*.json"))
            assert not (root / "tools" / tool).exists()
            assert json.loads(settings.read_text())["user_setting"] == "KEEP"
            assert json.loads(settings.read_text())[f"after_{tool}_review"] == "PRESERVE"
            report["checks"].append(f"{tool}_owned_removal_preserves_user_settings")
        assert sha256(private_history) == private_history_sha256
        report["checks"].append("explicit_rtk_storage_unchanged_after_all_lifecycle_actions")
        report["status"] = "passed"
    except Exception as error:
        report["status"] = "failed"
        report["failure"] = str(error)
        raise
    finally:
        save()
    print(json.dumps({"status": report["status"], "checks": report["checks"]}))


if __name__ == "__main__":
    main()
