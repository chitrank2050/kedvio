#!/usr/bin/env python3
"""Opt-in RTK version-transition acceptance using disposable state and real binaries."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tarfile
import tempfile
import time


PREVIOUS_SHA256 = "4fa025cc93a744b6963f4e53a008e5ba3f74b6a38061f4a47c639e1c3023e0db"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--previous-archive", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--allow-network", action="store_true")
    args = parser.parse_args()
    if not args.allow_network:
        parser.error("--allow-network is required: managed install/update downloads RTK")
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this pinned archive qualifies macOS arm64 only")
    assert sha256(args.previous_archive) == PREVIOUS_SHA256
    binary = (args.prefix / "bin/kedvio").resolve(strict=True)
    installation = args.prefix / ".crates2.json"
    assert installation.is_file(), "fresh Cargo installation receipt required"
    home = Path(tempfile.mkdtemp(prefix="kedvio-rtk-transitions-"))
    root = home / "state"
    env = {"HOME": str(home), "KEDVIO_ROOT": str(root), "PATH": "/usr/bin:/bin",
           "TMPDIR": str(home), "SHELL": "/bin/zsh", "NO_COLOR": "1"}
    report = {"schema": 1, "status": "running", "home": str(home), "binary": str(binary),
              "binary_sha256": sha256(binary), "installation_sha256": sha256(installation),
              "previous_archive_sha256": PREVIOUS_SHA256, "commands": [], "checks": [],
              "limitations": ["Previous version and ownership receipt are explicitly seeded fixtures from a verified official archive, not an old-version Kedvio install",
                              "Only RTK 0.48.0 to embedded 0.49.0, macOS arm64 and Claude configuration; no live client/provider qualification"]}

    def save():
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2) + "\n")

    def run(*arguments, code=0):
        start = time.monotonic()
        result = subprocess.run([str(binary), *arguments], env=env, cwd=home,
                                capture_output=True, text=True, timeout=240)
        report["commands"].append({"arguments": list(arguments), "exit_code": result.returncode,
                                   "seconds": round(time.monotonic() - start, 3),
                                   "stdout": result.stdout, "stderr": result.stderr})
        save()
        assert result.returncode == code, report["commands"][-1]
        return json.loads(result.stdout)

    def plan(action):
        return run("manage", "plan", "--action", action, "--tool-id", "rtk",
                   "--managed-client", "claude", "--json")

    def apply(preview):
        result = run("manage", "apply", "--id", preview["id"], "--json")
        assert result["status"] == "completed", result
        return result

    settings = home / ".claude/settings.json"
    settings.parent.mkdir()
    settings.write_text('{"user_setting":"KEEP"}\n')
    apply(plan("install-tool"))
    tool = root / "tools/rtk"
    current = tool / "current"
    current_binary = tool / "versions/0.49.0/rtk-bin"
    expected = sha256(current_binary)
    report["current_binary_sha256"] = expected
    older = tool / "versions/0.48.0"
    older.mkdir()
    with tarfile.open(args.previous_archive) as archive:
        member = archive.getmember("rtk")
        assert member.isfile() and member.size < 16 * 1024 * 1024
        with archive.extractfile(member) as source:
            (older / "rtk-bin").write_bytes(source.read())
    (older / "rtk-bin").chmod(0o755)
    report["previous_binary_sha256"] = sha256(older / "rtk-bin")
    assert subprocess.check_output([str(older / "rtk-bin"), "--version"], env=env, text=True).strip() == "rtk 0.48.0"
    receipt = json.loads((root / "receipts/rtk-0_49_0.json").read_text())
    receipt.update(version="0.48.0", checksum="sha256:" + PREVIOUS_SHA256)
    (root / "receipts/rtk-0_48_0.json").write_text(json.dumps(receipt))
    current.unlink()
    current.symlink_to(older, target_is_directory=True)
    cancelled = plan("update-tool")
    result = run("manage", "cancel", "--id", cancelled["id"], "--json")
    assert result["status"] == "cancelled"
    assert run("manage", "apply", "--id", cancelled["id"], "--json")["status"] == "cancelled"
    assert current.resolve() == older.resolve()
    report["checks"].append("cancelled_update_preserves_previous_binary")
    apply(plan("update-tool"))
    assert current.resolve() == current_binary.parent.resolve() and sha256(current_binary) == expected
    report["checks"].append("real_binary_update_to_catalog_pin")
    rollback = plan("rollback-tool")
    apply(rollback)
    assert current.resolve() == older.resolve()
    assert subprocess.check_output([str(current / "rtk-bin"), "--version"], env=env, text=True).strip() == "rtk 0.48.0"
    # Completed replay must not overwrite unrelated settings written afterward.
    value = json.loads(settings.read_text())
    value["after_rollback"] = "KEEP"
    settings.write_text(json.dumps(value))
    apply(rollback)
    assert json.loads(settings.read_text())["after_rollback"] == "KEEP"
    report["checks"].append("real_binary_rollback_and_idempotent_replay")
    apply(plan("update-tool"))
    assert sha256(current / "rtk-bin") == expected
    apply(plan("remove-tool"))
    assert not tool.exists()
    assert json.loads(settings.read_text()) == {"user_setting": "KEEP", "after_rollback": "KEEP", "hooks": {}}
    retained = list((root / "backups").glob("tool-removal-*/rtk/versions/*/rtk-bin"))
    assert {sha256(path) for path in retained} == {expected, report["previous_binary_sha256"]}
    report["checks"].append("both_real_versions_retained_after_removal")
    report["status"] = "passed"
    save()
    print(json.dumps({"status": report["status"], "checks": report["checks"]}))


if __name__ == "__main__":
    main()
