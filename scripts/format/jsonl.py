"""Development-only JSONL whitespace formatting without reserializing values."""
import argparse
import json
import os
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def reject_constant(_):
    """Reject non-JSON NaN/Infinity extensions accepted by Python's decoder."""
    raise ValueError("invalid JSON constant")


def format_jsonl(data):
    """Validate UTF-8 records and preserve all non-whitespace token text."""
    text = data.decode("utf-8")
    if not text:
        return b""
    lines = text.split("\n")
    if lines[-1] == "":
        lines.pop()
    output = []
    for line in lines:
        # Validate only: numeric spelling and duplicate keys must not be rewritten.
        # Avoid integer conversion limits; the parsed values are deliberately unused.
        json.loads(line, parse_int=lambda _: 0, parse_float=lambda _: 0,
                   parse_constant=reject_constant)
        quoted = escaped = False
        for char in line:
            if quoted:
                output.append(char)
                if escaped:
                    escaped = False
                elif char == "\\":
                    escaped = True
                elif char == '"':
                    quoted = False
            elif char == '"':
                quoted = True
                output.append(char)
            elif char not in " \t\r":
                output.append(char)
        output.append("\n")
    return "".join(output).encode("utf-8")


def replace(path, data, mode):
    """Replace a fully validated file using a same-directory temporary file."""
    descriptor, temporary = tempfile.mkstemp(prefix=".jsonl-format-", suffix=".tmp", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(data)
            os.fchmod(stream.fileno(), mode)
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def main():
    """Check tracked JSONL files or explicit paths; report no source excerpts."""
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    parser.add_argument("files", nargs="*")
    args = parser.parse_args()
    if any(Path(name).suffix not in {".jsonl", ".ndjson"} for name in args.files):
        parser.error("expected .jsonl or .ndjson files")
    try:
        ignored = {line.strip() for line in (ROOT / ".jsonlformatignore").read_text().splitlines()
                   if line.strip() and not line.lstrip().startswith("#")}
        files = [Path(name) for name in args.files]
        if not files:
            names = subprocess.check_output(
                ["git", "ls-files", "-z", "--", "*.jsonl", "*.ndjson"], cwd=ROOT)
            files = [ROOT / os.fsdecode(name) for name in names.split(b"\0") if name]
    except (OSError, subprocess.CalledProcessError):
        print("Cannot discover JSONL files or load ignore rules", file=sys.stderr)
        return 1
    failed = False
    for path in files:
        label = os.path.relpath(os.path.abspath(path), ROOT).replace(os.sep, "/")
        if label in ignored:
            continue
        try:
            metadata = path.lstat()
            if not stat.S_ISREG(metadata.st_mode):
                raise ValueError("file type")
            original = path.read_bytes()
            formatted = format_jsonl(original)
            if original != formatted:
                if args.write:
                    replace(path, formatted, stat.S_IMODE(metadata.st_mode) & 0o777)
                else:
                    failed = True
                print(f"{'Formatted' if args.write else 'Needs formatting'}: {label}")
        except (OSError, ValueError, RecursionError):
            print(f"Invalid JSONL or unreadable file: {label}", file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
