//! Tests for the shell profile manager.
//!
//! Validates reading, creating, appending to, and removing fenced managed
//! blocks in shell profiles (~/.zprofile, ~/.zshrc) while ensuring user
//! customizations are strictly preserved and error tolerance works correctly.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use kedvio::clients::shell::{MANAGED_BLOCK_BEGIN, MANAGED_BLOCK_END, ShellManager};
use tempfile::TempDir;

fn setup_test_manager(temp: &TempDir) -> (ShellManager, PathBuf, PathBuf) {
    let zprofile = temp.path().join(".zprofile");
    let zshrc = temp.path().join(".zshrc");
    let manager = ShellManager::with_targets(vec![zprofile.clone(), zshrc.clone()]);
    (manager, zprofile, zshrc)
}

#[test]
fn test_creates_new_profiles_with_managed_block() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, zshrc) = setup_test_manager(&temp);

    let tool_bin = Path::new("/custom/tools/markitdown/bin");
    manager.ensure_path_block(tool_bin).unwrap();

    for target in [&zprofile, &zshrc] {
        assert!(target.exists());
        let content = fs::read_to_string(target).unwrap();
        assert!(content.contains(MANAGED_BLOCK_BEGIN));
        assert!(content.contains(MANAGED_BLOCK_END));
        assert!(content.contains("export PATH=\"/custom/tools/markitdown/bin:$PATH\""));
    }
}

#[test]
fn test_preserves_existing_user_content() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    let user_content = "# My personal shell config\nalias ll='ls -la'\nexport EDITOR=nvim\n";
    fs::write(&zprofile, user_content).unwrap();

    let tool_bin = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    manager.ensure_path_block(tool_bin).unwrap();

    let result = fs::read_to_string(&zprofile).unwrap();
    assert!(result.starts_with(user_content));
    assert!(result.contains(MANAGED_BLOCK_BEGIN));
    assert!(result.contains("export PATH=\"/opt/kedvio/tools/markitdown/current/bin:$PATH\""));
    assert!(result.contains(MANAGED_BLOCK_END));
}

#[test]
fn test_ensure_path_block_is_idempotent() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    let tool_bin = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    manager.ensure_path_block(tool_bin).unwrap();
    let first = fs::read_to_string(&zprofile).unwrap();

    manager.ensure_path_block(tool_bin).unwrap();
    let second = fs::read_to_string(&zprofile).unwrap();

    assert_eq!(first, second);
    // Count occurrences of markers
    assert_eq!(second.matches(MANAGED_BLOCK_BEGIN).count(), 1);
    assert_eq!(second.matches(MANAGED_BLOCK_END).count(), 1);
    assert_eq!(second.matches("markitdown").count(), 1);
}

#[test]
fn test_multiple_tools_in_same_managed_block() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    let tool1 = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    let tool2 = Path::new("/opt/kedvio/tools/serena/current/bin");

    manager.ensure_path_block(tool1).unwrap();
    manager.ensure_path_block(tool2).unwrap();

    let content = fs::read_to_string(&zprofile).unwrap();
    assert_eq!(content.matches(MANAGED_BLOCK_BEGIN).count(), 1);
    assert_eq!(content.matches(MANAGED_BLOCK_END).count(), 1);
    assert!(content.contains("markitdown/current/bin"));
    assert!(content.contains("serena/current/bin"));
}

#[test]
fn test_remove_path_block_removes_single_entry() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    let tool1 = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    let tool2 = Path::new("/opt/kedvio/tools/serena/current/bin");

    manager.ensure_path_block(tool1).unwrap();
    manager.ensure_path_block(tool2).unwrap();

    manager.remove_path_block(tool1).unwrap();

    let content = fs::read_to_string(&zprofile).unwrap();
    assert_eq!(content.matches(MANAGED_BLOCK_BEGIN).count(), 1);
    assert_eq!(content.matches(MANAGED_BLOCK_END).count(), 1);
    assert!(!content.contains("markitdown"));
    assert!(content.contains("serena/current/bin"));
}

#[test]
fn test_remove_path_block_cleans_markers_when_all_entries_removed() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    let header = "# User setup\nexport FOO=bar\n";
    let footer = "\nalias g=git\n";
    fs::write(&zprofile, format!("{header}{footer}")).unwrap();

    let tool = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    manager.ensure_path_block(tool).unwrap();

    let modified = fs::read_to_string(&zprofile).unwrap();
    assert!(modified.contains(MANAGED_BLOCK_BEGIN));

    manager.remove_path_block(tool).unwrap();

    let restored = fs::read_to_string(&zprofile).unwrap();
    assert!(!restored.contains(MANAGED_BLOCK_BEGIN));
    assert!(!restored.contains(MANAGED_BLOCK_END));
    assert!(!restored.contains("markitdown"));
    assert!(restored.contains("export FOO=bar"));
    assert!(restored.contains("alias g=git"));
}

#[test]
fn test_remove_path_block_noop_when_file_not_found() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, zshrc) = setup_test_manager(&temp);

    let tool = Path::new("/opt/kedvio/tools/markitdown/current/bin");
    // Should succeed without error
    manager.remove_path_block(tool).unwrap();
    assert!(!zprofile.exists());
    assert!(!zshrc.exists());
}

#[test]
fn test_skips_non_utf8_profile_gracefully() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    // Write invalid UTF-8 byte sequence
    let invalid_bytes: [u8; 4] = [0xFF, 0xFE, 0xFD, 0xFC];
    fs::write(&zprofile, invalid_bytes).unwrap();

    let tool = Path::new("/opt/kedvio/tools/markitdown/bin");
    // Must succeed (skip and log warning, never crash or fail)
    manager.ensure_path_block(tool).unwrap();

    let raw_after = fs::read(&zprofile).unwrap();
    assert_eq!(raw_after, invalid_bytes);
}

#[test]
fn test_tolerates_readonly_profile() {
    let temp = TempDir::new().unwrap();
    let (manager, zprofile, _) = setup_test_manager(&temp);

    fs::write(&zprofile, "# Read only profile\n").unwrap();
    let mut perms = fs::metadata(&zprofile).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&zprofile, perms.clone()).unwrap();

    let tool = Path::new("/opt/kedvio/tools/markitdown/bin");
    // Must succeed by logging warning and tolerating read-only
    let result = manager.ensure_path_block(tool);
    assert!(result.is_ok());

    // Restore permissions so TempDir cleanup works
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    fs::set_permissions(&zprofile, perms).unwrap();
}

#[test]
fn test_from_home_targets_zshenv_zprofile_and_zshrc() {
    let temp = TempDir::new().unwrap();
    let manager = ShellManager::from_home(temp.path());
    let targets = manager.targets();

    assert_eq!(targets.len(), 3);
    assert_eq!(targets[0], temp.path().join(".zshenv"));
    assert_eq!(targets[1], temp.path().join(".zprofile"));
    assert_eq!(targets[2], temp.path().join(".zshrc"));
}
