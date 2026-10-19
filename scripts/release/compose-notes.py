"""Prepend optional checked-in highlights to generated release notes."""

import argparse
import os
import pathlib
import re
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("generated", type=pathlib.Path)
    parser.add_argument("output", type=pathlib.Path)
    parser.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:[-+][A-Za-z0-9.-]+)?", args.tag):
        parser.error("expected a version tag such as v0.3.1")
    temporary = None
    try:
        generated = args.generated.read_text().strip()
        if not generated:
            raise ValueError("generated release notes are empty")
        narrative = args.root / "docs/release/notes" / f"{args.tag}.md"
        highlights = narrative.read_text().strip() if narrative.exists() else ""
        content = (highlights + "\n\n" if highlights else "") + generated + "\n"
        with tempfile.NamedTemporaryFile(mode="w", dir=args.output.parent, delete=False) as handle:
            temporary = pathlib.Path(handle.name)
            handle.write(content)
        os.replace(temporary, args.output)
    except (OSError, ValueError) as error:
        print(f"Release notes composition failed: {error}", file=sys.stderr)
        return 1
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
