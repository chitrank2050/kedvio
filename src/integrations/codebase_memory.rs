//! Codebase Memory tool integration.
//!
//! Installs `codebase-memory-mcp` as a native binary with SHA-256 verification,
//! staging isolation, persistent cache management (`CBM_CACHE_DIR`), and MCP
//! configuration across Claude Code, Claude Desktop, Codex, and OpenCode.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tracing::info;

use crate::catalog::schema::McpEntry;
use crate::clients::{Capability, ClientAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::download;
use crate::integrations::SwitchedOff;
use crate::platform;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for Codebase Memory.
pub const CODEBASE_MEMORY_TOOL_ID: &str = "codebase-memory";

/// Default pinned version for Codebase Memory.
pub const DEFAULT_CODEBASE_MEMORY_VERSION: &str = "0.10.8";

/// Binary name for Codebase Memory MCP server.
pub const DEFAULT_BINARY_NAME: &str = "codebase-memory-mcp";

/// Default smoke test timeout in seconds.
pub const DEFAULT_SMOKE_TIMEOUT_SECS: u64 = 15;

/// Environment variable for persistent cache location.
pub const CACHE_ENV_VAR: &str = "CBM_CACHE_DIR";

/// Environment variable for the folder that holds the helper's own temporary folder.
pub const RUNTIME_ENV_VAR: &str = "CBM_RUNTIME_DIR";

/// Where the server keeps its helper's temporary folder, as the server itself decides it.
pub(crate) fn runtime_root() -> PathBuf {
    std::env::var_os(RUNTIME_ENV_VAR)
        .filter(|root| !root.is_empty())
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from)
}

/// Finds the sockets left by crashed helpers that stop every later start.
///
/// The server replaces its own dead socket only while the `.identity` file beside it exists.
/// A system clean-up of old temporary files can remove that file but leaves the socket, and
/// the server then fails at once with "could not start within 30000 ms".
#[cfg(unix)]
pub fn stuck_sockets(runtime_root: &Path) -> Vec<PathBuf> {
    use std::io::ErrorKind;
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::time::Duration;

    let user = rustix::process::getuid().as_raw();
    let folder = runtime_root.join(format!("cbm-daemon-{user}"));
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let is_helper_socket = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("cbm-") && name.ends_with(".sock"));
            is_helper_socket
                && !path.with_extension("sock.identity").exists()
                && fs::symlink_metadata(path).is_ok_and(|metadata| {
                    metadata.file_type().is_socket()
                        && metadata.uid() == user
                        // A helper that is starting has a socket before it answers.
                        && metadata
                            .modified()
                            .ok()
                            .and_then(|modified| modified.elapsed().ok())
                            .is_some_and(|age| age > Duration::from_secs(60))
                })
                && std::os::unix::net::UnixStream::connect(path)
                    .is_err_and(|error| error.kind() == ErrorKind::ConnectionRefused)
                && is_closed(path)
        })
        .collect()
}

/// Whether no process has `socket` open. A live but busy helper refuses connections too, so a
/// refusal alone proves nothing. Any doubt counts as open.
#[cfg(unix)]
fn is_closed(socket: &Path) -> bool {
    let lsof = if cfg!(target_os = "macos") {
        "/usr/sbin/lsof"
    } else {
        "lsof"
    };
    std::process::Command::new(lsof)
        .args(["-w", "-t", "--"])
        .arg(socket)
        .stdin(std::process::Stdio::null())
        .output()
        .is_ok_and(|output| {
            // It exits with 1 and prints nothing when nobody has the file open.
            output.status.code() == Some(1) && output.stdout.is_empty() && output.stderr.is_empty()
        })
}

/// Default prebuilt release archive URL for macOS Apple Silicon.
pub const DEFAULT_DOWNLOAD_URL: &str = "https://github.com/DeusData/codebase-memory-mcp/releases/download/v0.10.8/codebase-memory-mcp-darwin-arm64.tar.gz";

/// Expected SHA-256 digest of the prebuilt release archive.
pub const DEFAULT_SHA256: &str =
    "sha256:9bd840dfb3ec7eaef4f310382057adaa5b0e904df883104d03ffcf39836afd07";

