//! What Kedvio must leave alone in the user's own files.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output};

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::ClientAdapter;
use kedvio::clients::shell::ShellManager;
use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
use kedvio::core::paths::KedvioPaths;
use tempfile::TempDir;

fn kedvio(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("state"))
        .env_remove("CODEX_HOME")
        .env_remove("CLAUDE_CONFIG_DIR")
        .output()
        .unwrap()
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn entry(command: &str) -> McpEntry {
    McpEntry {
        command: command.into(),
        args: vec!["start".into()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    }
}

fn adapters(temp: &TempDir) -> (KedvioPaths, McpClientAdapters) {
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let adapters = McpClientAdapters::with_home(temp.path().to_path_buf(), &paths);
    (paths, adapters)
}

fn switch(paths: &KedvioPaths, adapters: &McpClientAdapters, client: &str, on: bool) {
    let (tool, client) = ("serena".to_string(), Some(client.to_string()));
    let action = if on {
        McpAction::Enable { tool, client }
    } else {
        McpAction::Disable { tool, client }
    };
    run_with_adapters(paths, action, adapters).unwrap();
}

#[test]
fn opencode_settings_keep_their_comments_and_order() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = adapters(&temp);
    let file = temp.path().join(".config/opencode/opencode.json");
    let original = "{\n  // mine\n  \"theme\": \"dark\",\n  \"mcp\": {\n    \"zeta\": { \"type\": \"local\", \"command\": [\"z\"] } // keep\n  }\n}\n";
    write(&file, original);

    adapters
        .opencode
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let added = fs::read_to_string(&file).unwrap();
    assert!(
        added.contains("// mine") && added.contains("// keep"),
        "{added}"
    );
    assert!(added.find("theme") < added.find("\"mcp\""), "{added}");
    assert_eq!(
        adapters.opencode.read_mcp_entry("serena").unwrap(),
        Some(entry("s"))
    );

    adapters.opencode.remove_mcp_entry("serena").unwrap();
    let removed = fs::read_to_string(&file).unwrap();
    assert!(removed.contains("// mine") && removed.contains("// keep"));
    assert!(!removed.contains("serena"), "{removed}");
}

#[test]
fn codex_settings_keep_their_comments_and_order() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = adapters(&temp);
    let file = temp.path().join(".codex/config.toml");
    let original = "# local only\n[mcp_servers.zeta]\ncommand = \"z\"\n\n# second\n[mcp_servers.alpha]\ncommand = \"a\"\n";
    write(&file, original);
    adapters
        .codex
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    assert!(fs::read_to_string(&file).unwrap().starts_with(original));
    adapters.codex.remove_mcp_entry("serena").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

#[test]
fn a_setting_added_to_a_server_survives_updates_and_switching() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = adapters(&temp);
    adapters
        .codex
        .write_mcp_entry("serena", &entry("old"))
        .unwrap();
    let codex = temp.path().join(".codex/config.toml");
    let text = fs::read_to_string(&codex).unwrap();
    let text = text.replace(
        "[mcp_servers.serena]\n",
        "[mcp_servers.serena]\nstartup_timeout_sec = 60\n",
    );
    fs::write(&codex, text).unwrap();
    adapters
        .codex
        .write_mcp_entry("serena", &entry("new"))
        .unwrap();
    adapters.codex.disable_mcp_entry("serena").unwrap();
    assert!(!fs::read_to_string(&codex).unwrap().contains("serena"));
    adapters
        .codex
        .write_mcp_entry("serena", &entry("new"))
        .unwrap();
    let text = fs::read_to_string(&codex).unwrap();
    assert!(text.contains("startup_timeout_sec = 60"), "{text}");
    assert!(text.contains("\"new\"") && !text.contains("\"old\""));

    adapters
        .claude
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let claude = temp.path().join(".claude.json");
    let text = fs::read_to_string(&claude).unwrap();
    fs::write(
        &claude,
        text.replace("\"command\"", "\"timeout\": 9, \"command\""),
    )
    .unwrap();
    adapters.claude.disable_mcp_entry("serena").unwrap();
    assert!(!fs::read_to_string(&claude).unwrap().contains("serena"));
    adapters
        .claude
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    assert!(
        fs::read_to_string(&claude)
            .unwrap()
            .contains("\"timeout\": 9")
    );

    adapters
        .opencode
        .write_mcp_entry("serena", &entry("old"))
        .unwrap();
    let opencode = temp.path().join(".config/opencode/opencode.json");
    let text = fs::read_to_string(&opencode).unwrap();
    fs::write(
        &opencode,
        text.replace("\"type\"", "\"timeout\": 9, \"type\""),
    )
    .unwrap();
    adapters
        .opencode
        .write_mcp_entry("serena", &entry("new"))
        .unwrap();
    switch(&paths, &adapters, "opencode", false);
    switch(&paths, &adapters, "opencode", true);
    let text = fs::read_to_string(&opencode).unwrap();
    assert!(
        text.contains("\"timeout\": 9") && text.contains("\"new\""),
        "{text}"
    );
}

