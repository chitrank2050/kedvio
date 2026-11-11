"""Qualify installed management replay, interruption and explicit recovery with a fixture client."""
import json
import os
from pathlib import Path
import signal
import subprocess
import time


def check_management(binary, temporary):
    outcomes = []
    for interrupted in [False, True]:
        home = temporary / ("interrupted-management" if interrupted else "partial-management")
        home.mkdir()
        root = home / "state"
        receipts = root / "receipts"
        receipts.mkdir(parents=True)
        receipt = receipts / "ponytail-1_0_0.json"
        receipt.write_text(json.dumps({"schema_version": 1, "tool": "ponytail", "version": "1.0.0",
                                      "checksum": "client-owned", "installed_at": "2026-11-11T00:00:00Z",
                                      "paths": [], "clients": {"codex": {"entry_type": "plugin",
                                      "entry_name": "ponytail", "entry_content": {"marketplace_name": "ponytail"}}}}))
        client = home / "fixture-client"
        log = home / "invocations"
        pipe = home / "block"
        os.mkfifo(pipe)
        client.write_text("#!/bin/sh\nprintf 'invoked\\n' >> '" + str(log) + "'\n" +
                          ("read ignored < '" + str(pipe) + "'\n" if interrupted else "exit 77\n"))
        client.chmod(0o755)
        env = {"HOME": str(home), "KEDVIO_ROOT": str(root), "PATH": "/usr/bin:/bin",
               "TMPDIR": str(home), "NO_COLOR": "1"}
        commands = []

        def run(*arguments, code=0):
            result = subprocess.run([str(binary), *arguments], env=env, cwd=home,
                                    capture_output=True, text=True, timeout=15)
            assert result.returncode == code, (arguments, result.returncode, result.stdout, result.stderr)
            value = json.loads(result.stdout)
            commands.append({"arguments": list(arguments), "exit_code": result.returncode, "result": value})
            return value

        def plan():
            return run("manage", "plan", "--action", "remove-tool", "--tool-id", "ponytail",
                       "--managed-client", "codex", "--client-executable", str(client), "--json")

        preview = plan()
        args = ["manage", "apply", "--id", preview["id"], "--json"]
        if interrupted:
            process = subprocess.Popen([str(binary), *args], env=env, cwd=home,
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
            try:
                deadline = time.monotonic() + 10
                while not log.exists() and process.poll() is None and time.monotonic() < deadline:
                    time.sleep(0.01)
                assert log.exists(), "fixture client did not start"
            finally:
                os.killpg(process.pid, signal.SIGKILL)
                process.communicate(timeout=10)
            operation = run("manage", "operation", "--id", preview["id"], "--json")
            assert operation["status"] == "running"
            rejected = run(*args, code=1)
            assert rejected["error"]["code"] == "recovery_required"
        else:
            first = run(*args, code=1)
            assert first["status"] == "partial" and receipt.is_file()
        before = log.read_bytes()
        client.write_text("#!/bin/sh\nprintf 'recovered\\n' >> '" + str(log) + "'\nexit 0\n")
        replay = run(*args, code=1)
        if not interrupted:
            assert replay["status"] == "partial"
        assert log.read_bytes() == before and receipt.is_file()
        retry = plan()
        completed = run("manage", "apply", "--id", retry["id"], "--json")
        assert completed["status"] == "completed" and not receipt.exists()
        assert log.read_text() == "invoked\nrecovered\n"
        outcomes.append({"check": "interrupted_recovery" if interrupted else "partial_failure_recovery",
                         "status": "passed", "commands": commands})
    return {"status": "passed", "cases": outcomes,
            "scope": "real installed CLI with invented plugin receipt and fixture command; no native plugin service or personal client profiles"}
