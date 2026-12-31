//! Tests for Codex adapter and format-preserving TOML handling.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{Capability, ClientAdapter, HookSpec, PluginAddon};

/// Build a Codex adapter rooted in a temp directory.
fn make_adapter(dir: &Path) -> kedvio::clients::CodexAdapter {
    let receipts = dir.join("receipts");
    std::fs::create_dir_all(&receipts).expect("create receipts dir");
    kedvio::clients::CodexAdapter::new(dir.to_path_buf(), receipts)
}

fn test_entry(command: &str) -> McpEntry {
    McpEntry {
        command: command.to_string(),
        args: vec!["--test".into()],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

/// Writing into an empty (non-existent) config creates the file with [mcp_servers.<id>] and stores entry.
#[test]
fn write_into_empty_config() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("serena", &test_entry("/bin/serena"))
        .expect("write");
    let read = adapter.read_mcp_entry("serena").expect("read");
    assert_eq!(read.as_ref(), Some(&test_entry("/bin/serena")));

    let cfg_path = dir.join(".codex/config.toml");
    assert!(cfg_path.exists(), "~/.codex/config.toml must exist");
    let raw = std::fs::read_to_string(cfg_path).expect("config file");
    assert!(
        raw.contains("[mcp_servers.serena]"),
        "config must contain [mcp_servers.serena] table, got:\n{raw}"
    );
    assert!(raw.contains("command = \"/bin/serena\""));
}

/// Format-preserving TOML edits keep comments, top-level keys, and other tables untouched.
#[test]
fn format_preserving_preserves_comments_and_other_keys() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let initial_toml = r#"# Primary developer configuration
model = "o3-mini"
temperature = 0.2

# Custom local server
[mcp_servers.custom]
command = "/usr/local/bin/custom"
args = ["--verbose"]
"#;

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, initial_toml).expect("write initial toml");

    // Add new server entry via adapter
    adapter
        .write_mcp_entry("serena", &test_entry("/bin/serena"))
        .expect("write serena");

    let updated = std::fs::read_to_string(&cfg_path).expect("read updated");
    assert!(
        updated.contains("# Primary developer configuration"),
        "top-level comment preserved"
    );
    assert!(
        updated.contains("model = \"o3-mini\""),
        "top-level key preserved"
    );
    assert!(
        updated.contains("# Custom local server"),
        "server comment preserved"
    );
    assert!(
        updated.contains("[mcp_servers.custom]"),
        "existing server table preserved"
    );
    assert!(
        updated.contains("[mcp_servers.serena]"),
        "new server table added"
    );

    // Both servers are readable
    let custom = adapter.read_mcp_entry("custom").expect("read custom");
    assert!(custom.is_some(), "existing server must be readable");
    assert_eq!(
        custom.as_ref().map(|c| c.command.as_str()),
        Some("/usr/local/bin/custom")
    );

    let serena = adapter.read_mcp_entry("serena").expect("read serena");
    assert_eq!(serena.as_ref(), Some(&test_entry("/bin/serena")));
}

/// Reads entries formatted as inline tables in addition to standard tables.
#[test]
fn handles_inline_and_standard_tables() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let inline_toml = r#"
[mcp_servers]
inline_server = { command = "/bin/inline", args = ["--arg1", "--arg2"] }
"#;

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, inline_toml).expect("seed");

    let read = adapter
        .read_mcp_entry("inline_server")
        .expect("read inline")
        .expect("must exist");
    assert_eq!(read.command, "/bin/inline");
    assert_eq!(read.args, vec!["--arg1", "--arg2"]);
}

/// A user MCP entry with a different value is preserved when kedvio has no receipt.
#[test]
fn user_entry_is_preserved() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &cfg_path,
        "[mcp_servers.user]\ncommand = \"/bin/user\"\nargs = []\n",
    )
    .expect("seed config");

    let user_entry = McpEntry {
        command: "/bin/user".into(),
        args: vec![],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    };

    adapter
        .write_mcp_entry("user", &test_entry("/bin/kedvio"))
        .expect("write should not overwrite");

    let read = adapter.read_mcp_entry("user").expect("read");
    assert_eq!(read.as_ref(), Some(&user_entry), "user entry must remain");
}

/// Removal leaves the entry untouched when the live value differs from the receipt.
#[test]
fn removal_leaves_modified_entry() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/orig"))
        .expect("install");

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::write(
        &cfg_path,
        "[mcp_servers.srv]\ncommand = \"/bin/edited\"\nargs = [\"--test\"]\n",
    )
    .expect("write edited");

    adapter.remove_mcp_entry("srv").expect("remove");
    let read = adapter.read_mcp_entry("srv").expect("read");
    assert!(
        read.is_some(),
        "entry modified by user must survive removal"
    );
}

