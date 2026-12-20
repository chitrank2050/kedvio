//! Updating a tool must not switch it back on for clients where the user turned it off.
//!
//! Runs the real CLI in a temporary home with stand-ins for the managed Node and Python
//! runtimes, so nothing is downloaded and no real client configuration is read.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::{Context7Integration, SerenaIntegration};
use kedvio::runtime::{NodeRuntime, PythonRuntime};
use kedvio::state::receipt::Receipt;

const OLD: &str = "1.0.0";
const CONTEXT7: &str = "4.9.15";
const SERENA: &str = "1.7.0";

const NODE: &str = "#!/bin/sh\necho 'context7 v22.0.0'\n";
const NPM: &str = "#!/bin/sh
mkdir -p node_modules/@upstash/context7-mcp/dist
echo '// entrypoint' > node_modules/@upstash/context7-mcp/dist/index.js
";
const PYTHON: &str = r#"#!/bin/sh
if [ "$2" = venv ]; then
    mkdir -p "$3/bin" && cp "$0" "$3/bin/python3"
elif [ "$2" = pip ]; then
    cp "$0" "$(dirname "$0")/serena"
else
    echo 'Python 3.12.8 serena'
fi
"#;

struct Env {
    _temp: tempfile::TempDir,
    home: PathBuf,
    paths: KedvioPaths,
    claude: ClaudeCodeAdapter,
    codex: CodexAdapter,
    opencode: OpenCodeAdapter,
}

fn script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Env {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        fs::create_dir(&home).unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        paths.ensure_dirs().unwrap();
        let node = NodeRuntime::new(paths.clone());
        script(&node.node_path(), NODE);
        script(&node.npm_path(), NPM);
        script(&PythonRuntime::new(paths.clone()).python_path(), PYTHON);
        Self {
            claude: ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone()),
            codex: CodexAdapter::new(home.clone(), paths.receipts.clone()),
            opencode: OpenCodeAdapter::new(home.clone(), paths.receipts.clone()),
            _temp: temp,
            home,
            paths,
        }
    }

    fn adapters(&self) -> [&dyn ClientAdapter; 3] {
        [&self.claude, &self.codex, &self.opencode]
    }

    fn context7(&self, version: &str) -> Context7Integration {
        Context7Integration::with_version(
            self.paths.clone(),
            NodeRuntime::new(self.paths.clone()),
            version,
        )
    }

    /// Installs an older release of both servers, registered in every client the way that
    /// release did it: with an entry that differs from the one the pinned version writes.
    async fn install_old(&self) {
        let python = PythonRuntime::new(self.paths.clone());
        self.context7(OLD).install(&self.adapters()).await.unwrap();
        SerenaIntegration::with_version(self.paths.clone(), python, OLD)
            .install(&self.adapters())
            .await
            .unwrap();
        for tool in ["context7", "serena"] {
            let mut receipt = Receipt::load(&self.paths.receipts, tool, OLD).unwrap();
            for adapter in self.adapters() {
                let mut entry = adapter.read_mcp_entry(tool).unwrap().unwrap();
                entry.args.push("--old-release".into());
                adapter.write_mcp_entry(tool, &entry).unwrap();
                receipt.clients.get_mut(adapter.id()).unwrap().entry_content =
                    serde_json::to_value(&entry).unwrap();
            }
            receipt.save(&self.paths.receipts).unwrap();
        }
    }

    fn kedvio(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("HOME", &self.home)
            // No client installed on this machine may run and write into the test home.
            .env("PATH", "/usr/bin:/bin")
            .env("CODEX_HOME", self.home.join(".codex"))
            .env("CLAUDE_CONFIG_DIR", self.home.join(".claude"))
            .env("KEDVIO_ROOT", &self.paths.root)
            .env_remove("XDG_DATA_HOME")
            .args(args)
            .output()
            .unwrap()
    }

    fn run(&self, args: &[&str]) -> String {
        let output = self.kedvio(args);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{args:?}: {text}");
        text
    }

    /// Every file a client reads, plus the disablement records.
    fn files(&self, only: &[&str]) -> BTreeMap<PathBuf, String> {
        fn walk(path: &Path, found: &mut BTreeMap<PathBuf, String>) {
            if path.is_dir() {
                for entry in fs::read_dir(path).unwrap() {
                    walk(&entry.unwrap().path(), found);
                }
            } else if let Ok(bytes) = fs::read(path) {
                found.insert(path.to_path_buf(), String::from_utf8_lossy(&bytes).into());
            }
        }
        let mut found = BTreeMap::new();
        for name in only {
            walk(&self.home.join(name), &mut found);
        }
        for entry in fs::read_dir(&self.paths.receipts).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "disabled") {
                found.insert(path.clone(), fs::read_to_string(&path).unwrap());
            }
        }
        found
    }

    fn active(&self, tool: &str) -> String {
        fs::read_link(self.paths.tools.join(tool).join("current"))
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    fn recorded(&self, tool: &str, version: &str, client: &str) -> McpEntry {
        let receipt = Receipt::load(&self.paths.receipts, tool, version).unwrap();
        serde_json::from_value(receipt.clients[client].entry_content.clone()).unwrap()
    }
}

