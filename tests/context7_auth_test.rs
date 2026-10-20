//! Managed Context7 credentials stay private and outside MCP arguments and receipts.
#![allow(clippy::unwrap_used)]
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::{Context7Integration, context7::auth};
use kedvio::runtime::NodeRuntime;

#[test]
fn key_is_private_and_configuration_contains_only_its_file_path() {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let key = format!("ctx7sk-{}", "synthetic".repeat(5));
    auth::store_key(&paths, &key).unwrap();
    let credential = auth::credential_path(&paths);
    assert_eq!(
        std::fs::read_to_string(&credential).unwrap(),
        format!("CONTEXT7_API_KEY={key}\n")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&credential).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::metadata(credential.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
    let integration = Context7Integration::new(paths.clone(), NodeRuntime::new(paths.clone()));
    let encoded = serde_json::to_string(&integration.mcp_entry()).unwrap();
    assert!(!encoded.contains(&key));
    assert!(integration.mcp_entry().args[0].starts_with("--env-file-if-exists="));
    assert!(std::fs::read_dir(&paths.receipts).unwrap().next().is_none());
    let original = std::fs::read(&credential).unwrap();
    for input in [
        "bad",
        "ctx7sk-valid\nNODE_OPTIONS=--inspect",
        "ctx7sk-with quotes\"",
        "ctx7sk-with#comment",
    ] {
        let error = auth::store_key(&paths, input).unwrap_err().to_string();
        assert!(!error.contains(input));
        assert_eq!(std::fs::read(&credential).unwrap(), original);
    }
}

#[cfg(unix)]
#[test]
fn symlink_credentials_are_rejected_without_touching_target() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let credential = auth::credential_path(&paths);
    std::fs::create_dir(credential.parent().unwrap()).unwrap();
    std::fs::set_permissions(
        credential.parent().unwrap(),
        std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let target = temp.path().join("do-not-touch");
    std::fs::write(&target, "original").unwrap();
    symlink(&target, &credential).unwrap();
    assert!(auth::store_key(&paths, &format!("ctx7sk-{}", "synthetic".repeat(5))).is_err());
    assert_eq!(std::fs::read_to_string(target).unwrap(), "original");
}