/// Removal deletes the entry when the live value matches the receipt.
#[test]
fn removal_deletes_matching_entry() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect("install");
    adapter.remove_mcp_entry("srv").expect("remove");
    assert_eq!(adapter.read_mcp_entry("srv").expect("read"), None);
}

/// A non-UTF-8 config file is surfaced as an error, not silently dropped.
#[test]
fn non_utf8_config_is_error() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, vec![0xff, 0xfe, 0x01]).expect("seed");

    let err = adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect_err("non-utf8 must fail");
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::NonUtf8 { .. }
    ));
}

/// A corrupted (invalid TOML) config is surfaced as an error.
#[test]
fn invalid_toml_config_is_error() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let cfg_path = dir.join(".codex/config.toml");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, b"[[invalid toml").expect("seed");

    let err = adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect_err("invalid toml must fail");
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::InvalidConfig(_)
    ));
}

/// `verify_mcp_entry` passes when live matches receipt and fails otherwise.
#[test]
fn verify_mcp_entry_matches_receipt() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert!(adapter.verify_mcp_entry("missing").is_err());

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect("install");
    adapter.verify_mcp_entry("srv").expect("verify ok");

    // Tamper the live entry -> verify must fail.
    let cfg_path = dir.join(".codex/config.toml");
    std::fs::write(
        &cfg_path,
        "[mcp_servers.srv]\ncommand = \"/bin/tampered\"\nargs = [\"--test\"]\n",
    )
    .expect("write");

    assert!(adapter.verify_mcp_entry("srv").is_err());
}

/// Managed instructions in AGENTS.md round-trip: write, read back, rewrite, remove.
/// Non-managed user instructions are strictly preserved.
#[test]
fn managed_instructions_roundtrip() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.read_managed_instructions(), None);

    let agents_path = dir.join(".codex/AGENTS.md");
    std::fs::create_dir_all(agents_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &agents_path,
        "# Custom Project Guidelines\nAlways write tests.\n",
    )
    .expect("write user guidelines");

    let instruction_body =
        "## Document Conversion (Kedvio-managed)\nFor PDF files: run `markitdown <path>`";
    adapter
        .write_managed_instructions(instruction_body)
        .expect("write instructions");

    let read_back = adapter.read_managed_instructions();
    assert_eq!(read_back.as_deref(), Some(instruction_body));

    let file_content = std::fs::read_to_string(&agents_path).expect("read agents.md");
    assert!(file_content.contains("# Custom Project Guidelines"));
    assert!(file_content.contains("<!-- BEGIN KEDVIO MANAGED -->"));
    assert!(file_content.contains("<!-- END KEDVIO MANAGED -->"));

    // Rewriting replaces the managed block in-place without duplicating
    let updated_body = "## Document Conversion (Kedvio-managed)\nFor all files";
    adapter
        .write_managed_instructions(updated_body)
        .expect("rewrite");
    assert_eq!(
        adapter.read_managed_instructions().as_deref(),
        Some(updated_body)
    );

    // Remove managed block, verify user content remains intact
    adapter.remove_managed_instructions().expect("remove");
    assert_eq!(adapter.read_managed_instructions(), None);

    let remaining = std::fs::read_to_string(&agents_path).expect("read remaining");
    assert!(remaining.contains("# Custom Project Guidelines"));
    assert!(remaining.contains("Always write tests."));
    assert!(!remaining.contains("KEDVIO MANAGED"));
}

/// Also supports stripping prefixed markers like `<!-- BEGIN KEDVIO MANAGED: markitdown -->`.
#[test]
fn managed_instructions_handles_custom_marker_tag() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let agents_path = dir.join(".codex/AGENTS.md");
    std::fs::create_dir_all(agents_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &agents_path,
        "<!-- BEGIN KEDVIO MANAGED: markitdown -->\n## Document Conversion\n<!-- END KEDVIO MANAGED: markitdown -->\n",
    )
    .expect("write tagged instructions");

    assert_eq!(
        adapter.read_managed_instructions().as_deref(),
        Some("## Document Conversion")
    );

    adapter.remove_managed_instructions().expect("remove");
    assert_eq!(adapter.read_managed_instructions(), None);
}

/// Managed instructions for Codex support token economy rules (surgical reads, MCP navigation, RTK).
#[test]
fn managed_instructions_preserves_token_economy_rules() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let instruction_body = r#"When running verbose CLI commands (such as `cargo test`, `npm test`, `git status`, `pytest`), prefix them with `rtk` (e.g. `rtk cargo test`) to compress and filter output tokens before processing.