const CLAUDE: &[&str] = &[".claude.json", ".claude"];
const CODEX: &[&str] = &[".codex", ".agents"];
const CLAUDE_AND_CODEX: &[&str] = &[".claude.json", ".claude", ".codex", ".agents"];

#[tokio::test]
async fn update_leaves_switched_off_tools_off_and_enable_registers_the_new_version() {
    for (update, tools) in [
        (&["update", "context7"][..], &[("context7", CONTEXT7)][..]),
        (&["update", "serena"], &[("serena", SERENA)]),
        (&["update"], &[("context7", CONTEXT7), ("serena", SERENA)]),
    ] {
        let env = Env::new();
        env.install_old().await;
        for (tool, _) in tools {
            env.run(&["mcp", "disable", tool]);
        }
        let before = env.files(CLAUDE_AND_CODEX);

        env.run(update);

        assert_eq!(env.files(CLAUDE_AND_CODEX), before, "{update:?}");
        for (tool, version) in tools {
            assert_eq!(env.active(tool), *version);
            assert_eq!(env.opencode.is_mcp_enabled(tool).unwrap(), Some(false));
            for adapter in env.adapters() {
                assert!(adapter.mcp_switched_off(tool).unwrap());
            }
            env.run(&["mcp", "enable", tool]);
            for adapter in env.adapters() {
                let expected = env.recorded(tool, version, adapter.id());
                assert!(!expected.args.contains(&"--old-release".to_string()));
                assert_eq!(adapter.read_mcp_entry(tool).unwrap(), Some(expected));
                assert!(!adapter.mcp_switched_off(tool).unwrap());
                assert!(adapter.verify_mcp_guidance(tool).unwrap());
            }
        }
    }
}

#[tokio::test]
async fn update_follows_each_client_when_a_tool_is_off_in_only_one() {
    for tool in ["context7", "serena"] {
        let env = Env::new();
        env.install_old().await;
        env.run(&["mcp", "disable", tool, "--client", "claude"]);
        let before = env.files(CLAUDE);

        env.run(&["update", tool]);

        assert_eq!(env.files(CLAUDE), before);
        let version = env.active(tool);
        assert_ne!(version, OLD);
        for adapter in [&env.codex as &dyn ClientAdapter, &env.opencode] {
            let expected = env.recorded(tool, &version, adapter.id());
            assert!(!expected.args.contains(&"--old-release".to_string()));
            assert_eq!(adapter.read_mcp_entry(tool).unwrap(), Some(expected));
            assert!(!adapter.mcp_switched_off(tool).unwrap());
        }
    }
}

#[tokio::test]
async fn enable_after_an_update_ignores_a_registration_record_from_the_old_version() {
    let env = Env::new();
    env.install_old().await;
    // Deleting the entry by hand leaves Kedvio's record of it behind.
    fs::remove_file(env.home.join(".claude.json")).unwrap();
    env.run(&["mcp", "disable", "context7", "--client", "claude"]);
    env.run(&["update", "context7"]);
    env.run(&["mcp", "enable", "context7", "--client", "claude"]);
    assert_eq!(
        env.claude.read_mcp_entry("context7").unwrap(),
        Some(env.recorded("context7", CONTEXT7, "claude"))
    );
}

#[tokio::test]
async fn rollback_doctor_repair_and_uninstall_respect_a_tool_updated_while_off() {
    let env = Env::new();
    env.install_old().await;
    env.run(&["mcp", "disable", "context7"]);
    let before = env.files(CLAUDE_AND_CODEX);
    env.run(&["update", "context7"]);
    env.run(&["repair", "--tool", "context7", "--yes"]);
    assert_eq!(env.files(CLAUDE_AND_CODEX), before, "repair");
    env.run(&["rollback", "context7"]);
    assert_eq!(env.active("context7"), OLD);
    env.run(&["repair", "--tool", "context7", "--yes"]);
    assert_eq!(env.files(CLAUDE_AND_CODEX), before, "rollback");
    env.run(&["uninstall", "--yes"]);
    for adapter in env.adapters() {
        assert_eq!(adapter.read_mcp_entry("context7").unwrap(), None);
    }
}

#[tokio::test]
async fn retrying_an_unfinished_update_leaves_the_tool_off() {
    let env = Env::new();
    env.install_old().await;
    env.run(&["mcp", "disable", "context7"]);
    // An update that stopped after switching versions: active, but without a receipt.
    let tool = env.paths.tools.join("context7");
    fs::create_dir_all(tool.join("versions").join(CONTEXT7)).unwrap();
    fs::remove_file(tool.join("current")).unwrap();
    std::os::unix::fs::symlink(tool.join("versions").join(CONTEXT7), tool.join("current")).unwrap();
    let before = env.files(CLAUDE_AND_CODEX);
    env.run(&["update", "context7"]);
    assert!(Receipt::load(&env.paths.receipts, "context7", CONTEXT7).is_ok());
    assert_eq!(env.files(CLAUDE_AND_CODEX), before);
}

