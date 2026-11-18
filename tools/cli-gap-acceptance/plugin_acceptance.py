"""Qualify the installed OpenCode plugin's production encoder deadline."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import time


def check_plugin(binary, temporary):
    node = shutil.which("node")
    if node is None:
        return {"status": "unavailable", "reason": "Node runtime is not installed"}
    home = temporary / "plugin-home"
    home.mkdir()
    env = {"HOME": str(home), "PATH": "/usr/bin:/bin", "TMPDIR": str(temporary),
           "KEDVIO_ROOT": str(home / "state"), "NO_COLOR": "1"}
    subprocess.run([str(binary), "optimize", "enable", "--client", "opencode"],
                   env=env, capture_output=True, timeout=15, check=True)
    installed = home / ".config/opencode/plugins/kedvio-output-optimizer.js"
    source = installed.read_text().replace("export const ", "const ").replace(
        "export default KedvioOutputOptimizer;", "")
    script = home / "plugin.cjs"
    wrapper = "\nKedvioOutputOptimizer().then(async plugin => { const output = {output: process.env.FIXTURE_INPUT}; await plugin['tool.execute.after']({tool:'bash'}, output); process.stdout.write(output.output); });\n"
    script.write_text(source + wrapper)
    supported = json.dumps([{"name": "fixture-" + str(i), "enabled": True} for i in range(40)])
    unsupported = '[{"a":1},{"a":2,"extra":"KEEP"}]'

    def invoke(text):
        result = subprocess.run([node, str(script)], env={**env, "FIXTURE_INPUT": text},
                                capture_output=True, timeout=5, check=True)
        return result.stdout.decode()

    encoded = invoke(supported)
    assert encoded != supported and "fixture-39" in encoded and "40" in encoded
    assert invoke(unsupported) == unsupported

    # Exercise the actual 250ms spawnSync setting, without the debug test's
    # relaxed deadline. exec keeps the timed child a single reaped process.
    slow = home / "slow-core"
    pid_path = home / "slow.pid"
    slow.write_text('#!/bin/sh\nif [ "$1" = "--probe" ]; then exit 0; fi\nprintf "%s" "$$" > "' + str(pid_path) + '"\nexec /bin/sleep 2\n')
    slow.chmod(0o700)
    # Warm executable validation so the deadline test reaches the slow body.
    subprocess.run([str(slow), "--probe"], env=env, capture_output=True, timeout=5, check=True)
    pinned = json.dumps(str(binary), separators=(",", ":"))
    assert pinned in source, "installed plugin must pin the tested executable"
    script.write_text(source.replace(pinned, json.dumps(str(slow))) + wrapper)
    start = time.monotonic()
    assert invoke(supported) == supported
    elapsed = time.monotonic() - start
    assert pid_path.is_file(), "slow helper must actually start"
    assert elapsed < 1.5, "production deadline must stop the two-second helper"
    pid = int(pid_path.read_text())
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        pass
    else:
        raise AssertionError("timed-out encoder process survived")
    return {"status": "passed", "node": str(Path(node).resolve()),
            "node_version": subprocess.check_output([node, "--version"], text=True).strip(),
            "supported_table": "pass", "unsupported_original": "pass",
            "timeout_original_and_child_exit": "pass", "deadline_ms": 250,
            "timeout_observed_ms": round(elapsed * 1000, 3),
            "scope": "installed generated plugin under Node; client-native lifecycle is separate"}
