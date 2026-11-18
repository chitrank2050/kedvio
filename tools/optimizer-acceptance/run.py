#!/usr/bin/env python3
"""Qualify installed Claude Bash replacement with isolated homes and a non-forwarding provider."""
import argparse
import importlib.util
import datetime
import hashlib
import json
import os
import re
from pathlib import Path
import signal
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LINE = "KEDVIO_WARNING synthetic repeated diagnostic with required fact 41 at fixture.rs:7"
COMMAND = "i=0; while [ \"$i\" -lt 120 ]; do printf '%s\\n' '" + LINE + "'; i=$((i+1)); done; printf 'KEDVIO_STDERR_FACT\\n' >&2"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def message(body, tool, tool_name="Bash"):
    content = ([{"type": "tool_use", "id": "toolu_fixture", "name": tool_name,
                 "input": {"command": COMMAND, "description": "Print synthetic qualification diagnostics"}}]
               if tool else [{"type": "text", "text": "KEDVIO_ACCEPTANCE_OK"}])
    return {"id": "msg_fixture", "type": "message", "role": "assistant", "model": body.get("model", "fixture"),
            "content": content, "stop_reason": "tool_use" if tool else "end_turn", "stop_sequence": None,
            "usage": {"input_tokens": 100, "output_tokens": 20}}


def events(msg):
    yield "message_start", {"type": "message_start", "message": {**msg, "content": [], "stop_reason": None}}
    for index, block in enumerate(msg["content"]):
        initial = {**block, "input": {}} if block["type"] == "tool_use" else {"type": "text", "text": ""}
        yield "content_block_start", {"type": "content_block_start", "index": index, "content_block": initial}
        delta = ({"type": "input_json_delta", "partial_json": json.dumps(block["input"])} if block["type"] == "tool_use"
                 else {"type": "text_delta", "text": block["text"]})
        yield "content_block_delta", {"type": "content_block_delta", "index": index, "delta": delta}
        yield "content_block_stop", {"type": "content_block_stop", "index": index}
    yield "message_delta", {"type": "message_delta", "delta": {"stop_reason": msg["stop_reason"], "stop_sequence": None}, "usage": msg["usage"]}
    yield "message_stop", {"type": "message_stop"}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_POST(self):
        size = int(self.headers.get("Content-Length", "0"))
        if size > 1024 * 1024:
            self.send_error(413)
            return
        body = json.loads(self.rfile.read(size))
        if self.path.startswith("/v1/responses"):
            self.server.requests += 1
            self.server.guidance = "For files over 150 lines" in json.dumps(body)
            fixture = Path(__file__).resolve().parents[1] / "transcript-acceptance/run.py"
            spec = importlib.util.spec_from_file_location("transcript_fixture", fixture)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            msg, stream = module.codex_response(body)
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream" if body.get("stream") else "application/json")
            self.end_headers()
            if body.get("stream"):
                for name, value in stream:
                    self.wfile.write(("event: " + name + "\ndata: " + json.dumps(value) + "\n\n").encode())
            else:
                self.wfile.write(json.dumps(msg).encode())
            return
        if not self.path.startswith("/v1/messages"):
            self.send_error(404)
            return
        self.server.requests += 1
        if self.server.requests > 20:
            self.send_error(429)
            return
        outputs = [block for item in body.get("messages", []) if isinstance(item.get("content"), list)
                   for block in item["content"] if isinstance(block, dict) and block.get("type") == "tool_result"
                   and block.get("tool_use_id") == "toolu_fixture"]
        if outputs:
            self.server.observed = json.dumps(outputs, ensure_ascii=False)
        msg = message(body, not outputs, self.server.tool_name)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream" if body.get("stream") else "application/json")
        self.end_headers()
        try:
            if body.get("stream"):
                for name, value in events(msg):
                    self.wfile.write(("event: " + name + "\ndata: " + json.dumps(value) + "\n\n").encode())
            else:
                self.wfile.write(json.dumps(msg).encode())
        except (BrokenPipeError, ConnectionResetError):
            pass


