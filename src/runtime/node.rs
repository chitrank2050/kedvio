//! Managed standalone Node.js runtime.
//!
//! Downloads, verifies, extracts, and manages an official standalone Node.js LTS
//! distribution without touching or relying on any system-installed Node.js or npm.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use tracing::{info, warn};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::download;
use crate::platform;

/// Pinned official Node.js LTS release download URL for Apple Silicon (macOS arm64).
pub const DEFAULT_NODE_URL: &str =
    "https://nodejs.org/dist/v22.23.2/node-v22.23.2-darwin-arm64.tar.gz";

/// Expected SHA-256 checksum for the pinned official Node.js release.
pub const DEFAULT_NODE_SHA256: &str =
    "61130f394c1630d211dd50aecc4353d379480f36d3ac913cd85dbba1aed585c6";

/// Default Node.js version string.
pub const DEFAULT_NODE_VERSION: &str = "22.23.2";

/// Written by `scripts/update-tool-locks.sh`.
const LOCKED_PACKAGE: &str = include_str!("../../assets/locks/context7/package.json");
const PACKAGE_LOCK: &str = include_str!("../../assets/locks/context7/package-lock.json");

/// Whether the bundled npm lock is for exactly this package and version.
pub fn is_locked(package: &str, version: &str) -> bool {
    LOCKED_PACKAGE.contains(&format!("\"{package}\":\"{version}\""))
}

/// Smoke test execution timeout.
pub const SMOKE_TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Manages the standalone Node.js runtime installation and npm package installs.
#[derive(Debug, Clone)]
pub struct NodeRuntime {
    paths: KedvioPaths,
    url: String,
    sha256: String,
}

impl NodeRuntime {
    /// Creates a Node.js runtime manager with the default pinned official LTS release.
    pub fn new(paths: KedvioPaths) -> Self {
        Self {
            paths,
            url: DEFAULT_NODE_URL.to_string(),
            sha256: DEFAULT_NODE_SHA256.to_string(),
        }
    }

    /// Creates a Node.js runtime manager with a custom download URL and checksum.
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

    /// Returns the directory where the managed Node.js runtime is located.
    ///
    /// Resolves to `runtimes/node/` under the kedvio root.
    pub fn runtime_dir(&self) -> PathBuf {
        self.paths.runtimes.join("node")
    }

    /// Returns the directory containing the node and npm binaries.
    pub fn bin_dir(&self) -> PathBuf {
        self.runtime_dir().join("bin")
    }

    /// Returns the path to the node executable.
    pub fn node_path(&self) -> PathBuf {
        self.bin_dir().join("node")
    }

    /// Returns the path to the npm executable.
    pub fn npm_path(&self) -> PathBuf {
        self.bin_dir().join("npm")
    }

    /// Returns true if the managed Node.js binary exists on disk.
    pub fn is_installed(&self) -> bool {
        self.node_path().is_file()
    }

    /// Ensures that the managed Node.js runtime is downloaded, extracted, and verified.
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
            info!(version = %ver, "Managed Node.js runtime already installed");
            return Ok(self.node_path());
        }

        info!(url = %self.url, "Downloading managed Node.js standalone distribution");
        let archive_path =
            download::download_and_verify(&self.url, &self.sha256, &self.paths).await?;

        self.install_from_archive(&archive_path)?;

        let ver = self.smoke_test_async().await?;
        info!(version = %ver, "Managed Node.js runtime installed successfully");

        Ok(self.node_path())
    }

    /// Extracts and installs the runtime from an archive file on disk.
    ///
    /// Clears macOS quarantine attributes and places the runtime under `runtimes/node/`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if extraction or filesystem operations fail.
    pub fn install_from_archive(&self, archive_path: &Path) -> Result<(), KedvioError> {
        let staging_dir = download::staging::create_staging_dir(&self.paths, "node_runtime")?;
        let extract_dest = staging_dir.join("extract");
        fs::create_dir_all(&extract_dest)?;

        download::extract_archive(archive_path, &extract_dest)?;

        // Official Node archives unpack into `node-v<version>-darwin-arm64/`
        let mut source_dir = extract_dest.clone();
        if !source_dir.join("bin").join("node").is_file() {
            // Find child directory containing bin/node
            if let Ok(entries) = fs::read_dir(&extract_dest) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() && path.join("bin").join("node").is_file() {
                        source_dir = path;
                        break;
                    }
                }
            }
        }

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

    /// Runs a smoke test (`node --version`) with a 30-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the executable cannot run, exits with non-zero status,
    /// or times out.
    pub async fn smoke_test_async(&self) -> Result<String, KedvioError> {
        let node = self.node_path();
        if !node.is_file() {
            return Err(KedvioError::Other(format!(
                "Node executable not found at {}",
                node.display()
            )));
        }

        let output = super::process::version_output(&node, SMOKE_TEST_TIMEOUT).await?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "Node smoke test failed: {stderr}"
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Synchronous smoke test (`node --version`).
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the executable cannot run or exits with non-zero status.
    pub fn smoke_test(&self) -> Result<String, KedvioError> {
        let node = self.node_path();
        if !node.is_file() {
            return Err(KedvioError::Other(format!(
                "Node executable not found at {}",
                node.display()
            )));
        }

        let output = Command::new(&node).arg("--version").output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "Node smoke test failed: {stderr}"
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Installs a specific version of an npm package into the destination directory.
    ///
    /// Kedvio bundles the exact list of packages for the versions it ships, and npm installs those
    /// files, checked by hash. For any other version, the packages it depends on can resolve to
    /// newer releases. No package runs a script of its own while it installs. `PATH` is configured
    /// to ensure the managed Node.js binary is executed. Clears macOS quarantine on completion.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the runtime is missing or `npm install` fails.
    pub fn npm_install(
        &self,
        package: &str,
        version: &str,
        dest: &Path,
    ) -> Result<(), KedvioError> {
        if !self.is_installed() {
            return Err(KedvioError::Other(format!(
                "Node runtime is not installed at {}; call ensure_installed first",
                self.node_path().display()
            )));
        }

        fs::create_dir_all(dest)?;

        let pkg_spec = format!("{package}@{version}");
        let current_path = std::env::var("PATH").unwrap_or_default();
        let new_path = format!("{}:{}", self.bin_dir().display(), current_path);

        let mut npm = Command::new(self.npm_path());
        if is_locked(package, version) {
            fs::write(dest.join("package.json"), LOCKED_PACKAGE)?;
            fs::write(dest.join("package-lock.json"), PACKAGE_LOCK)?;
            // Not `npm ci`: it empties `node_modules` before downloading, so a dropped connection
            // would break a version that clients are using. `--package-lock` keeps a user's npm
            // settings from ignoring the lock.
            npm.args([
                "install",
                "--package-lock",
                "--no-audit",
                "--no-fund",
                "--ignore-scripts",
            ]);
        } else {
            npm.args([
                "install",
                "--no-audit",
                "--no-fund",
                "--ignore-scripts",
                &pkg_spec,
            ]);
        }
        let output = npm.current_dir(dest).env("PATH", &new_path).output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(KedvioError::Other(format!(
                "npm install failed for {pkg_spec} at {}: {stderr}",
                dest.display()
            )));
        }

        platform::clear_quarantine(dest).ok();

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
