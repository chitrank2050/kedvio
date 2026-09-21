//! Managed standalone Python runtime.
//!
//! Downloads, verifies, extracts, and manages a standalone CPython distribution
//! without touching or relying on any system-installed Python runtimes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use tracing::{info, warn};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::download;
use crate::platform;

/// Pinned standalone Python release download URL (CPython 3.12 for Apple Silicon).
pub const DEFAULT_PYTHON_URL: &str = "https://github.com/astral-sh/python-build-standalone/releases/download/20260901/cpython-3.12.14%2B20260901-aarch64-apple-darwin-install_only.tar.gz";

/// Expected SHA-256 checksum for the pinned standalone Python release.
pub const DEFAULT_PYTHON_SHA256: &str =
    "3ee3ee547cedfeb7c2b16b2b7156039f7b470bb8f857e226fd3d2eb11db83c76";

/// Default Python version string.
pub const DEFAULT_PYTHON_VERSION: &str = "3.12.14";

/// Smoke test execution timeout to accommodate macOS Gatekeeper scanning.
pub const SMOKE_TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Manages the standalone Python runtime installation and virtual environments.
#[derive(Debug, Clone)]
pub struct PythonRuntime {
    paths: KedvioPaths,
    url: String,
    sha256: String,
}

impl PythonRuntime {
    /// Creates a Python runtime manager with the default pinned standalone release.
    pub fn new(paths: KedvioPaths) -> Self {
        Self {
            paths,
            url: DEFAULT_PYTHON_URL.to_string(),
            sha256: DEFAULT_PYTHON_SHA256.to_string(),
        }
    }