#[test]
fn an_opencode_server_of_the_users_is_never_switched() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = adapters(&temp);
    let file = temp.path().join(".config/opencode/opencode.json");
    for on in [true, false] {
        let text = format!(
            "{{\"mcp\":{{\"serena\":{{\"type\":\"local\",\"command\":[\"mine\"],\"enabled\":{on}}}}}}}"
        );
        write(&file, &text);
        switch(&paths, &adapters, "opencode", !on);
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}

#[test]
fn a_linked_backup_never_replaces_what_it_points_to() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    let precious = home.join("precious.txt");
    write(&precious, "precious");
    let agents = home.join(".codex/AGENTS.md");
    write(&agents, "mine\n");
    symlink(&precious, home.join(".codex/AGENTS.md.kedvio-backup")).unwrap();

    let output = kedvio(home, &["optimize", "enable", "--client", "codex"]);
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&precious).unwrap(), "precious");
    assert_eq!(fs::read_to_string(&agents).unwrap(), "mine\n");
}

#[test]
fn a_read_only_file_is_not_replaced() {
    let temp = TempDir::new().unwrap();
    let file = temp.path().join("settings");
    write(&file, "mine");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
    let error = kedvio::config::atomic_write(&file, b"theirs").unwrap_err();
    assert!(error.to_string().contains("read-only"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "mine");
}

#[test]
fn linked_shell_profiles_are_edited_where_they_live() {
    let temp = TempDir::new().unwrap();
    let real = temp.path().join("dotfiles/zshrc");
    write(&real, "export A=1\n");
    let link = temp.path().join(".zshrc");
    symlink(&real, &link).unwrap();
    let broken = temp.path().join(".zprofile");
    symlink(temp.path().join("gone"), &broken).unwrap();
    let new = temp.path().join(".zshenv");
    let shell = ShellManager::with_targets(vec![broken, link.clone(), new.clone()]);

    shell.ensure_path_block(Path::new("/tool/bin")).unwrap();
    assert!(link.is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("/tool/bin"));
    assert!(new.exists());

    shell.remove_all_managed_blocks().unwrap();
    assert_eq!(fs::read_to_string(&real).unwrap(), "export A=1\n");
    assert!(
        !new.exists(),
        "a profile that held only Kedvio's lines goes"
    );
}

#[test]
fn turning_features_off_leaves_no_empty_files() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    for client in ["codex", "opencode"] {
        for change in ["enable", "disable"] {
            let output = kedvio(home, &["optimize", change, "--client", client]);
            assert!(output.status.success(), "{output:?}");
        }
    }
    let context7 = McpClientAdapters::with_home(
        home.to_path_buf(),
        &KedvioPaths::from_root(home.join("state")),
    );
    for client in [
        &context7.claude as &dyn ClientAdapter,
        &context7.codex,
        &context7.opencode,
    ] {
        client.write_mcp_entry("context7", &entry("c")).unwrap();
        client.remove_mcp_entry("context7").unwrap();
    }
    for file in [
        ".codex/AGENTS.md",
        ".config/opencode/AGENTS.md",
        ".config/opencode/plugins",
        ".config/opencode/skills",
        ".claude/skills",
        ".claude/CLAUDE.md",
        ".agents",
    ] {
        assert!(!home.join(file).exists(), "{file} was left behind");
    }
}

#[test]
fn without_a_home_folder_the_current_one_is_never_used() {
    let temp = TempDir::new().unwrap();
    let file = temp.path().join(".claude.json");
    write(
        &file,
        "{\"mcpServers\":{\"a\":{\"command\":\"a\",\"tools\":[{\"name\":\"x\",\"inputSchema\":{\"properties\":{\"q\":{\"description\":\"long\"}}}}]}}}",
    );
    let before = fs::read_to_string(&file).unwrap();
    for home in [None, Some("")] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
        command
            .args(["mcp", "compact", "--client", "claude"])
            .current_dir(temp.path())
            .env_remove("HOME")
            .env("KEDVIO_ROOT", temp.path().join("state"));
        if let Some(home) = home {
            command.env("HOME", home);
        }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("HOME must be set"));
    }
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn learn_keeps_every_managed_block() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(home)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    git(&["init", "-q"]);
    for _ in 0..3 {
        git(&["commit", "-q", "--allow-empty", "-m", "fix lint formatting"]);
    }
    let block = |body: &str| {
        format!("<!-- BEGIN KEDVIO MANAGED -->\n{body}\n<!-- END KEDVIO MANAGED -->\n")
    };
    let agents = home.join("AGENTS.md");
    write(
        &agents,
        &format!("# x\n{}\n{}", block("first"), block("second")),
    );
    let output = kedvio(home, &["learn", "--yes"]);
    assert!(output.status.success(), "{output:?}");
    let text = fs::read_to_string(&agents).unwrap();
    assert!(text.contains("first") && text.contains("second"), "{text}");
}

