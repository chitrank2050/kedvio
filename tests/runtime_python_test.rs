//! Tests for the managed Python runtime.
//!
//! Validates path resolution, archive extraction, quarantine clearing,
//! smoke testing, Gatekeeper timeout tolerance, and isolated virtual environment creation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::Path;

use kedvio::core::paths::KedvioPaths;
use kedvio::runtime::PythonRuntime;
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
fn test_python_runtime_paths() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths.clone());

    let expected_runtime_dir = paths.runtimes.join("python");
    let expected_python_path = expected_runtime_dir.join("bin").join("python3");
    let expected_pip_path = expected_runtime_dir.join("bin").join("pip3");

    assert_eq!(runtime.runtime_dir(), expected_runtime_dir);
    assert_eq!(runtime.python_path(), expected_python_path);
    assert_eq!(runtime.pip_path(), expected_pip_path);
    assert!(!runtime.is_installed());
}

#[test]
fn test_install_from_archive_extracts_nested_python_structure() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths);

    // Create a mock standalone Python archive where contents are inside `python/`
    let archive_path = temp.path().join("cpython-3.12.tar");
    let python_script = b"#!/bin/sh\necho \"Python 3.12.14\"\n";
    let pip_script = b"#!/bin/sh\necho \"pip 24.0\"\n";

    create_test_tar(
        &archive_path,
        &[
            ("python/bin/python3", python_script, true),
            ("python/bin/pip3", pip_script, true),
            ("python/lib/os.py", b"# dummy os module\n", false),
        ],
    );

    assert!(!runtime.is_installed());
    runtime.install_from_archive(&archive_path).unwrap();

    assert!(runtime.is_installed());
    assert!(runtime.python_path().is_file());
    assert!(runtime.pip_path().is_file());
    assert!(runtime.runtime_dir().join("lib").join("os.py").is_file());
}

#[test]
fn test_smoke_test_detects_version_successfully() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths);

    // Create an executable mock python script
    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let python_path = runtime.python_path();

    let mut script = fs::File::create(&python_path).unwrap();
    writeln!(script, "#!/bin/sh").unwrap();
    writeln!(script, "echo 'Python 3.12.14'").unwrap();
    drop(script);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let version = runtime.smoke_test().unwrap();
    assert_eq!(version, "Python 3.12.14");
}

#[test]
fn test_smoke_test_handles_execution_failure() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths);

    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let python_path = runtime.python_path();

    let mut script = fs::File::create(&python_path).unwrap();
    writeln!(script, "#!/bin/sh").unwrap();
    writeln!(script, "echo 'Fatal error: abort' >&2").unwrap();
    writeln!(script, "exit 1").unwrap();
    drop(script);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let err = runtime.smoke_test().unwrap_err();
    assert!(err.to_string().contains("Fatal error: abort"));
}

#[test]
fn test_create_venv_invokes_python_venv_module() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths.clone());

    // Create a mock python interpreter that creates a mock venv when called with `-I -m venv`
    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let python_path = runtime.python_path();

    let script_content = r#"#!/bin/sh
# Without -I, a venv.py in the current folder would run instead.
if [ "$1" = "-I" ] && [ "$2" = "-m" ] && [ "$3" = "venv" ]; then
    TARGET="$4"
    mkdir -p "$TARGET/bin"
    cat << 'EOF' > "$TARGET/bin/python3"
#!/bin/sh
echo "Python 3.12.14"
EOF
    chmod +x "$TARGET/bin/python3"
    exit 0
fi
echo "Python 3.12.14"
"#;

    fs::write(&python_path, script_content).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let expected = paths
        .tools
        .join("markitdown")
        .join("versions")
        .join("0.1.10")
        .join("venv");

    let venv_dir = runtime.create_venv_at(&expected).unwrap();
    assert_eq!(venv_dir, expected);
    assert!(venv_dir.join("bin").join("python3").is_file());

    // Second call is idempotent and succeeds without rewriting
    let venv_second = runtime.create_venv_at(&expected).unwrap();
    assert_eq!(venv_second, expected);
}

#[test]
fn test_create_venv_fails_when_runtime_missing() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);
    let runtime = PythonRuntime::new(paths);

    let err = runtime
        .create_venv_at(&temp.path().join("venv"))
        .unwrap_err();
    assert!(err.to_string().contains("Python runtime is not installed"));
}

#[tokio::test]
async fn test_ensure_installed_is_lazy_when_already_installed() {
    let temp = TempDir::new().unwrap();
    let paths = setup_paths(&temp);

    // Provide an invalid URL that would fail if downloaded
    let runtime = PythonRuntime::with_source(
        paths,
        "https://invalid.example.com/unreachable.tar.gz",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );

    // Install mock python binary
    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let python_path = runtime.python_path();
    fs::write(&python_path, "#!/bin/sh\necho 'Python 3.12.14'\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    // Because it's already installed, ensure_installed does NOT hit the network
    let result = runtime.ensure_installed().await;
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), python_path);
}

/// A source package runs its own build script during installation.
#[cfg(unix)]
#[test]
fn test_pip_install_takes_built_packages_only() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let runtime = PythonRuntime::new(setup_paths(&temp));
    let venv = temp.path().join("venv");
    fs::create_dir_all(venv.join("bin")).unwrap();
    let python = venv.join("bin/python3");
    let log = temp.path().join("arguments");
    fs::write(
        &python,
        format!("#!/bin/sh\necho \"$*\" >> '{}'\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();

    runtime
        .pip_install_in_venv(&venv, "serena-agent", "1.0.0")
        .unwrap();
    let pip = "-m pip install --no-cache-dir --only-binary :all: --no-binary proxy_tools";
    assert_eq!(
        fs::read_to_string(&log).unwrap().trim(),
        format!("{pip} serena-agent==1.0.0")
    );

    // A shipped version installs only the bundled files, checked by hash.
    fs::remove_file(&log).unwrap();
    let shipped = kedvio::integrations::serena::DEFAULT_SERENA_VERSION;
    runtime
        .pip_install_in_venv(&venv, "serena-agent", shipped)
        .unwrap();
    let locked = format!("{pip} --require-hashes --no-build-isolation -r");
    assert_eq!(
        fs::read_to_string(&log).unwrap().trim(),
        format!("{locked} kedvio-build.txt\n{locked} kedvio-lock.txt")
    );
}
