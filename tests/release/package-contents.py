#!/usr/bin/env python3
"""Check the actual Cargo source-package boundary without publishing anything."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[2]
result = subprocess.run(["cargo", "package", "--list", "--allow-dirty", "--offline"],
                        cwd=root, capture_output=True, text=True, check=True)
files = set(result.stdout.splitlines())
required = {"src/main.rs", "src/lib.rs", "assets/catalog.toml", "assets/context7-skill.md",
            "tests/fixtures/optimizer/npm_tree_warnings.txt", "Cargo.toml", "Cargo.lock",
            "README.md", "LICENSE-MIT", "LICENSE-APACHE"}
assert required <= files, "Missing required CLI package files: " + str(sorted(required - files))
unexpected = sorted(path for path in files if path.startswith((
    "apps/", "docs/plans/", "docs/evaluations/", "docs/archive/", "tools/",
    ".github/", ".serena/", ".codex/", ".agents/", "dist/")))
assert not unexpected, "Non-CLI package files: " + str(unexpected[:8])
print(f"CLI source-package boundary passed: {len(files)} files; runtime assets, fixtures and licenses retained")
