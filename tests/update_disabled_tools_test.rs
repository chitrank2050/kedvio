//! Updating a tool must leave alone clients where the user turned it off or never set it up.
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
use kedvio::clients::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::{Context7Integration, MarkItDownIntegration, SerenaIntegration};
use kedvio::runtime::{NodeRuntime, PythonRuntime};
use kedvio::state::receipt::Receipt;

const OLD: &str = "0.0.9";
const CONTEXT7: &str = "4.9.15";
const SERENA: &str = "1.7.0";
const MARKITDOWN: &str = "0.1.10";

const NODE: &str = "#!/bin/sh\necho 'context7 v22.0.0'\n";
const NPM: &str = "#!/bin/sh
mkdir -p node_modules/@upstash/context7-mcp/dist
echo '// entrypoint' > node_modules/@upstash/context7-mcp/dist/index.js
";
const PYTHON: &str = r#"#!/bin/sh
[ "$1" = "-I" ] && shift
if [ "$2" = venv ]; then
    mkdir -p "$3/bin" && cp "$0" "$3/bin/python3"
elif [ "$2" = pip ]; then
    cp "$0" "$(dirname "$0")/serena"
    cp "$0" "$(dirname "$0")/markitdown"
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

    /// Installs `version` of one tool for the given clients only.
    async fn install(&self, tool: &str, version: &str, adapters: &[&dyn ClientAdapter]) {
        let python = PythonRuntime::new(self.paths.clone());
        match tool {
            "context7" => self.context7(version).install(adapters).await,
            "serena" => {
                SerenaIntegration::with_version(self.paths.clone(), python, version)
                    .install(adapters)
                    .await
            }
            "markitdown" => {
                let shell = ShellManager::from_home(&self.home);
                MarkItDownIntegration::with_version(self.paths.clone(), python, shell, version)
                    .install(adapters)
                    .await
            }
            other => panic!("no stand-in for {other}"),
        }
        .unwrap();
    }

    /// Clients listed in the receipt of an installed version.
    fn chosen(&self, tool: &str, version: &str) -> Vec<String> {
        let receipt = Receipt::load(&self.paths.receipts, tool, version).unwrap();
        receipt.clients.into_keys().collect()
    }

    fn manage(&self, action: &str, tool: &str, client: &str) {
        let preview: serde_json::Value = serde_json::from_str(&self.run(&[
            "manage",
            "plan",
            "--action",
            action,
            "--tool-id",
            tool,
            "--managed-client",
            client,
            "--json",
        ]))
        .unwrap();
        let id = preview["id"].as_str().unwrap();
        let result: serde_json::Value =
            serde_json::from_str(&self.run(&["manage", "apply", "--id", id, "--json"])).unwrap();
        assert_eq!(result["status"], "completed", "{action}: {result}");
    }

    fn kedvio(&self, args: &[&str]) -> Output {
        let bin = self.paths.root.join("test-bin");
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("HOME", &self.home)
            // No client installed on this machine may run and write into the test home.
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            // Nothing may be downloaded.
            .env("HTTPS_PROXY", "http://127.0.0.1:9")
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
const OPENCODE: &[&str] = &[".config"];
const CODEX_AND_OPENCODE: &[&str] = &[".codex", ".agents", ".config"];
const ALL: &[&str] = &[".claude.json", ".claude", ".codex", ".agents", ".config"];

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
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

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn update_changes_only_the_clients_a_tool_was_set_up_for() {
    let tools = [
        ("context7", CONTEXT7),
        ("serena", SERENA),
        ("markitdown", MARKITDOWN),
    ];
    for (tool, version) in tools {
        let env = Env::new();
        env.install(tool, OLD, &[&env.claude]).await;
        let before = env.files(CODEX_AND_OPENCODE);
        env.run(&["update", tool]);
        assert_eq!(env.active(tool), version);
        assert_eq!(env.files(CODEX_AND_OPENCODE), before, "{tool}");
        assert_eq!(env.chosen(tool, version), ["claude"], "{tool}");
    }

    let env = Env::new();
    for (tool, _) in tools {
        env.install(tool, OLD, &[&env.codex]).await;
    }
    let before = env.files(&[".claude.json", ".claude", ".config"]);
    env.run(&["update"]);
    assert_eq!(env.files(&[".claude.json", ".claude", ".config"]), before);
    for (tool, version) in tools {
        assert_eq!(env.active(tool), version);
        assert_eq!(env.chosen(tool, version), ["codex"], "{tool}");
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn update_keeps_clients_that_were_set_up_with_different_versions() {
    let env = Env::new();
    env.install("context7", "0.9.0", &[&env.claude]).await;
    env.install("context7", OLD, &[&env.codex]).await;
    let before = env.files(OPENCODE);
    env.run(&["update", "context7"]);
    assert_eq!(env.chosen("context7", CONTEXT7), ["claude", "codex"]);
    assert_eq!(env.files(OPENCODE), before);
}

#[test]
fn updating_ponytail_runs_only_the_client_it_was_set_up_for() {
    let env = Env::new();
    let log = env.paths.root.join("client-runs");
    for client in ["claude", "codex"] {
        let text = format!("#!/bin/sh\necho {client} >> '{}'\nexit 1\n", log.display());
        script(&env.paths.root.join("test-bin").join(client), &text);
    }
    let receipt = serde_json::json!({
        "schema_version": 1, "tool": "ponytail", "version": "1.0.0",
        "checksum": "source-git:old", "installed_at": "2026-01-01T00:00:00Z", "paths": [],
        "clients": {"codex": {
            "entry_type": "plugin", "entry_name": "ponytail", "entry_content": {}
        }}
    });
    fs::write(
        env.paths.receipts.join("ponytail-1_0_0.json"),
        receipt.to_string(),
    )
    .unwrap();
    env.kedvio(&["update", "ponytail"]);
    let runs = fs::read_to_string(log).unwrap();
    assert!(runs.lines().all(|client| client == "codex"), "{runs}");
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn update_does_not_bring_back_a_tool_removed_from_one_client() {
    let env = Env::new();
    env.install("context7", OLD, &env.adapters()).await;
    env.manage("remove-tool", "context7", "codex");
    let before = env.files(CODEX);
    env.run(&["update", "context7"]);
    assert_eq!(env.files(CODEX), before);
    assert_eq!(env.codex.read_mcp_entry("context7").unwrap(), None);
    assert_eq!(env.chosen("context7", CONTEXT7), ["claude", "opencode"]);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn update_tells_a_switched_off_client_from_one_never_set_up() {
    let env = Env::new();
    env.install("context7", OLD, &[&env.claude, &env.codex])
        .await;
    env.run(&["mcp", "disable", "context7", "--client", "claude"]);
    let (claude, opencode) = (env.files(CLAUDE), env.files(OPENCODE));

    env.run(&["update", "context7"]);

    assert_eq!(env.files(CLAUDE), claude);
    assert_eq!(env.files(OPENCODE), opencode);
    assert_eq!(env.chosen("context7", CONTEXT7), ["claude", "codex"]);
    env.run(&["mcp", "enable", "context7", "--client", "claude"]);
    assert_eq!(
        env.claude.read_mcp_entry("context7").unwrap(),
        Some(env.recorded("context7", CONTEXT7, "claude"))
    );
    assert!(!env.home.join(".config").exists());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn resuming_an_unfinished_update_uses_the_same_clients() {
    let env = Env::new();
    env.install("context7", OLD, &[&env.codex]).await;
    // An update that stopped after switching versions: active, but without a receipt.
    let tool = env.paths.tools.join("context7");
    fs::create_dir_all(tool.join("versions").join(CONTEXT7)).unwrap();
    fs::remove_file(tool.join("current")).unwrap();
    std::os::unix::fs::symlink(tool.join("versions").join(CONTEXT7), tool.join("current")).unwrap();
    env.run(&["update"]);
    assert_eq!(env.chosen("context7", CONTEXT7), ["codex"]);
    assert!(env.claude.read_mcp_entry("context7").unwrap().is_none());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn update_stops_before_any_change_when_it_cannot_tell_which_clients_use_a_tool() {
    for damage in ["unreadable", "missing", "no clients"] {
        for update in [&["update", "serena"][..], &["update"]] {
            let env = Env::new();
            env.install("context7", OLD, &[&env.claude]).await;
            env.install("serena", OLD, &[&env.claude]).await;
            let path = env.paths.receipts.join("serena-0_0_9.json");
            match damage {
                "unreadable" => fs::write(&path, "{").unwrap(),
                "missing" => fs::remove_file(&path).unwrap(),
                _ => {
                    let mut receipt = Receipt::load(&env.paths.receipts, "serena", OLD).unwrap();
                    receipt.clients.clear();
                    receipt.save(&env.paths.receipts).unwrap();
                }
            }
            let before = env.files(ALL);

            let output = env.kedvio(update);

            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            assert!(!output.status.success(), "{damage} {update:?}");
            assert!(text.contains("kedvio setup --tools serena"), "{text}");
            assert_eq!(env.files(ALL), before, "{damage} {update:?}");
            assert_eq!(env.active("context7"), OLD);
            assert_eq!(env.active("serena"), OLD);
            assert!(
                !env.paths
                    .tools
                    .join("serena/versions")
                    .join(SERENA)
                    .exists()
            );

            // The advice works.
            if damage == "unreadable" {
                fs::remove_file(&path).unwrap();
            }
            env.run(&[
                "setup", "--tools", "serena", "--client", "claude", "--yes", "--json",
            ]);
            env.run(&["update"]);
            assert_eq!(env.active("serena"), SERENA);
            assert_eq!(env.chosen("serena", SERENA), ["claude"]);
        }
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn updating_a_tool_that_was_never_installed_sets_nothing_up() {
    for tool in [
        "markitdown",
        "context7",
        "serena",
        "codebase-memory",
        "ponytail",
        "rtk",
    ] {
        let env = Env::new();
        let before = env.files(ALL);
        let output = env.kedvio(&["update", tool]);
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!output.status.success(), "{tool}");
        assert!(
            text.contains(&format!("kedvio setup --tools {tool}")),
            "{text}"
        );
        assert_eq!(env.files(ALL), before, "{tool}");
        assert!(!env.paths.tools.join(tool).exists(), "{tool}");
    }
}

#[test]
fn updating_everything_says_that_ponytail_was_left_out() {
    let env = Env::new();
    assert!(!env.run(&["update"]).contains("Ponytail"));
    let receipt = serde_json::json!({
        "schema_version": 1, "tool": "ponytail", "version": "1.0.0",
        "checksum": "source-git:old", "installed_at": "2026-01-01T00:00:00Z", "paths": [],
        "clients": {"codex": {
            "entry_type": "plugin", "entry_name": "ponytail", "entry_content": {}
        }}
    });
    fs::write(
        env.paths.receipts.join("ponytail-1_0_0.json"),
        receipt.to_string(),
    )
    .unwrap();
    let text = env.run(&["update"]);
    assert!(text.contains("kedvio update ponytail"), "{text}");
}
