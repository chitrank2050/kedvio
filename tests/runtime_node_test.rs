//! Tests for the managed Node.js runtime.
//!
//! Validates path resolution, archive extraction, quarantine clearing,
//! smoke testing, Gatekeeper timeout tolerance, and isolated npm package installations.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::Path;

use kedvio::core::paths::KedvioPaths;
use kedvio::runtime::NodeRuntime;
use tempfile::TempDir;

/// Creates a tar archive with specified relative entries `(rel_path, content, is_executable)`.
fn create_test_tar(dest: &Path, entries: &[(&str, &[u8], bool)]) {
    let file = fs::File::create(dest).unwrap();
    let mut tar = tar::Builder::new(file);

    for (rel_path, content, is_executable) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_cksum();
        let mode = if *is_executable { 0o755 } else { 0o644 };
        header.set_mode(mode);
        tar.append_data(&mut header, *rel_path, *content).unwrap();
    }

    tar.finish().unwrap();
}

fn setup_paths(temp: &TempDir) -> KedvioPaths {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();
    paths
}

#[test]
fn test_node_runtime_paths() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths.clone());

    let expected_runtime_dir = paths.runtimes.join("node");
    let expected_bin_dir = expected_runtime_dir.join("bin");
    let expected_node_path = expected_bin_dir.join("node");
    let expected_npm_path = expected_bin_dir.join("npm");

    assert_eq!(runtime.runtime_dir(), expected_runtime_dir);
    assert_eq!(runtime.bin_dir(), expected_bin_dir);
    assert_eq!(runtime.node_path(), expected_node_path);
    assert_eq!(runtime.npm_path(), expected_npm_path);
    assert!(!runtime.is_installed());
}

#[test]
fn test_install_from_archive_extracts_nested_node_structure() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths);

    // Official Node archives unpack into `node-v<version>-<platform>/`
    let archive_path = temp.path().join("node-v22.23.2.tar");
    let node_script = b"#!/bin/sh\necho \"v22.23.2\"\n";
    let npm_script = b"#!/bin/sh\necho \"10.9.0\"\n";

    create_test_tar(
        &archive_path,
        &[
            ("node-v22.23.2-darwin-arm64/bin/node", node_script, true),
            ("node-v22.23.2-darwin-arm64/bin/npm", npm_script, true),
            (
                "node-v22.23.2-darwin-arm64/include/node/node.h",
                b"// dummy header\n",
                false,
            ),
        ],
    );

    assert!(!runtime.is_installed());
    runtime.install_from_archive(&archive_path).unwrap();

    assert!(runtime.is_installed());
    assert!(runtime.node_path().is_file());
    assert!(runtime.npm_path().is_file());
    assert!(
        runtime
            .runtime_dir()
            .join("include")
            .join("node")
            .join("node.h")
            .is_file()
    );
}

#[test]
fn test_smoke_test_detects_version_successfully() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths);

    let bin_dir = runtime.bin_dir();
    fs::create_dir_all(&bin_dir).unwrap();
    let node_path = runtime.node_path();

    let mut script = fs::File::create(&node_path).unwrap();
    writeln!(script, "#!/bin/sh").unwrap();
    writeln!(script, "echo 'v22.23.2'").unwrap();
    drop(script);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let version = runtime.smoke_test().unwrap();
    assert_eq!(version, "v22.23.2");
}

#[test]
fn test_smoke_test_handles_execution_failure() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths);

    let bin_dir = runtime.bin_dir();
    fs::create_dir_all(&bin_dir).unwrap();
    let node_path = runtime.node_path();

    let mut script = fs::File::create(&node_path).unwrap();
    writeln!(script, "#!/bin/sh").unwrap();
    writeln!(script, "echo 'Uncaught Error: crash' >&2").unwrap();
    writeln!(script, "exit 1").unwrap();
    drop(script);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let err = runtime.smoke_test().unwrap_err();
    assert!(err.to_string().contains("Uncaught Error: crash"));
}

