//! Tests that writes to a user's client and shell files never lose their contents.
//!
//! Files that cannot be read must be left alone, replacements must be complete before they take
//! the original's place, and symbolic links and permissions must survive.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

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
fn instructions_without_a_kedvio_block_are_not_touched() {
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for original in ["# My rules\n\n\n\nkeep   \n", "\n \n\n", ""] {
        for linked in [false, true] {
            let temp = TempDir::new().unwrap();
            for (adapter, path) in adapters(temp.path()) {
                let case = format!("{} {original:?} linked: {linked}", adapter.id());
                let file = if linked {
                    temp.path().join("dotfiles").join(adapter.id())
                } else {
                    path.clone()
                };
                seed(&file, original.as_bytes());
                if linked {
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    symlink(&file, &path).unwrap();
                }
                let opened = fs::File::options().write(true).open(&file).unwrap();
                opened.set_modified(long_ago).unwrap();
                let inode = fs::metadata(&file).unwrap().ino();

                adapter.remove_managed_instructions().unwrap();
                // Codex and OpenCode refuse to edit a linked file here; it must stay as it was.
                let _ = adapter.remove_tool_instructions("markitdown", "Convert documents.");

                assert_eq!(path.is_symlink(), linked, "{case}");
                assert_eq!(fs::read_to_string(&path).unwrap(), original, "{case}");
                let after = fs::metadata(&file).unwrap();
                assert_eq!(after.modified().unwrap(), long_ago, "{case}");
                assert_eq!(after.ino(), inode, "{case}");
            }
        }
    }
}

#[test]
fn a_file_with_only_a_kedvio_block_is_removed_with_it() {
    let temp = TempDir::new().unwrap();
    for (adapter, path) in adapters(temp.path()) {
        adapter.write_managed_instructions("Kedvio rules").unwrap();
        assert!(path.is_file());
        adapter.remove_managed_instructions().unwrap();
        assert!(!path.exists(), "{}", adapter.id());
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

/// Another program saving its settings while Kedvio changes them loses nothing.
#[test]
fn settings_saved_by_the_client_during_a_change_are_kept() {
    let home = TempDir::new().unwrap();
    let path = home.path().join(".claude.json");
    // Large enough that a save often lands between Kedvio's read and its write.
    let filler = "x".repeat(200_000);
    seed(
        &path,
        format!(r#"{{"filler":"{filler}","count":0}}"#).as_bytes(),
    );
    // Kedvio puts a save it replaced straight back, so an older count may show for a moment. A
    // save that doesn't come back is lost.
    let settings_with = |path: &Path, saved: u64| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(settings) =
                serde_json::from_slice::<serde_json::Value>(&fs::read(path).unwrap())
                && settings["count"].as_u64().unwrap() >= saved
            {
                return settings;
            }
            assert!(std::time::Instant::now() < deadline, "a save was lost");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let saver = std::thread::spawn({
        let (path, stop) = (path.clone(), stop.clone());
        move || {
            let mut saved = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let mut settings = settings_with(&path, saved);
                saved += 1;
                settings["count"] = saved.into();
                let new = path.with_extension("client");
                fs::write(&new, settings.to_string()).unwrap();
                fs::rename(&new, &path).unwrap();
                std::thread::sleep(Duration::from_millis(3));
            }
            saved
        }
    });
    let adapter = ClaudeCodeAdapter::new(home.path().into(), home.path().join("receipts"));
    for number in 0..40 {
        // A change that keeps meeting saves may give up, but it never overwrites one.
        let _ = adapter.write_mcp_entry(&format!("server-{number}"), &entry("kedvio"));
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let saved = saver.join().expect("a save was lost");
    settings_with(&path, saved);
}

#[test]
fn settings_of_an_unexpected_shape_are_left_alone() {
    let home = TempDir::new().unwrap();
    let path = home.path().join(".claude.json");
    let adapter = ClaudeCodeAdapter::new(home.path().into(), home.path().join("receipts"));
    for content in ["[1]", r#"{"mcpServers":["mine"],"kept":1}"#] {
        seed(&path, content.as_bytes());
        assert!(adapter.write_mcp_entry("rtk", &entry("rtk")).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
    }
}

fn entry(command: &str) -> McpEntry {
    McpEntry {
        command: command.into(),
        args: vec!["serve".into()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    }
}