#[tokio::test]
async fn a_failed_update_is_undone_without_switching_anything_on_or_off() {
    for tool in ["context7", "serena"] {
        let env = Env::new();
        env.install_old().await;
        env.run(&["mcp", "disable", tool, "--client", "codex"]);
        let before = env.files(CLAUDE_AND_CODEX);
        let entry = env.claude.read_mcp_entry(tool).unwrap();
        // OpenCode is written last and cannot be.
        let config = env.home.join(".config/opencode");
        fs::set_permissions(&config, fs::Permissions::from_mode(0o555)).unwrap();
        let output = env.kedvio(&["update", tool]);
        fs::set_permissions(&config, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!output.status.success(), "{tool}");
        assert_eq!(env.active(tool), OLD);
        assert_eq!(env.claude.read_mcp_entry(tool).unwrap(), entry, "{tool}");
        let codex = |files: BTreeMap<PathBuf, String>| -> Vec<_> {
            files
                .into_iter()
                .filter(|(path, _)| !path.starts_with(env.home.join(".claude")))
                .filter(|(path, _)| !path.ends_with(".claude.json"))
                .collect()
        };
        assert_eq!(codex(env.files(CLAUDE_AND_CODEX)), codex(before), "{tool}");
    }
}

#[tokio::test]
async fn an_unreadable_disablement_record_stops_the_update_before_it_changes_anything() {
    for update in [&["update", "serena"][..], &["update"]] {
        let env = Env::new();
        env.install_old().await;
        env.run(&["mcp", "disable", "serena"]);
        let record = fs::read_dir(&env.paths.receipts)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.to_string_lossy().ends_with("codex_serena.disabled"))
            .unwrap();
        fs::write(&record, "damaged").unwrap();
        let before = env.files(CLAUDE_AND_CODEX);
        let output = env.kedvio(update);
        assert!(!output.status.success(), "{update:?}");
        assert_eq!(env.files(CLAUDE_AND_CODEX), before);
        assert_eq!(env.active("serena"), OLD);
        assert_eq!(env.active("context7"), OLD, "{update:?}");
        assert!(
            !env.paths
                .tools
                .join("serena/versions")
                .join(SERENA)
                .exists()
        );
    }
}

#[tokio::test]
async fn setup_still_switches_a_selected_tool_on() {
    let env = Env::new();
    env.install_old().await;
    env.run(&["mcp", "disable", "context7"]);
    env.run(&[
        "setup", "--tools", "context7", "--client", "claude", "--yes", "--json",
    ]);
    assert_eq!(
        env.claude.read_mcp_entry("context7").unwrap(),
        Some(env.recorded("context7", CONTEXT7, "claude"))
    );
    assert!(!env.claude.mcp_switched_off("context7").unwrap());
    assert!(env.codex.mcp_switched_off("context7").unwrap());
}

#[tokio::test]
async fn reviewed_update_and_repair_leave_a_switched_off_client_off() {
    let env = Env::new();
    env.install_old().await;
    env.run(&["mcp", "disable", "context7", "--client", "claude"]);
    let before = env.files(CLAUDE);
    for action in ["update-tool", "repair-tool"] {
        let preview: serde_json::Value = serde_json::from_str(&env.run(&[
            "manage",
            "plan",
            "--action",
            action,
            "--tool-id",
            "context7",
            "--managed-client",
            "claude",
            "--managed-client",
            "codex",
            "--managed-client",
            "opencode",
            "--json",
        ]))
        .unwrap();
        let id = preview["id"].as_str().unwrap();
        let result: serde_json::Value =
            serde_json::from_str(&env.run(&["manage", "apply", "--id", id, "--json"])).unwrap();
        assert_eq!(result["status"], "completed", "{action}: {result}");
        assert_eq!(env.active("context7"), CONTEXT7);
        assert_eq!(env.files(CLAUDE), before, "{action}");
        assert_eq!(
            env.codex.read_mcp_entry("context7").unwrap(),
            Some(env.recorded("context7", CONTEXT7, "codex"))
        );
        assert!(
            Receipt::load(&env.paths.receipts, "context7", CONTEXT7)
                .unwrap()
                .clients
                .contains_key("claude")
        );
    }
}

#[tokio::test]
async fn a_damaged_disablement_record_stops_a_reviewed_update() {
    let env = Env::new();
    env.install_old().await;
    env.run(&["mcp", "disable", "context7", "--client", "codex"]);
    let record = fs::read_dir(&env.paths.receipts)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "disabled"))
        .unwrap();
    fs::write(&record, "damaged").unwrap();
    let before = env.files(CODEX);
    let output = env.kedvio(&[
        "manage",
        "plan",
        "--action",
        "update-tool",
        "--tool-id",
        "context7",
        "--managed-client",
        "claude",
        "--managed-client",
        "codex",
        "--managed-client",
        "opencode",
        "--json",
    ]);
    assert!(!output.status.success());
    assert_eq!(env.files(CODEX), before);
    assert_eq!(env.active("context7"), OLD);
}