To preserve context window and reduce prefill latency on local models:
- Before reading files, use `codebase-memory` or `serena` MCP tools to locate symbols and call sites.
- Never read whole files over 150 lines without specifying line slices (`StartLine`/`EndLine`).
- Filter command outputs and avoid broad repository-wide searches."#;

    adapter
        .write_managed_instructions(instruction_body)
        .expect("write token economy instructions");

    let read_back = adapter.read_managed_instructions();
    assert_eq!(read_back.as_deref(), Some(instruction_body));

    let agents_path = dir.join(".codex/AGENTS.md");
    let content = std::fs::read_to_string(&agents_path).expect("read agents.md");
    assert!(content.contains("rtk"));
    assert!(content.contains("codebase-memory"));
    assert!(content.contains("StartLine"));
    assert!(content.contains("150 lines"));
}

/// Codex creates backups prior to modifying an existing config.
#[test]
fn backup_created_on_write() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv1", &test_entry("/bin/srv1"))
        .expect("install 1");
    adapter
        .write_mcp_entry("srv2", &test_entry("/bin/srv2"))
        .expect("install 2");

    let backup_file = dir.join("receipts/codex_backups/srv2.toml.bak");
    assert!(
        backup_file.exists(),
        "backup file must exist after second write"
    );
}

/// Plugin addon requires marketplace repository string.
#[test]
fn plugin_addon_requires_marketplace() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let addon = PluginAddon {
        id: "ponytail".into(),
        name: "Ponytail".into(),
        version: "1.0.0".into(),
        client: "codex".into(),
        marketplace: None,
        plugin_ref: Some("ponytail@1".into()),
    };
    assert!(adapter.install_plugin(&addon).is_err());
}

/// Codex adapter reports proper metadata and capabilities, and writes hooks only when asked.
#[test]
fn codex_metadata_and_capabilities() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.id(), "codex");
    assert_eq!(adapter.name(), "Codex CLI");
    assert_eq!(
        adapter.capabilities(),
        vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Instructions,
        ]
    );

    let hook = HookSpec {
        id: "hook-1".into(),
        name: "Hook One".into(),
        version: "1.0.0".into(),
        client: "codex".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    // Removing a hook that was never installed changes nothing.
    assert!(adapter.remove_hook(&hook).is_ok());
    assert!(!dir.join(".codex/hooks.json").exists());

    // A hook the user already has survives install and removal of Kedvio's.
    let hooks_path = dir.join(".codex/hooks.json");
    std::fs::create_dir_all(hooks_path.parent().expect("parent")).expect("dir");
    let user_entry = serde_json::json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "user-hook"}]});
    std::fs::write(
        &hooks_path,
        serde_json::json!({"hooks": {"PreToolUse": [user_entry.clone()]}}).to_string(),
    )
    .expect("write");
    adapter.install_hook(&hook).expect("install");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&hooks_path).expect("read")).expect("json");
    let entries = written["hooks"]["PreToolUse"].as_array().expect("entries");
    assert_eq!(entries.len(), 2);
    assert!(entries.contains(&user_entry));
    assert_eq!(entries[1]["hooks"][0]["command"], "test-hook");

    adapter.remove_hook(&hook).expect("remove");
    let restored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&hooks_path).expect("read")).expect("json");
    assert_eq!(
        restored["hooks"]["PreToolUse"],
        serde_json::json!([user_entry])
    );

    // Codex does not accept events it lacks.
    let failure = HookSpec {
        event: "PostToolUseFailure".into(),
        ..hook
    };
    assert!(adapter.install_hook(&failure).is_err());
}

#[test]
fn managed_entry_updates_and_user_customizations_survive_reinstall() {
    let dir = tempfile::tempdir().expect("tmp");
    let adapter = make_adapter(dir.path());
    let original = test_entry("/managed/original");
    let updated = test_entry("/managed/updated");
    adapter
        .write_mcp_entry("serena", &original)
        .expect("initial install");
    adapter
        .write_mcp_entry("serena", &updated)
        .expect("managed update");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(updated.clone())
    );

    let path = dir.path().join(".codex/config.toml");
    let text = std::fs::read_to_string(&path).expect("read config");
    std::fs::write(&path, text.replace("/managed/updated", "/user/custom")).expect("customize");
    adapter
        .write_mcp_entry("serena", &original)
        .expect("reinstall");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(test_entry("/user/custom"))
    );
    adapter.remove_mcp_entry("serena").expect("uninstall");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(test_entry("/user/custom"))
    );
}

