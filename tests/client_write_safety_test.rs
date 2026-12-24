//! Tests that writes to a user's client and shell files never lose their contents.
//!
//! Files that cannot be read must be left alone, replacements must be complete before they take
//! the original's place, and symbolic links and permissions must survive.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use tempfile::TempDir;

/// Every adapter with an instructions file, with that file's path.
fn adapters(home: &Path) -> Vec<(Box<dyn ClientAdapter>, PathBuf)> {
    let receipts = home.join("receipts");
    vec![
        (
            Box::new(ClaudeCodeAdapter::new(home.into(), receipts.clone())),
            home.join(".claude/CLAUDE.md"),
        ),
        (
            Box::new(CodexAdapter::new(home.into(), receipts.clone())),
            home.join(".codex/AGENTS.md"),
        ),
        (
            Box::new(OpenCodeAdapter::new(home.into(), receipts)),
            home.join(".config/opencode/AGENTS.md"),
        ),
    ]
}

fn seed(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Gives `path` a second name. Writing in place changes both; replacing it leaves this one alone.
fn second_name(path: &Path) -> PathBuf {
    let other = path.with_extension("second-name");
    fs::hard_link(path, &other).unwrap();
    other
}

#[test]
fn unreadable_instructions_are_left_alone() {
    let temp = TempDir::new().unwrap();
    let original = b"# My rules\ncaf\xe9 notes\n";
    for (adapter, path) in adapters(temp.path()) {
        seed(&path, original);

        assert!(
            adapter.write_managed_instructions("Kedvio rules").is_err(),
            "{}",
            adapter.id()
        );
        assert!(adapter.write_tool_instructions("rtk", "Use rtk.").is_err());
        assert!(adapter.remove_managed_instructions().is_err());
        assert_eq!(fs::read(&path).unwrap(), original, "{}", adapter.id());
    }
}

#[test]
fn instructions_are_replaced_whole() {
    let temp = TempDir::new().unwrap();
    for (adapter, path) in adapters(temp.path()) {
        seed(&path, b"# My rules\n");
        let before = second_name(&path);
        adapter.write_managed_instructions("Kedvio rules").unwrap();
        assert_eq!(fs::read(&before).unwrap(), b"# My rules\n");

        fs::remove_file(&before).unwrap();
        let written = fs::read(&path).unwrap();
        let before = second_name(&path);
        adapter.remove_managed_instructions().unwrap();
        assert_eq!(fs::read(&before).unwrap(), written, "{}", adapter.id());
        assert!(fs::read_to_string(&path).unwrap().contains("# My rules"));
    }
}

#[test]
fn linked_instructions_keep_their_link_and_permissions() {
    let temp = TempDir::new().unwrap();
    for (adapter, path) in adapters(temp.path()) {
        // One file with the user's own text, one that holds only Kedvio's block.
        for original in ["# My rules\n", ""] {
            let target = temp.path().join("dotfiles").join(adapter.id());
            seed(&target, original.as_bytes());
            fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let _ = fs::remove_file(&path);
            symlink(&target, &path).unwrap();

            adapter.write_managed_instructions("Kedvio rules").unwrap();
            assert!(path.is_symlink());
            assert!(
                fs::read_to_string(&target)
                    .unwrap()
                    .contains("Kedvio rules")
            );
            assert_eq!(mode(&target), 0o640);

            adapter.remove_managed_instructions().unwrap();
            assert!(path.is_symlink(), "{} {original:?}", adapter.id());
            assert_eq!(fs::read_to_string(&target).unwrap(), original);
            assert_eq!(mode(&target), 0o640);
        }
    }
}

#[test]
fn claude_receipts_are_replaced_whole() {
    let temp = TempDir::new().unwrap();
    let adapter = ClaudeCodeAdapter::new(temp.path().into(), temp.path().join("receipts"));
    let entry = |command: &str| McpEntry {
        command: command.into(),
        args: vec![],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    };
    adapter.write_mcp_entry("srv", &entry("/bin/one")).unwrap();
    let receipt = temp.path().join("receipts/claude_code_srv.json");
    let first = fs::read(&receipt).unwrap();
    let before = second_name(&receipt);

    adapter.write_mcp_entry("srv", &entry("/bin/two")).unwrap();

    assert_eq!(fs::read(&before).unwrap(), first);
    assert_eq!(adapter.load_receipt("srv"), Some(entry("/bin/two")));
}

#[test]
fn removing_a_path_entry_replaces_the_profile_whole() {
    let temp = TempDir::new().unwrap();
    let profile = temp.path().join(".zshrc");
    let manager = ShellManager::with_targets(vec![profile.clone()]);
    let tool = Path::new("/opt/kedvio/tools/rtk/current/bin");
    fs::write(&profile, "alias g=git\n").unwrap();
    manager.ensure_path_block(tool).unwrap();
    let with_block = fs::read(&profile).unwrap();
    let before = second_name(&profile);

    manager.remove_path_block(tool).unwrap();

    assert_eq!(fs::read(&before).unwrap(), with_block);
    assert_eq!(fs::read_to_string(&profile).unwrap(), "alias g=git\n");
}

#[test]
fn removing_a_path_entry_keeps_the_profile_link_and_permissions() {
    let temp = TempDir::new().unwrap();
    let target = temp.path().join("dotfiles-zshrc");
    let tool = Path::new("/opt/kedvio/tools/rtk/current/bin");
    fs::write(&target, "alias g=git\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    ShellManager::with_targets(vec![target.clone()])
        .ensure_path_block(tool)
        .unwrap();
    let link = temp.path().join(".zshrc");
    symlink(&target, &link).unwrap();

    ShellManager::with_targets(vec![link.clone()])
        .remove_path_block(tool)
        .unwrap();

    assert!(link.is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "alias g=git\n");
    assert_eq!(mode(&target), 0o640);
}