/// Manages installation, updates, persistent cache isolation, and removal of Codebase Memory.
#[derive(Debug, Clone)]
pub struct CodebaseMemoryIntegration {
    paths: KedvioPaths,
    version: String,
    url: String,
    sha256: String,
    switched_off: SwitchedOff,
}

impl CodebaseMemoryIntegration {
    /// Creates a Codebase Memory integration manager with default pinned release and checksum.
    pub fn new(paths: KedvioPaths) -> Self {
        Self {
            paths,
            version: DEFAULT_CODEBASE_MEMORY_VERSION.to_string(),
            url: DEFAULT_DOWNLOAD_URL.to_string(),
            sha256: DEFAULT_SHA256.to_string(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Creates a Codebase Memory integration manager with custom download source and checksum.
    pub fn with_source(
        paths: KedvioPaths,
        version: impl Into<String>,
        url: impl Into<String>,
        sha256: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            version: version.into(),
            url: url.into(),
            sha256: sha256.into(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Chooses what happens for clients where the user switched this server off.
    pub fn with_switched_off(mut self, switched_off: SwitchedOff) -> Self {
        self.switched_off = switched_off;
        self
    }

    /// Returns the root directory for Codebase Memory (`tools/codebase-memory`).
    pub fn tool_dir(&self) -> PathBuf {
        self.paths.tools.join(CODEBASE_MEMORY_TOOL_ID)
    }

    /// Returns the directory for this specific version (`tools/codebase-memory/versions/<version>`).
    pub fn version_dir(&self) -> PathBuf {
        self.tool_dir().join("versions").join(&self.version)
    }

    /// Returns the path to the `current` symlink (`tools/codebase-memory/current`).
    pub fn current_symlink(&self) -> PathBuf {
        self.tool_dir().join("current")
    }

    /// Returns the path to the installed `codebase-memory-mcp` binary via `current`.
    pub fn binary_path(&self) -> PathBuf {
        self.current_symlink().join(DEFAULT_BINARY_NAME)
    }

    /// Returns the path to the persistent cache directory (`cache/codebase-memory`).
    ///
    /// This directory stores indexed graph databases and is never removed on updates or uninstalls.
    pub fn cache_dir(&self) -> PathBuf {
        self.paths.cache.join(CODEBASE_MEMORY_TOOL_ID)
    }

    /// Constructs the MCP server configuration entry pointing to the installed binary
    /// and injecting `CBM_CACHE_DIR` into the environment.
    pub fn mcp_entry(&self) -> McpEntry {
        let mut env = BTreeMap::new();
        env.insert(
            CACHE_ENV_VAR.to_string(),
            self.cache_dir().to_string_lossy().to_string(),
        );

        McpEntry {
            command: self.binary_path().to_string_lossy().to_string(),
            args: Vec::new(),
            base_args: Vec::new(),
            env,
            env_var: None,
        }
    }

    /// Installs Codebase Memory by downloading the platform-specific archive, verifying
    /// checksums, staging and extracting, and configuring client adapters.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if download, verification, extraction, or client configuration fails.
    pub async fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        info!(
            version = %self.version,
            url = %self.url,
            "Downloading and verifying Codebase Memory release archive"
        );
        let archive_path =
            download::download_and_verify(&self.url, &self.sha256, &self.paths).await?;

        self.install_from_archive(&archive_path, adapters)
    }

    /// Installs Codebase Memory directly from a verified local archive path.
    ///
    /// Extracts into staging, applies executable permissions, moves atomically into
    /// the version directory, creates the `current` symlink, ensures the persistent
    /// cache exists, runs smoke tests, and registers MCP entries with client adapters.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if extraction, symlinking, health check, or client write fails.
    pub fn install_from_archive(
        &self,
        archive_path: &Path,
        adapters: &[&dyn ClientAdapter],
    ) -> Result<Receipt, KedvioError> {
        let staging_dir =
            download::staging::create_staging_dir(&self.paths, CODEBASE_MEMORY_TOOL_ID)?;

        info!(
            archive = %archive_path.display(),
            staging = %staging_dir.display(),
            "Extracting Codebase Memory archive into staging directory"
        );
        download::extract_archive(archive_path, &staging_dir)?;

        // Locate binary in staging root or immediate subdirectories
        let binary_in_staging =
            find_binary_in_dir(&staging_dir, DEFAULT_BINARY_NAME).ok_or_else(|| {
                KedvioError::Other(format!(
                    "Could not find binary '{DEFAULT_BINARY_NAME}' in extracted archive"
                ))
            })?;

        // Ensure binary is executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&binary_in_staging, fs::Permissions::from_mode(0o755))?;
        }

        // Clear quarantine
        platform::clear_quarantine(&staging_dir).ok();

        // Prepare destination version directory
        let version_dir = self.version_dir();
        if let Some(parent) = version_dir.parent() {
            fs::create_dir_all(parent)?;
        }
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // Move staging directory into version directory
        // If binary was nested in a subfolder, normalize so binary sits directly under version_dir
        if binary_in_staging.parent() != Some(&staging_dir) {
            let parent_folder = binary_in_staging
                .parent()
                .ok_or_else(|| KedvioError::Other("Invalid binary parent directory".into()))?;
            download::atomic_rename(parent_folder, &version_dir)?;
            download::staging::remove_staging_dir(&staging_dir);
        } else {
            download::atomic_rename(&staging_dir, &version_dir)?;
        }

        // Ensure binary in version dir has executable permissions
        let version_binary = version_dir.join(DEFAULT_BINARY_NAME);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if version_binary.is_file() {
                fs::set_permissions(&version_binary, fs::Permissions::from_mode(0o755))?;
            }
        }
        platform::clear_quarantine(&version_dir).ok();

        // Atomically create or swap the `current` symlink
        create_atomic_symlink(&version_dir, &self.current_symlink())?;

        // Ensure persistent cache directory exists
        let cache_dir = self.cache_dir();
        fs::create_dir_all(&cache_dir)?;

        // Run smoke test / health check
        self.health_check()?;

        let mcp = self.mcp_entry();
        let mut client_changes = BTreeMap::new();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                info!(
                    client = adapter.id(),
                    "Registering Codebase Memory MCP entry"
                );
                self.switched_off
                    .register(*adapter, CODEBASE_MEMORY_TOOL_ID, &mcp)?;

                let entry_value = serde_json::to_value(&mcp)
                    .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "mcp".to_string(),
                        entry_name: CODEBASE_MEMORY_TOOL_ID.to_string(),
                        entry_content: entry_value,
                    },
                );
            }
        }

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: CODEBASE_MEMORY_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: self.sha256.clone(),
            installed_at: current_timestamp(),
            paths: vec![self.tool_dir(), self.cache_dir()],
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        receipt
            .save(&self.paths.receipts)
            .map_err(|e| KedvioError::Other(format!("Failed to save install receipt: {e}")))?;

        info!(
            tool = CODEBASE_MEMORY_TOOL_ID,
            version = %self.version,
            "Codebase Memory installation completed successfully"
        );

        Ok(receipt)
    }

    /// Uninstalls Codebase Memory: removes MCP entries matching the receipt ledger and
    /// deletes the tool version directory, but preserves the persistent cache directory.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if client config updates or directory deletions fail.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        let receipt =
            match Receipt::load(&self.paths.receipts, CODEBASE_MEMORY_TOOL_ID, &self.version) {
                Ok(receipt) => Some(receipt),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            };

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                if let Some(r) = &receipt {
                    if let Some(change) = r.clients.get(adapter.id()) {
                        if change.entry_type == "mcp" {
                            info!(client = adapter.id(), "Removing Codebase Memory MCP entry");
                            adapter.remove_mcp_entry(CODEBASE_MEMORY_TOOL_ID)?;
                        }
                        continue;
                    }
                }
                adapter.remove_mcp_entry(CODEBASE_MEMORY_TOOL_ID)?;
            }
        }

        // Remove version directory
        let version_dir = self.version_dir();
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // Remove symlink and tool directory if no other versions remain
        let versions_dir = self.tool_dir().join("versions");
        let has_other_versions = match fs::read_dir(&versions_dir) {
            Ok(mut entries) => entries.next().is_some(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error.into()),
        };

        if !has_other_versions {
            match fs::remove_file(self.current_symlink()) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            if self.tool_dir().exists() {
                fs::remove_dir_all(self.tool_dir())?;
            }
        }

        // NOTE: The persistent cache at self.cache_dir() is explicitly preserved
        Receipt::remove(&self.paths.receipts, CODEBASE_MEMORY_TOOL_ID, &self.version)?;

        info!(
            tool = CODEBASE_MEMORY_TOOL_ID,
            version = %self.version,
            cache = %self.cache_dir().display(),
            "Codebase Memory uninstalled successfully (cache preserved)"
        );

        Ok(())
    }

    /// Performs a health check / smoke test on the Codebase Memory installation.
    ///
    /// Executes `codebase-memory-mcp --version` using the installed binary with a 15-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the binary is missing, times out, or fails.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        let symlink = self.current_symlink();
        if !symlink.exists() && fs::symlink_metadata(&symlink).is_err() {
            return Err(KedvioError::Other(format!(
                "Codebase Memory current symlink missing at {}",
                symlink.display()
            )));
        }

        let bin = self.binary_path();
        if !bin.is_file() {
            return Err(KedvioError::Other(format!(
                "Codebase Memory binary not found at {}",
                bin.display()
            )));
        }

        let start = Instant::now();
        let timeout = Duration::from_secs(DEFAULT_SMOKE_TIMEOUT_SECS);

        let mut child = Command::new(&bin)
            .arg("--version")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        loop {
            match child.try_wait()? {
                Some(status) => {
                    if status.success() {
                        return Ok(format!("Codebase Memory responsive at {}", bin.display()));
                    }
                    return Err(KedvioError::Other(format!(
                        "Codebase Memory health check failed with exit code: {:?}",
                        status.code()
                    )));
                }
                None => {
                    if start.elapsed() > timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(KedvioError::Other(format!(
                            "Codebase Memory health check timed out after {DEFAULT_SMOKE_TIMEOUT_SECS} seconds"
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }

    /// Updates Codebase Memory to a new version: downloads archive, verifies, stages,
    /// swaps the `current` symlink atomically, updates client configs, and preserves the cache.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if installation or verification fails.
    pub async fn update(
        &self,
        new_version: &str,
        new_url: &str,
        new_sha256: &str,
        adapters: &[&dyn ClientAdapter],
    ) -> Result<Receipt, KedvioError> {
        super::check_switched_off_records(adapters, CODEBASE_MEMORY_TOOL_ID)?;
        let new_integration =
            Self::with_source(self.paths.clone(), new_version, new_url, new_sha256)
                .with_switched_off(SwitchedOff::Keep);

        info!(
            from = %self.version,
            to = %new_version,
            "Installing updated Codebase Memory version"
        );
        let archive_path = download::download_and_verify(
            &new_integration.url,
            &new_integration.sha256,
            &self.paths,
        )
        .await?;

        let new_receipt = new_integration.install_from_archive(&archive_path, adapters)?;

        // Remove old receipt if version changed
        if self.version != new_version {
            let _ = Receipt::remove(&self.paths.receipts, CODEBASE_MEMORY_TOOL_ID, &self.version);
        }

        info!(
            from = %self.version,
            to = %new_version,
            "Codebase Memory updated successfully"
        );

        Ok(new_receipt)
    }
}

/// Recursively searches for a binary named `target` within `dir`.
fn find_binary_in_dir(dir: &Path, target: &str) -> Option<PathBuf> {
    let direct = dir.join(target);
    if direct.is_file() {
        return Some(direct);
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_binary_in_dir(&path, target) {
                    return Some(found);
                }
            }
        }
    }

    None
}

/// Atomically creates or replaces a symlink pointing `link` to `target`.
#[cfg(unix)]
fn create_atomic_symlink(target: &Path, link: &Path) -> Result<(), KedvioError> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_link = link.with_extension("tmp");
    if tmp_link.exists() || fs::symlink_metadata(&tmp_link).is_ok() {
        let _ = fs::remove_file(&tmp_link);
    }

    std::os::unix::fs::symlink(target, &tmp_link)?;
    fs::rename(&tmp_link, link)?;
    platform::clear_quarantine(link).ok();

    Ok(())
}

#[cfg(not(unix))]
fn create_atomic_symlink(_target: &Path, _link: &Path) -> Result<(), KedvioError> {
    Ok(())
}

fn current_timestamp() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("{}.{:03}Z", d.as_secs(), d.subsec_millis()),
        Err(_) => "1970-01-01T00:00:00Z".to_string(),
    }
}
