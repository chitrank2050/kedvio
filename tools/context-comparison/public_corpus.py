#!/usr/bin/env python3
"""Download explicitly pinned public source corpora into a chosen disposable directory."""
import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import tarfile
import urllib.request

# Commits observed from GitHub on November 11, 2026. Source-only subsets, not whole-repo benchmarks.
REPOSITORIES = [
    ("rust", "tokio-rs/mini-redis", "3d93b42bc363220f85af4fc9e1bebd35b588a4a3", ".rs", "src/"),
    ("typescript", "sindresorhus/p-queue", "7f272ab5ff2254c0dc2537b7977e88ede1cd55e8", ".ts", "source/"),
    ("python", "psf/requests", "3c7baaa05ab4aa49cc819ce3a819d260de19c157", ".py", "src/"),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--download", action="store_true", required=True, help="Explicit public network access; no model or provider requests")
    args = parser.parse_args()
    for language, repository, commit, extension, prefix in REPOSITORIES:
        url = f"https://codeload.github.com/{repository}/tar.gz/{commit}"
        with urllib.request.urlopen(url, timeout=30) as response:
            archive = response.read(16 * 1024 * 1024 + 1)
        if len(archive) > 16 * 1024 * 1024:
            raise ValueError("archive exceeds bound")
        root = args.output / language
        root.mkdir(parents=True, exist_ok=False)
        records, total, expanded, members = [], 0, 0, 0
        with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as bundle:
            for member in bundle:
                members += 1
                expanded += member.size
                if expanded > 64 * 1024 * 1024 or members > 20000:
                    raise ValueError("expanded archive exceeds bound")
                path = PurePosixPath(member.name)
                relative = PurePosixPath(*path.parts[1:])
                if not member.isfile() or ".." in path.parts or path.is_absolute() or "\\" in member.name:
                    continue
                if not str(relative).startswith(prefix) or relative.suffix != extension:
                    continue
                if member.size > 1024 * 1024 or total + member.size > 8 * 1024 * 1024:
                    raise ValueError("source corpus exceeds bound")
                stream = bundle.extractfile(member)
                if stream is None:
                    raise ValueError("source member missing")
                data = stream.read(1024 * 1024 + 1)
                total += len(data)
                data.decode("utf-8")
                target = root / "files" / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
                records.append({"source": "files/" + str(relative), "path": str(relative),
                                "sha256": hashlib.sha256(data).hexdigest(), "required": []})
        if not records:
            raise ValueError("source selection is empty; requalify repository layout")
        records.sort(key=lambda record: record["path"])
        manifest = {"schema": 1, "source_base": ".", "scope": f"Pinned public {language} {prefix} files only; no whole-repository or answer-quality claim",
                    "provenance": {"repository": repository, "commit": commit, "archive_sha256": hashlib.sha256(archive).hexdigest()},
                    "fixtures": records}
        (root / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        print(language, len(records), total)


if __name__ == "__main__":
    main()
