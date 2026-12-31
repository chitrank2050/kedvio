#!/usr/bin/env python3
"""Check the actual Cargo source-package boundary without publishing anything."""
from pathlib import Path
import json
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[2]
result = subprocess.run(["cargo", "package", "--list", "--allow-dirty", "--offline"],
                        cwd=root, capture_output=True, text=True, check=True)
files = set(result.stdout.splitlines())
required = {"scripts/install.sh", "scripts/uninstall.sh", "src/main.rs", "src/lib.rs", "assets/catalog.toml", "assets/context7-skill.md",
            "tests/fixtures/optimizer/npm_tree_warnings.txt", "tests/support/ponytail.rs", "Cargo.toml", "Cargo.lock",
            "README.md", "LICENSE-MIT", "LICENSE-APACHE"}
assert required <= files, "Missing required CLI package files: " + str(sorted(required - files))
unexpected = sorted(path for path in files if path.startswith((
    "apps/", "docs/plans/", "docs/evaluations/", "docs/archive/", "tools/",
    ".github/", ".serena/", ".codex/", ".agents/", "dist/")))
assert not unexpected, "Non-CLI package files: " + str(unexpected[:8])
assert not any(Path(path).name == ".DS_Store" for path in files), "macOS metadata in CLI package"

# Exercise the include policy even on machines without Finder-created metadata.
with tempfile.TemporaryDirectory(prefix="kedvio-package-policy-") as temporary:
    fixture = Path(temporary)
    includes = tomllib.loads((root / "Cargo.toml").read_text())["package"]["include"]
    (fixture / "Cargo.toml").write_text(
        '[package]\nname = "package-policy-fixture"\nversion = "0.0.0"\n'
        'edition = "2024"\ninclude = ' + json.dumps(includes) + '\n')
    for path in ["src/lib.rs", "assets/catalog.toml", "tests/fixtures/keep.txt", "tests/support/ponytail.rs"]:
        target = fixture / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text("")
    for directory in ["src", "assets", "assets/nested", "tests/fixtures", "tests/support"]:
        target = fixture / directory / ".DS_Store"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(b"invented macOS metadata")
    listed = subprocess.run(["cargo", "package", "--list", "--offline"],
                            cwd=fixture, capture_output=True, text=True, check=True)
    fixture_files = set(listed.stdout.splitlines())
    assert not any(Path(path).name == ".DS_Store" for path in fixture_files), "metadata exclusion regression"
    assert {"src/lib.rs", "assets/catalog.toml", "tests/fixtures/keep.txt", "tests/support/ponytail.rs"} <= fixture_files
print(f"CLI source-package boundary passed: {len(files)} files; runtime assets, fixtures and licenses retained")
