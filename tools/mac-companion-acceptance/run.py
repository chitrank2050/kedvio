#!/usr/bin/env python3
"""Bounded packaging/startup checks for a newly built isolated test identity.

This does not automate or certify graphical interaction. Native input belongs
to the separately recorded computer-use acceptance, never this process check.
"""
import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import os
import signal
import time
import subprocess
import tempfile


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def retire_owned_tests(directory):
    """Retire only verified test bundles beneath the explicitly supplied scratch."""
    directory = directory.resolve(strict=True)
    if directory.parent != Path('/private/tmp'):
        raise ValueError("Test cleanup requires a dedicated direct child of /private/tmp")
    listing = subprocess.check_output(['/bin/ps', '-axo', 'pid=,comm='], text=True)
    retired = []
    for line in listing.splitlines():
        fields = line.strip().split(None, 1)
        if len(fields) != 2:
            continue
        pid, executable = int(fields[0]), Path(fields[1])
        try:
            actual = executable.resolve(strict=True)
            actual.relative_to(directory)
            bundle = actual.parents[2]
            if bundle.suffix != '.app' or actual.parent.name != 'MacOS':
                continue
            info = plistlib.loads((bundle / 'Contents/Info.plist').read_bytes())
            if not info.get('CFBundleIdentifier', '').startswith('com.kedvio.companion.test.'):
                continue
            expected = (bundle / 'Contents/MacOS' / info['CFBundleExecutable']).resolve(strict=True)
            if expected != actual:
                continue
            # Recheck PID identity immediately before targeting it.
            current = subprocess.check_output(['/bin/ps', '-p', str(pid), '-o', 'comm='], text=True).strip()
            if Path(current).resolve(strict=True) != actual:
                continue
            os.kill(pid, signal.SIGTERM)
            retired.append(pid)
        except (OSError, ValueError, KeyError, subprocess.CalledProcessError):
            continue
    deadline = time.monotonic() + 5
    while retired and time.monotonic() < deadline:
        active = subprocess.check_output(['/bin/ps', '-axo', 'pid='], text=True).split()
        remaining = [pid for pid in retired if str(pid) in active]
        if not remaining:
            return retired
        time.sleep(0.1)
    if retired and remaining:
        raise RuntimeError("Owned test app did not exit; no additional app was launched")
    return retired


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", type=Path, required=True)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--retire-test-apps-under", type=Path)
    args = parser.parse_args()
    retired = retire_owned_tests(args.retire_test_apps_under) if args.retire_test_apps_under else []
    app = args.app.resolve()
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    identity = info["CFBundleIdentifier"]
    if not identity.startswith("com.kedvio.companion.test."):
        raise ValueError("Use a newly built isolated test identity, not a normal app")
    binary = app / "Contents/MacOS" / info["CFBundleExecutable"]
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", str(app)], check=True, capture_output=True)
    receipt = {"retired_verified_test_pids": retired, "schema": 1, "identity": identity, "app_binary_sha256": sha(binary),
               "cli_sha256": sha(args.cli), "minimum_os_metadata": info["LSMinimumSystemVersion"],
               "bundle_bytes": sum(p.stat().st_size for p in app.rglob("*") if p.is_file()),
               "signature": "ad-hoc verified; not notarized", "graphical_acceptance": "not performed by this harness"}
    with tempfile.TemporaryDirectory(prefix="kedvio-app-startup-") as temporary:
        home = Path(temporary)
        env = {"HOME": str(home), "PATH": "/usr/bin:/bin", "TMPDIR": temporary,
               "LANG": "en_US.UTF-8", "KEDVIO_ROOT": str(home / "state")}
        version = subprocess.run([str(args.cli.resolve()), "--version"], env=env,
                                 capture_output=True, text=True, timeout=10, check=True)
        receipt["cli_version"] = version.stdout.strip()
        with (home / "app.log").open("wb") as log:
            process = subprocess.Popen([str(binary), "--test-home", str(home), "-selectedExecutable", str(args.cli.resolve()), "-selectedRoot", str(home / "state")], env=env, stdout=log, stderr=log)
            try:
                try:
                    code = process.wait(timeout=2)
                    raise RuntimeError(f"Companion exited during startup: {code}")
                except subprocess.TimeoutExpired:
                    receipt["startup"] = "process remained alive for two-second startup observation"
                alternate_temp = home / "alternate-tmp"
                alternate_temp.mkdir(mode=0o700)
                duplicate_env = dict(env, TMPDIR=str(alternate_temp))
                duplicate = subprocess.run([str(binary), "--test-home", str(home)],
                                           env=duplicate_env, stdout=log, stderr=log, timeout=5)
                if duplicate.returncode != 0 or process.poll() is not None:
                    raise RuntimeError("Repeated launch did not preserve the primary instance")
                receipt["repeated_launch"] = "different-TMPDIR duplicate exited; owned primary remained alive"
                sample = subprocess.run(["/bin/ps", "-p", str(process.pid), "-o", "rss="],
                                        capture_output=True, text=True, timeout=5)
                value = sample.stdout.strip()
                receipt["sample_rss_kib"] = int(value) if sample.returncode == 0 and value.isdigit() else None
                receipt["sample_note"] = "Single startup RSS sample, not idle/energy qualification"
            finally:
                process.terminate()
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=3)
            receipt["owned_startup_process_reaped"] = process.returncode is not None
            receipt["runtime_log_bytes"] = (home / "app.log").stat().st_size
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(receipt, indent=2) + "\n")


if __name__ == "__main__":
    main()
