"""Installed reset consent checks using only invented private RTK state."""
import json
from pathlib import Path
import subprocess


def check_privacy(binary: Path, home: Path):
    base = home / "reset-privacy"
    base.mkdir()
    root = base / "state"
    rtk = root / "tools/rtk/current/rtk"
    rtk.parent.mkdir(parents=True)
    called = base / "rtk-calls"
    rtk.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$RTK_CALL_LOG"\nexit "${RTK_FIXTURE_EXIT:-0}"\n')
    rtk.chmod(0o700)
    env = {"HOME": str(base), "KEDVIO_ROOT": str(root), "PATH": "/usr/bin:/bin",
           "RTK_CALL_LOG": str(called), "NO_COLOR": "1"}

    def run(*arguments, success=True):
        result = subprocess.run([str(binary), *arguments], env=env, capture_output=True, timeout=10)
        assert (result.returncode == 0) == success, result.stderr.decode(errors="replace")
        return result

    run("metrics", "enable")
    run("metrics", "reset", "--yes")
    assert not called.exists(), "local-only reset invoked an external RTK command"
    run("metrics", "reset", "--yes", "--all")
    assert called.read_text().splitlines() == ["gain --reset --yes"]
    env["RTK_FIXTURE_EXIT"] = "7"
    failed = run("metrics", "reset", "--yes", "--all", success=False)
    assert b"Kedvio metrics were deleted, but RTK statistics could not be reset" in failed.stderr
    assert b"statistics were reset" not in failed.stdout
    report = json.loads(run("savings", "--json").stdout)
    assert report["event_count"] == 0
    return {"local_reset_keeps_external_rtk": "pass", "explicit_reset_arguments": "pass",
            "external_failure_reports_local_completion": "pass",
            "scope": "installed CLI; invented RTK executable/private state; no shared history paths accessed"}
