"""Validate GitHub release and public distribution policy independently."""

import argparse
import pathlib
import sys
import tomllib


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parents[2])
    parser.add_argument("--channel", choices=["github", "public"], default="github")
    args = parser.parse_args()
    try:
        policy = tomllib.loads((args.root / ".release-policy.toml").read_text())["release"]
        if not isinstance(policy, dict):
            raise ValueError("release policy must be a table")
        if args.channel == "github":
            if policy.get("github_releases") is not True:
                raise ValueError("GitHub Releases are disabled")
        elif policy.get("public_distribution") is not True:
            raise ValueError("public distribution is off in .release-policy.toml")
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"Release policy blocked publication: {error}", file=sys.stderr)
        return 1
    print(f"Release policy allows {args.channel} publication")
    return 0


if __name__ == "__main__":
    sys.exit(main())