    /// Creates a Python runtime manager with a custom download URL and checksum.
    ///
    /// Primarily useful for testing or internal mirrors.
    pub fn with_source(
        paths: KedvioPaths,
        url: impl Into<String>,
        sha256: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            url: url.into(),
            sha256: sha256.into(),
        }
    }

    /// Returns the directory where the managed Python runtime is located.
    ///
    /// Resolves to `runtimes/python/` under the kedvio root.
    pub fn runtime_dir(&self) -> PathBuf {
        self.paths.runtimes.join("python")
    }

    /// Returns the path to the Python interpreter executable.
    pub fn python_path(&self) -> PathBuf {
        self.runtime_dir().join("bin").join("python3")
    }

    /// Returns the path to the pip executable.
    pub fn pip_path(&self) -> PathBuf {
        self.runtime_dir().join("bin").join("pip3")
    }

    /// Returns true if the managed Python interpreter exists on disk.
    pub fn is_installed(&self) -> bool {
        self.python_path().is_file()
    }

    /// Ensures that the managed Python runtime is downloaded, extracted, and verified.
    ///
    /// This method is lazy: if the runtime is already installed, it performs a smoke
    /// test and returns immediately without downloading.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the download, verification, extraction, or smoke test fails.
    pub async fn ensure_installed(&self) -> Result<PathBuf, KedvioError> {
        if self.is_installed() {
            let ver = self.smoke_test_async().await?;
            info!(version = %ver, "Managed Python runtime already installed");
            return Ok(self.python_path());
        }

        info!(url = %self.url, "Downloading managed Python standalone distribution");
        let archive_path =
            download::download_and_verify(&self.url, &self.sha256, &self.paths).await?;

        self.install_from_archive(&archive_path)?;

        let ver = self.smoke_test_async().await?;
        info!(version = %ver, "Managed Python runtime installed successfully");

        Ok(self.python_path())
    }

    /// Extracts and installs the runtime from an archive file on disk.
    ///
    /// Clears macOS quarantine attributes and places the runtime under `runtimes/python/`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if extraction or filesystem operations fail.
    pub fn install_from_archive(&self, archive_path: &Path) -> Result<(), KedvioError> {
        let staging_dir = download::staging::create_staging_dir(&self.paths, "python_runtime")?;
        let extract_dest = staging_dir.join("extract");
        fs::create_dir_all(&extract_dest)?;

        download::extract_archive(archive_path, &extract_dest)?;

        // python-build-standalone archives typically contain a top-level `python/` directory.
        let nested_python = extract_dest.join("python");
        let source_dir = if nested_python.is_dir() {
            nested_python
        } else {
            extract_dest
        };

        let target_dir = self.runtime_dir();
        if target_dir.exists() {
            fs::remove_dir_all(&target_dir)?;
        }

        if let Some(parent) = target_dir.parent() {
            fs::create_dir_all(parent)?;
        }

        // Move the extracted directory into place
        if let Err(e) = fs::rename(&source_dir, &target_dir) {
            warn!(
                error = %e,
                "Atomic rename failed; attempting directory copy"
            );
            copy_dir_all(&source_dir, &target_dir)?;
        }

        // Clear quarantine recursively on the installed runtime
        platform::clear_quarantine(&target_dir).ok();

        // Clean up staging directory
        download::staging::remove_staging_dir(&staging_dir);

        Ok(())
    }

    /// Runs a smoke test (`python3 --version`) with a 30-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the executable cannot run, exits with non-zero status,
    /// or times out.
    pub async fn smoke_test_async(&self) -> Result<String, KedvioError> {
        let python = self.python_path();
        if !python.is_file() {
            return Err(KedvioError::Other(format!(
                "Python executable not found at {}",
                python.display()
            )));
        }

        let python_for_task = python.clone();
        let timeout_result = tokio::time::timeout(SMOKE_TEST_TIMEOUT, async move {
            tokio::task::spawn_blocking(move || {
                Command::new(&python_for_task).arg("--version").output()
            })
            .await
            .map_err(|e| KedvioError::Other(format!("Failed to spawn smoke test task: {e}")))?
            .map_err(KedvioError::Io)
        })
        .await;

        match timeout_result {
            Ok(Ok(output)) => {
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    return Err(KedvioError::Other(format!(
                        "Python smoke test failed: {stderr}"
                    )));
                }
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                Ok(version)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err(KedvioError::Other(
                "Python smoke test timed out after 30 seconds (macOS Gatekeeper scan?)".into(),
            )),
        }
    }

    /// Synchronous smoke test (`python3 --version`).
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the executable cannot run or exits with non-zero status.
    pub fn smoke_test(&self) -> Result<String, KedvioError> {
        let python = self.python_path();
        if !python.is_file() {
            return Err(KedvioError::Other(format!(
                "Python executable not found at {}",
                python.display()
            )));
        }

        let output = Command::new(&python).arg("--version").output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "Python smoke test failed: {stderr}"
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Creates an isolated virtual environment under `tools/<tool_name>/versions/<version>/venv/`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the virtual environment cannot be created.
    pub fn create_venv(&self, tool_name: &str, version: &str) -> Result<PathBuf, KedvioError> {
        let target_dir = self
            .paths
            .tools
            .join(tool_name)
            .join("versions")
            .join(version)
            .join("venv");

        self.create_venv_at(&target_dir)
    }

    /// Creates an isolated virtual environment at the specified directory path.
    ///
    /// If an existing valid venv exists at the destination, it is left intact (idempotent).
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the Python runtime is missing or `venv` creation fails.
    pub fn create_venv_at(&self, venv_dir: &Path) -> Result<PathBuf, KedvioError> {
        let python = self.python_path();
        if !python.is_file() {
            return Err(KedvioError::Other(format!(
                "Python runtime is not installed at {}; call ensure_installed first",
                python.display()
            )));
        }

        let venv_python = venv_dir.join("bin").join("python3");
        if venv_python.is_file() {
            // Check if existing venv is functional
            if let Ok(output) = Command::new(&venv_python).arg("--version").output() {
                if output.status.success() {
                    return Ok(venv_dir.to_path_buf());
                }
            }
        }

        if let Some(parent) = venv_dir.parent() {
            fs::create_dir_all(parent)?;
        }

        let output = Command::new(&python)
            .args(["-m", "venv", &venv_dir.to_string_lossy()])
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "Failed to create virtual environment at {}: {stderr}",
                venv_dir.display()
            )));
        }

        platform::clear_quarantine(venv_dir).ok();

        Ok(venv_dir.to_path_buf())
    }

    /// Installs a specific version of a pip package into a virtual environment.
    ///
    /// Executes `<venv>/bin/python3 -m pip install --no-cache-dir <package>==<version>` with
    /// environment configured for the virtual environment. Clears macOS quarantine on completion.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the virtual environment python is missing or `pip install` fails.
    pub fn pip_install_in_venv(
        &self,
        venv_dir: &Path,
        package: &str,
        version: &str,
    ) -> Result<(), KedvioError> {
        let venv_python = venv_dir.join("bin").join("python3");
        if !venv_python.is_file() {
            return Err(KedvioError::Other(format!(
                "Virtual environment python not found at {}",
                venv_python.display()
            )));
        }

        let pkg_spec = format!("{package}=={version}");
        let output = Command::new(&venv_python)
            .args(["-m", "pip", "install", "--no-cache-dir", &pkg_spec])
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "Failed to install {pkg_spec} into virtual environment at {}: {stderr}",
                venv_dir.display()
            )));
        }

        platform::clear_quarantine(venv_dir).ok();
        Ok(())
    }
}

/// Recursively copies directory `src` to `dst`.
fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), KedvioError> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest_child = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &dest_child)?;
        } else {
            fs::copy(entry.path(), &dest_child)?;
        }
    }
    Ok(())
}
