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
            .contains("no previous version")
    );
}

#[test]
fn list_versions_and_current_version() {
    let temp = TempDir::new().unwrap();
    let paths = paths(&temp);

    #[cfg(unix)]
    {
        install_version(&paths, "context7", "4.0.5", false);
        install_version(&paths, "context7", "4.0.6", true);

        let versions = rollback::list_versions(&paths, "context7").unwrap();
        assert_eq!(versions, vec!["4.0.5", "4.0.6"]);

        let active = rollback::current_version(&paths, "context7").unwrap();
        assert_eq!(active.as_deref(), Some("4.0.6"));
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
