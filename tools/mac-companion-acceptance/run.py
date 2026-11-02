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
import subprocess
import tempfile


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", type=Path, required=True)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    app = args.app.resolve()
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    identity = info["CFBundleIdentifier"]
    if not identity.startswith("com.kedvio.companion.test."):
        raise ValueError("Use a newly built isolated test identity, not a normal app")
    binary = app / "Contents/MacOS" / info["CFBundleExecutable"]
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", str(app)], check=True, capture_output=True)
    receipt = {"schema": 1, "identity": identity, "app_binary_sha256": sha(binary),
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
            process = subprocess.Popen([str(binary), "--workspace"], env=env, stdout=log, stderr=log)
            try:
                try:
                    code = process.wait(timeout=2)
                    raise RuntimeError(f"Companion exited during startup: {code}")
                except subprocess.TimeoutExpired:
                    receipt["startup"] = "process remained alive for two-second startup observation"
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