#[test]
fn a_linked_file_is_never_deleted_when_it_ends_up_empty() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    for client in ["codex", "claude"] {
        assert!(
            kedvio(home, &["optimize", "enable", "--client", client])
                .status
                .success()
        );
    }
    let files = [".codex/AGENTS.md", ".claude/settings.json"];
    for (index, name) in files.iter().enumerate() {
        let real = home.join(format!("dotfiles/{index}"));
        fs::create_dir_all(real.parent().unwrap()).unwrap();
        fs::rename(home.join(name), &real).unwrap();
        symlink(&real, home.join(name)).unwrap();
    }
    let output = kedvio(home, &["uninstall", "--yes"]);
    assert!(output.status.success(), "{output:?}");
    for name in files {
        assert!(home.join(name).is_symlink(), "{name} is no longer a link");
        let text = fs::read_to_string(home.join(name)).expect("the linked file is gone");
        assert!(
            !text.contains("KEDVIO") && !text.contains("optimize-hook"),
            "{text}"
        );
    }
}

#[test]
fn a_hook_file_keeps_what_else_it_holds() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    let settings = home.join(".claude/settings.json");
    write(&settings, "{\n  \"model\": \"opus\"\n}\n");
    for change in ["enable", "disable"] {
        assert!(
            kedvio(home, &["optimize", change, "--client", "claude"])
                .status
                .success()
        );
    }
    let left: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(left, serde_json::json!({"model": "opus"}));
}

/// `a` with Serena registered and an option of the user's added to it.
fn with_timeout(temp: &TempDir, adapters: &McpClientAdapters) -> std::path::PathBuf {
    adapters
        .codex
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let file = temp.path().join(".codex/config.toml");
    let text = fs::read_to_string(&file).unwrap();
    let head = "[mcp_servers.serena]\n";
    fs::write(
        &file,
        text.replace(head, &format!("{head}startup_timeout_sec = 60\n")),
    )
    .unwrap();
    file
}

#[test]
fn a_failed_switch_on_keeps_what_the_user_added() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = adapters(&temp);
    let file = with_timeout(&temp, &adapters);
    adapters.codex.disable_mcp_entry("serena").unwrap();
    // Switching off again must not lose it either.
    adapters.codex.disable_mcp_entry("serena").unwrap();

    let mode = |mode| fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o444);
    assert!(
        adapters
            .codex
            .write_mcp_entry("serena", &entry("s"))
            .is_err()
    );
    mode(0o644);
    adapters
        .codex
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("startup_timeout_sec = 60"), "{text}");
}

#[test]
fn a_server_the_user_removed_does_not_bring_old_options_back() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = adapters(&temp);
    let file = with_timeout(&temp, &adapters);
    adapters
        .codex
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    fs::write(&file, "").unwrap();
    adapters.codex.disable_mcp_entry("serena").unwrap();
    adapters
        .codex
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(!text.contains("startup_timeout_sec"), "{text}");
}

#[test]
fn a_linked_settings_backup_is_replaced_not_followed() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = adapters(&temp);
    let precious = temp.path().join("precious.txt");
    write(&precious, "precious");
    let clients: [(&dyn ClientAdapter, &str); 3] = [
        (&adapters.claude, "claude_code_backups/serena.json.bak"),
        (&adapters.codex, "codex_backups/serena.toml.bak"),
        (&adapters.opencode, "opencode_backups/serena.json.bak"),
    ];
    for (client, backup) in clients {
        client.write_mcp_entry("serena", &entry("s")).unwrap();
        let backup = paths.receipts.join(backup);
        fs::create_dir_all(backup.parent().unwrap()).unwrap();
        let _ = fs::remove_file(&backup);
        symlink(&precious, &backup).unwrap();
        client.remove_mcp_entry("serena").unwrap();
        assert_eq!(fs::read_to_string(&precious).unwrap(), "precious");
        assert!(!backup.is_symlink() && fs::read_to_string(&backup).unwrap().contains("serena"));
    }
}

#[test]
fn comments_inside_an_opencode_server_stay() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = adapters(&temp);
    adapters
        .opencode
        .write_mcp_entry("serena", &entry("s"))
        .unwrap();
    let file = temp.path().join(".config/opencode/opencode.json");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("\"command\"", "// why\n      \"command\""),
    )
    .unwrap();
    for on in [false, true] {
        switch(&paths, &adapters, "opencode", on);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("// why"), "{text}");
        assert!(text.contains(&format!("\"enabled\": {on}")), "{text}");
    }
}

#[test]
fn opencode_settings_are_never_grown_past_what_kedvio_reads() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = adapters(&temp);
    let file = temp.path().join(".config/opencode/opencode.json");
    let text = format!(
        "{{\n  // {}\n  \"theme\": \"dark\"\n}}\n",
        "x".repeat(1024 * 1024 - 60)
    );
    write(&file, &text);
    assert!(
        adapters
            .opencode
            .write_mcp_entry("serena", &entry("s"))
            .is_err()
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}