#[test]
fn tool_guidance_preserves_other_tools_and_custom_legacy() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = make_adapter(dir.path());
    adapter.write_managed_instructions("USER_KEEP").unwrap();
    adapter
        .write_tool_instructions("markitdown", "document conversion")
        .unwrap();
    adapter
        .write_tool_instructions("rtk", "token compression")
        .unwrap();
    adapter
        .write_tool_instructions("markitdown", "document conversion")
        .unwrap();
    let body = adapter.read_managed_instructions().unwrap();
    assert!(body.contains("USER_KEEP"));
    assert_eq!(body.matches("BEGIN KEDVIO TOOL markitdown").count(), 1);
    assert!(body.contains("token compression"));
    adapter
        .remove_tool_instructions("markitdown", "document conversion")
        .unwrap();
    let body = adapter.read_managed_instructions().unwrap();
    assert!(body.contains("USER_KEEP"));
    assert!(body.contains("token compression"));
    assert!(!body.contains("document conversion"));
}

#[test]
fn tool_guidance_migrates_exact_legacy_but_preserves_modified_named_section() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = make_adapter(dir.path());
    adapter
        .write_managed_instructions("document conversion")
        .unwrap();
    adapter
        .write_tool_instructions("markitdown", "document conversion")
        .unwrap();
    let body = adapter.read_managed_instructions().unwrap();
    assert_eq!(body.matches("document conversion").count(), 1);
    adapter
        .write_managed_instructions(&body.replace("document conversion", "custom conversion"))
        .unwrap();
    assert!(
        adapter
            .write_tool_instructions("markitdown", "document conversion")
            .is_err()
    );
    assert!(
        adapter
            .remove_tool_instructions("markitdown", "document conversion")
            .is_err()
    );
    assert!(
        adapter
            .read_managed_instructions()
            .unwrap()
            .contains("custom conversion")
    );
}

#[test]
fn tool_guidance_uses_backup_and_preserves_unrelated_opencode_text() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = kedvio::clients::OpenCodeAdapter::new(
        dir.path().to_path_buf(),
        dir.path().join("receipts"),
    );
    let path = dir.path().join(".config/opencode/AGENTS.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "# My instructions\n\nUSER_KEEP\n").unwrap();
    adapter
        .write_tool_instructions("markitdown", "document conversion")
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(path.with_extension("md.kedvio-backup")).unwrap(),
        "# My instructions\n\nUSER_KEEP\n"
    );
    adapter
        .write_tool_instructions("rtk", "token compression")
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    adapter
        .write_tool_instructions("markitdown", "document conversion")
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    adapter
        .remove_tool_instructions("rtk", "token compression")
        .unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("USER_KEEP"));
    assert!(text.contains("document conversion"));
    assert!(!text.contains("token compression"));
}

#[cfg(unix)]
#[test]
fn tool_guidance_goes_into_the_linked_file() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = make_adapter(dir.path());
    let target = dir.path().join("personal.md");
    let path = dir.path().join(".codex/AGENTS.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&target, "USER_KEEP").unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    adapter
        .write_tool_instructions("rtk", "compression")
        .unwrap();
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("USER_KEEP") && text.contains("compression"));
    adapter
        .remove_tool_instructions("rtk", "compression")
        .unwrap();
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "USER_KEEP");
    assert!(path.is_symlink());
}

#[test]
fn legacy_tool_removal_does_not_remove_equal_text_inside_another_named_tool() {
    let body = "<!-- BEGIN KEDVIO TOOL rtk -->\nshared guidance\n<!-- END KEDVIO TOOL rtk -->\n\nshared guidance";
    let updated = kedvio::clients::instructions::update_tool_instructions(
        body,
        "markitdown",
        "shared guidance",
        true,
    )
    .unwrap();
    assert_eq!(
        updated,
        "<!-- BEGIN KEDVIO TOOL rtk -->\nshared guidance\n<!-- END KEDVIO TOOL rtk -->"
    );
}

#[test]
fn matching_tool_text_inside_custom_legacy_body_is_preserved() {
    let custom = "USER_KEEP\n\nshared guidance\n\nUSER_SUFFIX";
    let updated = kedvio::clients::instructions::update_tool_instructions(
        custom,
        "rtk",
        "shared guidance",
        false,
    )
    .unwrap();
    assert!(updated.starts_with(custom));
    assert_eq!(updated.matches("shared guidance").count(), 2);
    let removed = kedvio::clients::instructions::update_tool_instructions(
        &updated,
        "rtk",
        "shared guidance",
        true,
    )
    .unwrap();
    assert_eq!(removed, custom);
}
