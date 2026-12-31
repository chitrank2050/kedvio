//! Tests for local version discovery, rollback, and self-update release parsing.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;

use kedvio::commands::rollback;
use kedvio::core::paths::KedvioPaths;
use tempfile::TempDir;

fn paths(temp: &TempDir) -> KedvioPaths {
    let p = KedvioPaths::from_root(temp.path().join("kedvio"));
    p.ensure_dirs().unwrap();
    p
}

#[cfg(unix)]
fn install_version(paths: &KedvioPaths, tool: &str, version: &str, current: bool) {
    let version_dir = paths.tools.join(tool).join("versions").join(version);
    fs::create_dir_all(&version_dir).unwrap();
    fs::write(version_dir.join("marker"), version).unwrap();

    if current {
        let link = paths.tools.join(tool).join("current");
        if link.exists() || fs::symlink_metadata(&link).is_ok() {
            fs::remove_file(&link).unwrap();
        }
        std::os::unix::fs::symlink(&version_dir, link).unwrap();
    }
}

#[test]
#[cfg(unix)]
fn rollback_swaps_current_to_the_retained_version() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    install_version(&paths, "serena", "1.7.0", false);
    install_version(&paths, "serena", "1.8.0", true);

    let restored = rollback::rollback_tool(&paths, "serena").unwrap();

    assert_eq!(restored, "1.7.0");
    assert_eq!(
        fs::read_link(paths.tools.join("serena/current"))
            .unwrap()
            .file_name()
            .and_then(|name| name.to_str()),
        Some("1.7.0")
    );
}

#[test]
#[cfg(unix)]
fn rollback_can_restore_the_newer_version_after_a_second_swap() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    install_version(&paths, "serena", "1.7.0", false);
    install_version(&paths, "serena", "1.8.0", true);

    let restored1 = rollback::rollback_tool(&paths, "serena").unwrap();
    assert_eq!(restored1, "1.7.0");

    let restored2 = rollback::rollback_tool(&paths, "serena").unwrap();
    assert_eq!(restored2, "1.8.0");
    assert_eq!(
        fs::read_link(paths.tools.join("serena/current"))
            .unwrap()
            .file_name()
            .and_then(|name| name.to_str()),
        Some("1.8.0")
    );
}

#[test]
#[cfg(unix)]
fn rollback_fails_when_only_single_version_exists() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    install_version(&paths, "rtk", "0.2.2", true);

    let result = rollback::rollback_tool(&paths, "rtk");
    assert!(result.is_err());
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("at least two installed versions and found 1.")
    );
}

#[test]
fn list_versions_and_current_version() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);

    #[cfg(unix)]
    {
        install_version(&paths, "context7", "4.0.5", false);
        install_version(&paths, "context7", "4.9.15", true);

        let versions = rollback::list_versions(&paths, "context7").unwrap();
        assert_eq!(versions, vec!["4.0.5", "4.9.15"]);

        let active = rollback::current_version(&paths, "context7").unwrap();
        assert_eq!(active.as_deref(), Some("4.9.15"));
    }
}

#[test]
fn semver_version_comparison_logic() {
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
    let older = semver::Version::parse("0.0.1").unwrap();
    let newer = semver::Version::parse("99.0.0").unwrap();

    assert!(older < current);
    assert!(newer > current);
}

#[test]
#[cfg(unix)]
fn update_active_version_detects_rolled_back_state_despite_pinned_receipt() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);

    // Simulate tool was at 4.9.15 with receipt, but rolled back to 4.0.5
    install_version(&paths, "context7", "4.0.5", true);
    install_version(&paths, "context7", "4.9.15", false);

    let receipt = kedvio::state::receipt::Receipt {
        schema_version: kedvio::state::receipt::RECEIPT_SCHEMA_VERSION,
        tool: "context7".to_string(),
        version: "4.9.15".to_string(),
        checksum: String::new(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("context7")],
        clients: std::collections::BTreeMap::new(),
        extra: std::collections::BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    // The active version must correctly be 4.0.5 (not 4.9.15)
    let active = rollback::current_version(&paths, "context7").unwrap();
    assert_eq!(active.as_deref(), Some("4.0.5"));
    assert_ne!(active.as_deref(), Some("4.9.15"));
}

#[test]
fn update_inventory_filter_skips_uninstalled_tools() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);

    // Tool has never been installed (no current symlink)
    let current_link = paths.tools.join("serena").join("current");
    let is_installed = current_link.exists() || current_link.symlink_metadata().is_ok();
    assert!(
        !is_installed,
        "Uninstalled tool must not be detected as installed"
    );

    #[cfg(unix)]
    {
        install_version(&paths, "serena", "1.7.0", true);
        let is_installed = current_link.exists() || current_link.symlink_metadata().is_ok();
        assert!(is_installed, "Installed tool must be detected as installed");
    }
}

#[test]
#[cfg(unix)]
fn rollback_without_a_name_never_guesses_between_tools() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);
    install_version(&paths, "serena", "1.7.0", false);
    install_version(&paths, "serena", "1.8.0", true);
    let active = |tool: &str| {
        let link = fs::read_link(paths.tools.join(tool).join("current")).unwrap();
        link.file_name().unwrap().to_str().unwrap().to_string()
    };

    // One tool with another version can only mean that tool.
    rollback::run(&paths, None).unwrap();
    assert_eq!(active("serena"), "1.7.0");

    install_version(&paths, "context7", "4.0.6", false);
    install_version(&paths, "context7", "4.9.15", true);
    let error = rollback::run(&paths, None).unwrap_err().to_string();
    assert!(error.contains("context7, serena"), "{error}");
    assert_eq!(active("serena"), "1.7.0");
    assert_eq!(active("context7"), "4.9.15");
}