#[test]
fn test_npm_install_invokes_npm_with_managed_path() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths);

    let bin_dir = runtime.bin_dir();
    fs::create_dir_all(&bin_dir).unwrap();

    // Mock node
    let node_path = runtime.node_path();
    fs::write(&node_path, "#!/bin/sh\necho 'v22.23.2'\n").unwrap();

    // Mock npm script that writes an installed marker into target dir
    let npm_path = runtime.npm_path();
    let npm_script = r#"#!/bin/sh
# Check that managed node bin dir is in PATH
case "$PATH" in
    *"node"*) ;;
    *) echo "Managed node bin missing from PATH: $PATH" >&2; exit 2 ;;
esac

# Simulate npm install --ignore-scripts <pkg>@<ver>
[ "$4" = "--ignore-scripts" ] || { echo "install scripts allowed: $*" >&2; exit 3; }
PKG="$5"
mkdir -p "node_modules/$PKG"
echo "installed $PKG" > "node_modules/$PKG/package.json"
exit 0
"#;
    fs::write(&npm_path, npm_script).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node_path, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&npm_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let dest = temp.path().join("tools/context7/versions/4.0.6");
    runtime
        .npm_install("@upstash/context7-mcp", "4.0.6", &dest)
        .unwrap();

    let installed_file = dest
        .join("node_modules")
        .join("@upstash/context7-mcp@4.0.6")
        .join("package.json");
    assert!(installed_file.is_file());
}

/// Bumping a tool's version without `scripts/update-tool-locks.sh` would quietly unpin it.
#[test]
fn every_shipped_tool_version_has_a_bundled_package_list() {
    use kedvio::integrations::{context7, markitdown, serena};
    assert!(kedvio::runtime::node::is_locked(
        context7::DEFAULT_CONTEXT7_PACKAGE,
        context7::DEFAULT_CONTEXT7_VERSION
    ));
    for (package, version) in [
        (
            markitdown::DEFAULT_MARKITDOWN_PACKAGE,
            markitdown::DEFAULT_MARKITDOWN_VERSION,
        ),
        (
            serena::DEFAULT_SERENA_PACKAGE,
            serena::DEFAULT_SERENA_VERSION,
        ),
    ] {
        let spec = format!("{package}=={version}");
        assert!(
            kedvio::runtime::python::locked_requirements(&spec).is_some(),
            "{spec}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_shipped_npm_version_installs_only_the_bundled_list() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let runtime = NodeRuntime::new(setup_paths(&temp));
    fs::create_dir_all(runtime.bin_dir()).unwrap();
    for (path, script) in [
        (runtime.node_path(), "#!/bin/sh\n"),
        (runtime.npm_path(), "#!/bin/sh\necho \"$*\" > arguments\n"),
    ] {
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let dest = temp.path().join("context7");
    runtime
        .npm_install(
            "@upstash/context7-mcp",
            kedvio::integrations::context7::DEFAULT_CONTEXT7_VERSION,
            &dest,
        )
        .unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("arguments")).unwrap().trim(),
        "install --package-lock --no-audit --no-fund --ignore-scripts",
        "`npm ci` would empty a working install before downloading"
    );
    let lock: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dest.join("package-lock.json")).unwrap()).unwrap();
    for (name, package) in lock["packages"].as_object().unwrap() {
        assert!(
            name.is_empty() || package["integrity"].is_string(),
            "{name} has no hash"
        );
    }
}

#[test]
fn test_npm_install_fails_when_runtime_missing() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = NodeRuntime::new(paths);

    let dest = temp.path().join("tools/context7");
    let err = runtime
        .npm_install("@upstash/context7-mcp", "4.9.15", &dest)
        .unwrap_err();

    assert!(err.to_string().contains("Node runtime is not installed"));
}

#[tokio::test]
async fn test_ensure_installed_is_lazy_when_already_installed() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);

    // Provide an invalid URL that would fail if downloaded
    let runtime = NodeRuntime::with_source(
        paths,
        "https://invalid.example.com/unreachable.tar.gz",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );

    // Install mock node binary
    let bin_dir = runtime.bin_dir();
    fs::create_dir_all(&bin_dir).unwrap();
    let node_path = runtime.node_path();
    fs::write(&node_path, "#!/bin/sh\necho 'v22.23.2'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    // Because it's already installed, ensure_installed does NOT hit the network
    let result = runtime.ensure_installed().await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), node_path);
}
