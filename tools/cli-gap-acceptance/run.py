#!/usr/bin/env python3
"""Exercise new CLI contracts using fresh installed bytes and invented local state."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from plugin_acceptance import check_plugin
from lifecycle_acceptance import check_lifecycle
from management_acceptance import check_management
from privacy_acceptance import check_privacy


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    binary = (args.prefix / "bin/kedvio").resolve(strict=True)
    receipt = args.prefix / ".crates2.json"
    if not receipt.is_file():
        raise ValueError("fresh cargo installation receipt required")
    checks = {}
    with tempfile.TemporaryDirectory(prefix="kedvio-cli-gaps-") as temporary:
        home = Path(temporary)
        env = {"HOME": str(home), "PATH": "/usr/bin:/bin", "KEDVIO_ROOT": str(home / "state"), "TMPDIR": str(home), "NO_COLOR": "1"}
        def run(*arguments, success=True):
            result = subprocess.run([str(binary), *arguments], env=env, cwd=home, capture_output=True, timeout=15)
            if success != (result.returncode == 0):
                raise AssertionError("unexpected CLI result: " + str(arguments) + ": " + result.stderr.decode(errors="replace"))
            return result
        config = home / ".claude.json"
        original = '// invented settings\n{"user":{"description":"KEEP"},"mcpServers":{"fixture":{"command":"fixture","tools":[{"name":"read","inputSchema":{"type":"object","description":"Remove only metadata"}}]}}}\n'
        config.write_text(original)
        run("metrics", "enable")
        run("mcp", "compact", "--client", "claude")
        compacted = config.read_text()
        assert '"description":"KEEP"' in compacted and "// invented settings" in compacted
        assert "Remove only metadata" not in compacted
        edited = compacted + "\n// concurrent user setting\n"
        config.write_text(edited)
        run("mcp", "uncompact", "--client", "claude", success=False)
        assert config.read_text() == edited
        config.write_text(compacted)
        run("mcp", "uncompact", "--client", "claude")
        assert config.read_text() == original
        report = json.loads(run("savings", "--json").stdout)
        assert report["event_count"] == 0
        checks["compact_restore_drift_format_and_no_false_savings"] = "pass"
        workspace = home / "workspace"
        workspace.mkdir()
        (workspace / "core.ts").write_text("export function shared() {}\n")
        (workspace / "focus.ts").write_text("import { shared } from './core';\nexport function selected() {}\n")
        (workspace / "notes.txt").write_text("SOURCE_BODY_NOT_IN_MANIFEST")
        selected = json.loads(run("pack", str(workspace), "--format", "json", "--include", "*.ts", "--exclude", "core.ts").stdout)
        assert [file["path"] for file in selected] == ["focus.ts"]
        destination = home / "output.xml"
        destination.write_text("PRESERVE")
        explained = run("pack", str(workspace), "--explain", "--output", str(destination))
        assert "SOURCE_BODY_NOT_IN_MANIFEST" not in explained.stdout.decode()
        assert json.loads(explained.stdout)["schema"] == 1 and destination.read_text() == "PRESERVE"
        failure = run("pack", str(workspace), "--max-tokens", "1", "--output", str(destination), success=False)
        assert not failure.stdout and destination.read_text() == "PRESERVE"
        checks["selection_manifest_and_fail_closed_output"] = "pass"
        graph = json.loads(run("map", str(workspace), "--focus", "focus.ts", "--json", "--max-tokens", "2000").stdout)
        assert graph["modules"][0]["path"] == "focus.ts"
        checks["focused_map"] = "pass"
        supported = '[{"name":"alpha","enabled":true},{"name":"beta","enabled":false}]'
        encoded = subprocess.run([str(binary), "encode-toon"], input=supported.encode(), env=env, capture_output=True, timeout=10, check=True)
        assert json.loads(encoded.stdout)["record_count"] == 2
        unsupported = '[{"a":1},{"a":2,"extra":"KEEP"}]'
        declined = subprocess.run([str(binary), "encode-toon"], input=unsupported.encode(), env=env, capture_output=True, timeout=10, check=True)
        assert not declined.stdout
        checks["shared_scalar_table_encoder"] = "pass"
        plugin = check_plugin(binary, home)
        lifecycle = check_lifecycle(binary, home)
        management = check_management(binary, home)
        privacy = check_privacy(binary, home)
        version = run("--version").stdout.decode().strip()
    result = {"schema": 1, "version": version, "binary": str(binary), "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
              "install_receipt_sha256": hashlib.sha256(receipt.read_bytes()).hexdigest(), "checks": checks,
              "plugin_acceptance": plugin,
              "lifecycle_acceptance": lifecycle,
              "management_recovery": management,
              "reset_privacy": privacy,
              "scope": "fresh installed CLI with synthetic private home and state; no real provider or normal client configuration"}
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(checks))


if __name__ == "__main__":
    main()
