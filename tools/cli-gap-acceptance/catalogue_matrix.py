"""Finite declared catalogue/configuration routes using real installed tools."""
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import tempfile
import time
import tomllib


VERSIONS = {"markitdown": "0.1.10", "context7": "4.9.15", "serena": "1.7.0",
            "codebase-memory": "0.10.8", "rtk": "1.4.0", "ponytail": "1.0.0"}
CLIENTS = ("claude", "codex", "opencode")


def version_refusal_checks(tool, client, plan):
    """Review shared version changes with all owners; plugins retain native single-client rules."""
    clients = (client,) if tool == "ponytail" else CLIENTS
    update = plan("update-tool", tool, clients, expected=1)
    rollback = plan("rollback-tool", tool, clients, expected=1)
    update_code = update["error"]["code"]
    rollback_code = rollback["error"]["code"]
    if tool == "ponytail":
        assert update_code == "unsupported_action", update
        assert rollback_code in ("shared_installation", "unsupported_action"), rollback
    else:
        assert update_code == "already_current", update
        assert rollback_code == "rollback_unavailable", rollback
    return {"update": update_code + "_refusal", "rollback": rollback_code + "_refusal",
            "version_control_clients": list(clients)}


def configuration(home, client):
    return home / {"claude": ".claude.json", "codex": ".codex/config.toml",
                   "opencode": ".config/opencode/opencode.json"}[client]


def entry_for(home, client, tool):
    path = configuration(home, client)
    document = tomllib.loads(path.read_text()) if client == "codex" else json.loads(path.read_text())
    if client == "opencode":
        entry = document["mcp"][tool]
        return entry["command"], entry.get("environment", {})
    entry = document["mcp_servers" if client == "codex" else "mcpServers"][tool]
    return [entry["command"], *entry.get("args", [])], entry.get("env", {})


def mutate_unrelated(home, client, marker):
    path = configuration(home, client)
    if client == "codex":
        path.write_text(f'{marker} = "PRESERVE"\n' + path.read_text())
    else:
        value = json.loads(path.read_text())
        value[marker] = "PRESERVE"
        path.write_text(json.dumps(value, indent=2) + "\n")


def preserved(home, client, marker):
    value = configuration(home, client).read_text()
    document = tomllib.loads(value) if client == "codex" else json.loads(value)
    assert document.get("user_setting") == "KEEP"
    assert document.get(marker) == "PRESERVE"


class Stdio:
    """Bounded stdio probe with notifications and child-group cleanup."""

    def __init__(self, command, env, cwd):
        self.stderr = tempfile.TemporaryFile()
        self.child = subprocess.Popen(command, env=env, cwd=cwd, stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=self.stderr,
                                      start_new_session=True, bufsize=0)
        self.buffer = bytearray()
        self.sequence = 0

    def send(self, value):
        self.child.stdin.write(json.dumps(value).encode() + b"\n")
        self.child.stdin.flush()

    def request(self, method, params):
        self.sequence += 1
        self.send({"jsonrpc": "2.0", "id": self.sequence, "method": method, "params": params})
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if b"\n" not in self.buffer:
                ready = select.select([self.child.stdout], [], [], max(0, deadline - time.monotonic()))[0]
                assert ready, f"{method}: response timeout"
                chunk = os.read(self.child.stdout.fileno(), 8192)
                assert chunk, f"{method}: unexpected server EOF"
                self.buffer.extend(chunk)
                assert len(self.buffer) <= 2 * 1024 * 1024, "MCP output cap exceeded"
                continue
            line, _, self.buffer = self.buffer.partition(b"\n")
            if not line.strip():
                continue
            value = json.loads(line)
            if value.get("id") is None and "error" in value:
                raise AssertionError(value["error"])
            if value.get("id") == self.sequence:
                assert "error" not in value, value
                return value["result"]
        raise AssertionError(f"{method}: response deadline exceeded")

    def close(self):
        self.child.stdin.close()
        try:
            self.child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(self.child.pid, signal.SIGKILL)
            self.child.wait(timeout=5)
        self.child.stdout.close()
        self.stderr.close()