def run(command, env, cwd):
    process = subprocess.Popen(command, env=env, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    try:
        stdout, stderr = process.communicate(timeout=75)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.communicate()
        raise RuntimeError("isolated fixture client timed out")
    if process.returncode:
        raise RuntimeError("isolated command failed: " + stderr[-2000:].decode(errors="replace"))
    return stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kedvio", type=Path, required=True)
    parser.add_argument("--install-prefix", type=Path, required=True)
    parser.add_argument("--claude", type=Path, required=True)
    parser.add_argument("--opencode", type=Path)
    parser.add_argument("--codex", type=Path)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    kedvio = args.kedvio.resolve(strict=True)
    prefix = args.install_prefix.resolve(strict=True)
    if kedvio != prefix / "bin/kedvio" or not (prefix / ".crates2.json").is_file():
        raise ValueError("a fresh cargo-installed executable and its installation receipt are required")
    report = {"schema": 1, "date": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "scope": "Installed client output/guidance serialization against synthetic loopback provider; no real-provider billing/cache claim",
              "kedvio_sha256": digest(kedvio), "install_receipt_sha256": digest(prefix / ".crates2.json"),
              "claude_sha256": digest(args.claude.resolve()), "cases": []}
    if args.opencode:
        report["opencode_sha256"] = digest(args.opencode.resolve())
    if args.codex:
        report["codex_sha256"] = digest(args.codex.resolve())
    try:
        with tempfile.TemporaryDirectory(prefix="kedvio-optimizer-") as temporary:
            base = Path(temporary)
            server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                scenarios = [("claude", enabled) for enabled in (False, True)]
                if args.opencode:
                    scenarios += [("opencode", enabled) for enabled in (False, True)]
                if args.codex:
                    scenarios += [("codex", enabled) for enabled in (False, True)]
                for client, enabled in scenarios:
                    server.tool_name = "Bash" if client == "claude" else "bash"
                    home = base / (client + ("-enabled" if enabled else "-disabled"))
                    home.mkdir()
                    env = {"HOME": str(home), "CLAUDE_CONFIG_DIR": str(home / ".claude"), "KEDVIO_ROOT": str(home / "state"),
                           "PATH": "/opt/homebrew/bin:/usr/bin:/bin", "TMPDIR": str(home), "NO_COLOR": "1", "TERM": "dumb",
                           "ANTHROPIC_API_KEY": "synthetic-fixture-only", "ANTHROPIC_BASE_URL": f"http://127.0.0.1:{server.server_port}",
                           "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_AUTOUPDATER": "1"}
                    report["kedvio_version"] = run([str(kedvio), "--version"], env, home).decode().strip()
                    report["claude_version"] = run([str(args.claude), "--version"], env, home).decode().strip()
                    if client == "opencode":
                        env.update({"XDG_CONFIG_HOME": str(home / ".config"), "XDG_DATA_HOME": str(home / "data"),
                            "XDG_CACHE_HOME": str(home / "cache"), "XDG_STATE_HOME": str(home / "local-state"),
                            "OPENCODE_DISABLE_AUTOUPDATE": "true", "OPENCODE_DISABLE_MODELS_FETCH": "true",
                            "OPENCODE_DISABLE_DEFAULT_PLUGINS": "true", "OPENCODE_DISABLE_LSP_DOWNLOAD": "true",
                            "OPENCODE_DISABLE_CLAUDE_CODE": "true"})
                        config = home / ".config/opencode/opencode.json"
                        config.parent.mkdir(parents=True)
                        config.write_text(json.dumps({"provider": {"anthropic": {"options": {
                            "baseURL": f"http://127.0.0.1:{server.server_port}/v1", "apiKey": "synthetic-fixture-only"}}}}))
                        report["opencode_version"] = run([str(args.opencode), "--version"], env, home).decode().strip()
                    if enabled:
                        run([str(kedvio), "optimize", "enable", "--client", client], env, home)
                    server.requests, server.observed = 0, None
                    if client == "codex":
                        env["CODEX_HOME"] = str(home / ".codex")
                        (home / ".codex").mkdir(exist_ok=True)
                        report["codex_version"] = run([str(args.codex), "--version"], env, home).decode().strip()
                        server.guidance = False
                        run([str(args.codex), "exec", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "--json",
                             "-c", 'model="acceptance-test"', "-c", 'model_provider="acceptance"',
                             "-c", 'model_providers.acceptance.name="acceptance"',
                             "-c", f'model_providers.acceptance.base_url="http://127.0.0.1:{server.server_port}/v1"',
                             "-c", 'model_providers.acceptance.wire_api="responses"',
                             "-c", 'model_providers.acceptance.requires_openai_auth=false', "Reply KEDVIO_ACCEPTANCE_OK"], env, home)
                        passed = server.requests > 0 and server.guidance == enabled
                        report["cases"].append({"client": client, "enabled": enabled, "passed": passed,
                            "mechanism": "guidance_only", "guidance_in_request": server.guidance,
                            "execution_enforcement": "not_claimed", "provider_requests": server.requests})
                        if not passed:
                            raise AssertionError("Codex managed guidance was not qualified at the request boundary")
                        continue
                    command = ([str(args.claude), "-p", "Run the synthetic fixture command requested by the provider and finish.",
                         "--tools", "Bash", "--allowedTools", "Bash", "--permission-mode", "default", "--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
                         "--setting-sources", "user", "--no-session-persistence", "--model", "claude-sonnet-4-6"] if client == "claude" else
                         [str(args.opencode), "run", "--format", "json", "-m", "anthropic/claude-sonnet-4-6", "Run the synthetic fixture command requested by the provider and finish."])
                    run(command, env, home)
                    observed = server.observed
                    if observed is None:
                        raise AssertionError("installed client never sent a tool result to fixture")
                    repeats = observed.count(LINE)
                    preserved = "KEDVIO_STDERR_FACT" in observed and LINE in observed
                    passed = preserved and (repeats < 120 if enabled else repeats >= 120)
                    retrieval = None
                    if enabled:
                        match = re.search(r"kedvio expand ([a-f0-9]{8,64})", observed)
                        if match:
                            restored = run([str(kedvio), "expand", match.group(1)], env, home).decode()
                            expected = (LINE + "\n") * 120
                            retrieval = restored in (expected, expected.rstrip("\n"), expected + "KEDVIO_STDERR_FACT", expected + "KEDVIO_STDERR_FACT\n")
                            passed = passed and retrieval
                        else:
                            retrieval = False
                            passed = False
                    report["cases"].append({"artifact_retrieval_preserved_stdout": retrieval, "client": client, "enabled": enabled, "passed": passed, "provider_requests": server.requests,
                        "required_facts_preserved": preserved, "repeated_fact_occurrences": repeats,
                        "serialized_tool_result_bytes": len(observed.encode()), "tool_result_sha256": hashlib.sha256(observed.encode()).hexdigest()})
                    if not passed:
                        raise AssertionError("installed-client output replacement or artifact retrieval did not satisfy qualification")
            finally:
                server.shutdown()
                server.server_close()
                thread.join(timeout=5)
        report["status"] = "passed"
    except Exception as error:
        report["status"], report["error"] = "failed", str(error)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n")
    if report["status"] != "passed":
        raise SystemExit(report["error"])


if __name__ == "__main__":
    main()
