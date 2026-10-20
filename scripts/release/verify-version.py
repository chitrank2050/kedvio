"""Reject tag, manifest, lockfile or executable version mismatches."""

import argparse
import pathlib
import re
import subprocess
import sys
import tomllib


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parents[2])
    parser.add_argument("--binary", type=pathlib.Path)
    args = parser.parse_args()
    if not re.fullmatch(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?", args.tag):
        parser.error("expected a version tag such as v0.3.1")
    expected = args.tag[1:]
    try:
        manifest = tomllib.loads((args.root / "Cargo.toml").read_text())
        lock = tomllib.loads((args.root / "Cargo.lock").read_text())
        versions = [p["version"] for p in lock["package"] if p["name"] == "kedvio"]
        if manifest["package"]["name"] != "kedvio" or manifest["package"]["version"] != expected or versions != [expected]:
            raise ValueError(f"{args.tag} must match Cargo.toml and Cargo.lock package versions")
        evaluation_lock = args.root / "tools/pack-evaluation/Cargo.lock"
        if evaluation_lock.exists():
            evaluation = tomllib.loads(evaluation_lock.read_text())
            versions = [p["version"] for p in evaluation["package"] if p["name"] == "kedvio"]
            if versions != [expected]:
                raise ValueError(f"{args.tag} must match the evaluation Cargo.lock package version")
        if args.binary:
            result = subprocess.run([str(args.binary.resolve()), "--version"], capture_output=True, text=True, check=True, timeout=30)
            if result.stdout.strip() != f"kedvio {expected}":
                raise ValueError(f"packaged executable must report kedvio {expected}; got {result.stdout.strip()!r}")
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f"Release version check failed: {error}", file=sys.stderr)
        return 1
    print(f"Release version verified: {args.tag}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