def mcp_invoke(home, workspace, env, client, tool):
    command, configured_env = entry_for(home, client, tool)
    process = Stdio(command, {**env, **configured_env}, workspace)
    try:
        initialized = process.request("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                                     "clientInfo": {"name": "kedvio-catalogue-acceptance", "version": "1"}})
        process.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        tools = process.request("tools/list", {})["tools"]
        names = [item["name"] for item in tools]
        if tool == "context7":
            selected = "resolve-library-id"
            arguments = {"libraryName": "rust", "query": "Rust standard library documentation"}
        elif tool == "serena":
            selected, arguments = "initial_instructions", {}
        else:
            selected = next((name for name in names if name in ("list_projects", "get_index_status", "get_projects")), None)
            assert selected, f"No safe status probe among {names}"
            schema = next(item for item in tools if item["name"] == selected)["inputSchema"]
            arguments = {}
            for required in schema.get("required", []):
                assert required in ("path", "project_path", "repo_path", "directory"), required
                arguments[required] = str(workspace)
        assert selected in names, (selected, names)
        result = process.request("tools/call", {"name": selected, "arguments": arguments})
        assert not result.get("isError", False), str(result)[:1000]
        encoded = json.dumps(result, sort_keys=True).encode()
        return {"scope": "configured_command_stdio_invocation", "native_agent_session": "not_exercised",
                "server": initialized.get("serverInfo"), "tool": selected, "advertised_tools": names,
                "result_bytes": len(encoded), "result_sha256": hashlib.sha256(encoded).hexdigest()}
    finally:
        process.close()


def qualify(report, binary, home, root, env, run, save):
    """Exercise every declared configuration without equating it to native-agent acceptance."""
    rows = report["catalogue_routes"] = []
    report["native_client_versions"] = {
        client: {"version": run(Path("/opt/homebrew/bin") / client, "--version"),
                 "executable": str((Path("/opt/homebrew/bin") / client).resolve()),
                 "executable_sha256": hashlib.sha256((Path("/opt/homebrew/bin") / client).read_bytes()).hexdigest()}
        for client in CLIENTS}
    workspace = home / "catalogue-workspace"
    workspace.mkdir(exist_ok=True)
    (workspace / "fixture.py").write_text("def fixture():\n    return 'KEDVIO_CATALOGUE_FIXTURE'\n")
    (workspace / "document.txt").write_text("KEDVIO_CATALOGUE_FIXTURE\n")
    run(Path("/usr/bin/git"), "init", "--quiet", str(workspace))
    for client in CLIENTS:
        path = configuration(home, client)
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists():
            path.write_text('user_setting = "KEEP"\n' if client == "codex" else '{"user_setting":"KEEP"}\n')
        elif client == "claude":
            value = json.loads(path.read_text())
            value["user_setting"] = "KEEP"
            path.write_text(json.dumps(value))
    for client in ("codex", "opencode"):
        run(binary, "setup", "--tools", ",".join(tool for tool in VERSIONS if tool != "ponytail"),
            "--client", client, "--yes", "--json", timeout=1200)

    def plan(action, tool, clients, expected=0):
        arguments = ["manage", "plan", "--action", action, "--tool-id", tool, "--json"]
        for client in clients:
            arguments += ["--managed-client", client]
        if tool == "ponytail":
            assert len(clients) == 1
            arguments += ["--client-executable", str(Path("/opt/homebrew/bin") / clients[0])]
        return run(binary, *arguments, expected=expected)

    def apply(preview):
        result = run(binary, "manage", "apply", "--id", preview["id"], "--json", timeout=600)
        assert result["status"] == "completed", result

    for client in ("claude", "codex"):
        apply(plan("install-tool", "ponytail", (client,)))

    provenance = report["catalogue_provenance"] = {}
    for tool, version in VERSIONS.items():
        receipt_path = root / "receipts" / f"{tool}-{version.replace('.', '_')}.json"
        receipt = json.loads(receipt_path.read_text())
        assert receipt["tool"] == tool and receipt["version"] == version
        item = provenance[tool] = {"version":version,"receipt_sha256":hashlib.sha256(receipt_path.read_bytes()).hexdigest(),
                                   "checksum":receipt["checksum"]}
        current = root / "tools" / tool / "current"
        if tool in ("markitdown", "serena"):
            package = "serena-agent" if tool == "serena" else tool
            actual = run(current / "venv/bin/python", "-c", f"import importlib.metadata; print(importlib.metadata.version('{package}'))")
            assert actual == version, actual
            metadata = next(current.glob(f"venv/lib/python*/site-packages/{package.replace('-', '_')}-{version}.dist-info/METADATA"))
            item.update(actual_version=actual, metadata_sha256=hashlib.sha256(metadata.read_bytes()).hexdigest())
        elif tool == "context7":
            package = current / "node_modules/@upstash/context7-mcp/package.json"
            actual = json.loads(package.read_text())["version"]
            assert actual == version, actual
            item.update(actual_version=actual, package_sha256=hashlib.sha256(package.read_bytes()).hexdigest())
        elif tool in ("rtk", "codebase-memory"):
            executable = current / ("rtk-bin" if tool == "rtk" else "codebase-memory-mcp")
            actual = run(executable, "--version")
            assert version in actual, actual
            item.update(actual_version=actual, executable_sha256=hashlib.sha256(executable.read_bytes()).hexdigest())
        else:
            item["per_client_source"] = receipt["clients"]
    save()

    def invoke(tool, client):
        if tool in ("context7", "serena", "codebase-memory"):
            if tool == "codebase-memory":
                runtime = Path(tempfile.mkdtemp(prefix="kcbm-", dir="/private/tmp"))
                own_env = {**env, "CBM_RUNTIME_DIR": str(runtime), "CBM_CACHE_DIR": str(runtime / "cache")}
                command, _ = entry_for(home, client, tool)
                def control(action):
                    result = subprocess.run([command[0], "daemon", action], env=own_env, capture_output=True, text=True, timeout=15)
                    return {"action": action, "exit_code": result.returncode, "stdout": result.stdout, "stderr": result.stderr}
                before = control("status")
                assert before["exit_code"] == 1 and "not running" in before["stdout"], before
                try:
                    result = mcp_invoke(home, workspace, own_env, client, tool)
                finally:
                    stopped = control("stop")
                    after = control("status")
                    assert stopped["exit_code"] == 0 and after["exit_code"] == 1 and "not running" in after["stdout"], (stopped, after)
                result["isolated_daemon"] = {"runtime":str(runtime),"before":before,"stop":stopped,"after":after}
                return result
            return mcp_invoke(home, workspace, env, client, tool)
        if tool == "ponytail":
            cache = home / (".claude" if client == "claude" else ".codex") / "plugins/cache/ponytail/ponytail"
            plugin = cache / ("95ba2bafcb1f" if client == "claude" else "local")
            steps = []
            for script, data in (("ponytail-activate.js", "{}"), ("ponytail-mode-tracker.js", '{"prompt":"/ponytail off"}'), ("ponytail-mode-tracker.js", "not-json")):
                output = run(root / "runtimes/node/bin/node", str(plugin / "hooks" / script), input_text=data,
                             env_override={"CLAUDE_PLUGIN_ROOT":str(plugin),"PONYTAIL_DEFAULT_MODE":"full"})
                marker = home / ".claude/.ponytail-active"
                if script == "ponytail-activate.js":
                    assert "PONYTAIL MODE ACTIVE" in str(output) and marker.read_text() == "full"
                else:
                    assert not marker.exists()
                steps.append({"script":script,"output_sha256":hashlib.sha256(str(output).encode()).hexdigest()})
            return {"scope":"native-client installed pinned plugin; direct hook invocation", "native_agent_session":"not_exercised", "source_commit":"95ba2bafcb1fcff082ea9b330c73d930090b5a9f", "steps":steps}
        if tool == "markitdown":
            output = run(root / "tools/markitdown/current/venv/bin/markitdown", str(workspace / "document.txt"))
        else:
            output = run(root / "tools/rtk/current/rtk", "git", "status",
                         env_override={"RTK_DB_PATH": str(home / f"rtk-invocation-{client}.db")}, cwd_override=workspace)
        assert "KEDVIO_CATALOGUE_FIXTURE" in output if tool == "markitdown" else "fixture.py" in output
        evidence = {"scope": "real_local_cli_invocation", "native_agent_session": "not_exercised",
                    "output_sha256": hashlib.sha256(output.encode()).hexdigest()}
        if tool == "rtk" and client in ("codex", "opencode"):
            receipt = json.loads((root / "receipts/rtk-0_49_0.json").read_text())
            owned = receipt["clients"][client]["entry_content"]
            path = home / (".codex/RTK.md" if client == "codex" else ".config/opencode/plugins/rtk.ts")
            content = path.read_bytes()
            if client == "codex":
                assert content.decode() == owned["codex_guidance"]["content"]
            else:
                assert hashlib.sha256(content).hexdigest() == owned["opencode_plugin"]["sha256"]
            evidence["owned_native_auxiliary"] = {"path": str(path), "sha256": hashlib.sha256(content).hexdigest()}
        return evidence

    for tool, version in VERSIONS.items():
        tool_rows = []
        selected_clients = CLIENTS[:2] if tool == "ponytail" else CLIENTS
        shared_controls = None if tool == "ponytail" else version_refusal_checks(tool, selected_clients[0], plan)
        for client in selected_clients:
            controls = shared_controls or version_refusal_checks(tool, client, plan)
            row = {"tool": tool, "version": version, "client": client, "status": "running",
                   "installation": "genuine_installed_package_and_client_configuration", **controls}
            rows.append(row)
            tool_rows.append(row)
            try:
                row["invocation_before_repair"] = invoke(tool, client)
            except Exception as error:
                row["status"], row["invocation_before_failure"] = "failed", str(error)
            try:
                preview = plan("repair-tool", tool, (client,))
                marker = "after_" + tool.replace("-", "_") + "_review"
                mutate_unrelated(home, client, marker)
                refused = run(binary, "manage", "apply", "--id", preview["id"], "--json", expected=1)
                assert refused["error"]["code"] == "stale_plan", refused
                apply(plan("repair-tool", tool, (client,)))
                preserved(home, client, marker)
                row["repair"] = "passed"
                row["failure_recovery"] = "stale_plan_refused_then_fresh_repair_passed"
            except Exception as error:
                row["status"], row["failure"] = "failed", str(error)
            try:
                row["invocation_after_repair"] = invoke(tool, client)
            except Exception as error:
                row["status"], row["invocation_after_failure"] = "failed", str(error)
            if row["status"] == "running":
                row["status"] = "passed"
            save()
        for row in tool_rows:
            try:
                apply(plan("remove-tool", tool, (row["client"],)))
                preserved(home, row["client"], "after_" + tool.replace("-", "_") + "_review")
                if tool == "rtk" and row["client"] in ("codex", "opencode"):
                    auxiliary = home / (".codex/RTK.md" if row["client"] == "codex" else ".config/opencode/plugins/rtk.ts")
                    assert not auxiliary.exists(), str(auxiliary)
                    row["owned_native_auxiliary_removal"] = "passed"
                row["removal"] = "passed"
            except Exception as error:
                row["status"], row["removal_failure"] = "failed", str(error)
            save()
        assert not (root / "tools" / tool).exists(), tool
    return rows
