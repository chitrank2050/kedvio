"""Protocol/configuration boundaries used by real catalogue qualification."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

from catalogue_matrix import CLIENTS, Stdio, configuration, entry_for, mutate_unrelated, preserved, version_refusal_checks


class CatalogueBoundaries(unittest.TestCase):
    def test_shared_version_review_selects_every_recorded_client(self):
        calls = []
        def plan(action, tool, clients, expected):
            calls.append((action, tool, clients, expected))
            return {"error": {"code": "already_current" if action == "update-tool" else "rollback_unavailable"}}
        for client in CLIENTS:
            result = version_refusal_checks("markitdown", client, plan)
            self.assertEqual(result["version_control_clients"], list(CLIENTS))
        self.assertEqual(len(calls), 6)
        self.assertTrue(all(call[2] == CLIENTS and call[3] == 1 for call in calls))

    def test_plugin_version_review_records_native_single_client_refusals(self):
        calls = []
        def plan(action, tool, clients, expected):
            calls.append(clients)
            return {"error": {"code": "unsupported_action" if action == "update-tool" else "shared_installation"}}
        result = version_refusal_checks("ponytail", "codex", plan)
        self.assertEqual(calls, [("codex",), ("codex",)])
        self.assertEqual(result["update"], "unsupported_action_refusal")
        self.assertEqual(result["rollback"], "shared_installation_refusal")

    def test_unexpected_version_refusal_does_not_pass_qualification(self):
        def plan(action, tool, clients, expected):
            return {"error": {"code": "storage_failure"}}
        with self.assertRaises(AssertionError):
            version_refusal_checks("markitdown", "claude", plan)

    def test_read_three_client_registration_formats(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            documents = {
                "claude": '{"mcpServers":{"tool":{"command":"/bin/tool","args":["stdio"],"env":{"CACHE":"private"}}}}',
                "codex": '[mcp_servers.tool]\ncommand="/bin/tool"\nargs=["stdio"]\n[mcp_servers.tool.env]\nCACHE="private"\n',
                "opencode": '{"mcp":{"tool":{"type":"local","command":["/bin/tool","stdio"],"environment":{"CACHE":"private"}}}}',
            }
            for client, body in documents.items():
                path = configuration(home, client)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(body)
                self.assertEqual(entry_for(home, client, "tool"), (["/bin/tool", "stdio"], {"CACHE": "private"}))

    def test_unrelated_mutation_keeps_existing_registrations(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            for client in ("claude", "codex", "opencode"):
                path = configuration(home, client)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text('# KEEP\nuser_setting="KEEP"\n[mcp_servers.tool]\ncommand="/bin/tool"\n'
                                if client == "codex" else '{"user_setting":"KEEP","mcpServers":{"tool":{}}}')
                mutate_unrelated(home, client, "after_review")
                preserved(home, client, "after_review")
                self.assertIn("tool", path.read_text())
                if client == "codex":
                    self.assertIn("# KEEP", path.read_text())

    def session(self, body, home):
        return Stdio([sys.executable, "-u", "-c", body], {"HOME": str(home)}, home)

    def test_notifications_and_blank_lines_do_not_replace_response(self):
        body = "import json,sys\nfor line in sys.stdin:\n v=json.loads(line);print();print(json.dumps({'jsonrpc':'2.0','method':'notifications/message'}));print(json.dumps({'jsonrpc':'2.0','id':v['id'],'result':{'ok':True}}))\n"
        with tempfile.TemporaryDirectory() as home:
            session = self.session(body, home)
            try:
                self.assertEqual(session.request("fixture", {}), {"ok": True})
            finally:
                session.close()
            self.assertIsNotNone(session.child.returncode)

    def test_rpc_error_is_a_failed_probe(self):
        body = "import json,sys\nfor line in sys.stdin:\n v=json.loads(line);print(json.dumps({'jsonrpc':'2.0','id':v['id'],'error':{'code':-1,'message':'fixture failure'}}))\n"
        with tempfile.TemporaryDirectory() as home:
            session = self.session(body, home)
            try:
                with self.assertRaises(AssertionError):
                    session.request("fixture", {})
            finally:
                session.close()

    def test_non_json_stdout_is_a_failed_probe(self):
        body = "import sys\nfor line in sys.stdin:print('not JSON')\n"
        with tempfile.TemporaryDirectory() as home:
            session = self.session(body, home)
            try:
                with self.assertRaises(json.JSONDecodeError):
                    session.request("fixture", {})
            finally:
                session.close()

    def test_unmatched_startup_error_keeps_diagnostic(self):
        body = "import json,sys\nsys.stdin.readline();print(json.dumps({'jsonrpc':'2.0','id':None,'error':{'code':-1,'message':'startup fixture'}}))\n"
        with tempfile.TemporaryDirectory() as home:
            session = self.session(body, home)
            try:
                with self.assertRaisesRegex(AssertionError, "startup fixture"):
                    session.request("initialize", {})
            finally:
                session.close()


if __name__ == "__main__":
    unittest.main()
