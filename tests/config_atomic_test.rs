//! Config replacement keeps complete old files and preserves user filesystem metadata.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[cfg(unix)]
#[test]
fn replacement_preserves_permissions_and_old_open_file() {
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, "old content").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut old_file = std::fs::File::open(&path).unwrap();
    kedvio::config::json::write_json(&path, &serde_json::json!({"new": true}), 2, None).unwrap();
    let mut old_content = String::new();
    old_file.read_to_string(&mut old_content).unwrap();
    assert_eq!(old_content, "old content");
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        kedvio::config::json::read_json(&path).unwrap().unwrap().0,
        serde_json::json!({"new": true})
    );
}

#[cfg(unix)]
#[test]
fn replacement_follows_config_symlink_and_cleans_up_failed_write() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("actual.toml");
    let link = dir.path().join("config.toml");
    std::fs::write(&target, "old = true\n").unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    kedvio::config::atomic_write(&link, b"new = true\n").unwrap();
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "new = true\n");
    let directory = dir.path().join("directory");
    std::fs::create_dir(&directory).unwrap();
    assert!(kedvio::config::atomic_write(&directory, b"cannot replace directory").is_err());
    assert!(directory.is_dir());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
}
