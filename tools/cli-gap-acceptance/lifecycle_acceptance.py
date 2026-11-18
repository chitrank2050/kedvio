"""Exercise installed CLI ownership, consent and local rollback with synthetic state."""
import json
from pathlib import Path
import shutil
import subprocess


def check_lifecycle(binary, temporary):
    home = temporary / "lifecycle-home"
    home.mkdir()
    root = home / "state"
    env = {"HOME": str(home), "PATH": "/usr/bin:/bin", "TMPDIR": str(temporary),
           "KEDVIO_ROOT": str(root), "NO_COLOR": "1"}
    commands = []

    def run(*args, success=True):
        result = subprocess.run([str(binary), *args], env=env, cwd=home,
                                capture_output=True, timeout=15)
        assert success == (result.returncode == 0), (args, result.stderr.decode(errors="replace"))
        commands.append({"arguments": list(args), "exit_code": result.returncode})
        return result

    settings = home / ".claude/settings.json"
    settings.parent.mkdir()
    settings.write_text('{"user_setting":"KEEP"}\n')
    run("setup", "--preset", "recommended", "--client", "claude", "--dry-run", "--yes", "--json")
    assert json.loads(settings.read_text()) == {"user_setting": "KEEP"}
    run("optimize", "enable", "--client", "claude")
    owned = settings.read_bytes()
    customized = json.loads(owned)
    customized["hooks"]["PostToolUse"][0]["hooks"][0]["command"] += " --user-customization"
    settings.write_text(json.dumps(customized))
    changed = settings.read_bytes()
    run("optimize", "disable", "--client", "claude", success=False)
    assert settings.read_bytes() == changed
    receipt = root / "receipts/claude_code_hook_kedvio-output-optimizer.json"
    assert receipt.is_file()
    settings.write_bytes(owned)
    run("optimize", "disable", "--client", "claude")
    assert not receipt.exists() and json.loads(settings.read_text())["user_setting"] == "KEEP"

    run("metrics", "enable")
    recording = ["metrics-record", "--source", "fixture", "--client", "claude",
                 "--tool", "bash", "--input-bytes", "120", "--output-bytes", "30"]
    run(*recording)
    assert json.loads(run("savings", "--json").stdout)["event_count"] == 1
    run("metrics", "disable")
    run(*recording)
    assert json.loads(run("savings", "--json").stdout)["event_count"] == 1
    source = home / "synthetic-transcripts"
    source.mkdir()
    fixture = Path(__file__).resolve().parents[2] / "tests/fixtures/transcripts/qualified/claude-2.1.285.jsonl"
    shutil.copyfile(fixture, source / "fixture.jsonl")
    run("metrics", "transcripts", "--client", "claude", "enable", "--root", str(source), "--history", "existing")
    run("metrics", "transcripts", "--client", "claude", "refresh", "--root", str(source), "--json")
    original_source = (source / "fixture.jsonl").read_bytes()
    run("metrics", "transcripts", "--client", "claude", "disable")
    run("metrics", "transcripts", "--client", "claude", "refresh", "--root", str(source), "--json", success=False)
    assert (source / "fixture.jsonl").read_bytes() == original_source

    tool = root / "tools/rtk"
    for version in ["1.0.0", "2.0.0"]:
        (tool / "versions" / version).mkdir(parents=True)
    (tool / "current").symlink_to(tool / "versions/2.0.0", target_is_directory=True)
    run("rollback", "rtk")
    assert (tool / "current").resolve() == (tool / "versions/1.0.0").resolve()
    run("rollback", "rtk")
    assert (tool / "current").resolve() == (tool / "versions/2.0.0").resolve()
    run("repair", "--dry-run", "--yes")
    run("uninstall", "--dry-run", "--yes")
    assert (tool / "current").is_symlink() and settings.is_file()
    # No real tool artifacts were installed: only local rollback is qualified.
    shutil.rmtree(tool)
    run("uninstall", "--yes")
    assert json.loads(settings.read_text())["user_setting"] == "KEEP"
    assert (source / "fixture.jsonl").read_bytes() == original_source
    return {"status": "passed", "commands": commands,
            "checks": ["setup_preview", "optimizer_drift_retry", "independent_consent",
                       "local_retained_version_rollback", "repair_preview", "uninstall_preserves_user_data"],
            "limitations": ["No real tool download, update or repair installation was exercised",
                            "Rollback directories are synthetic; no artifact compatibility claim"]}
