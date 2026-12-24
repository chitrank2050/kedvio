//! Serena tool integration.
//!
//! Installs `serena-agent` in a dedicated isolated Python virtual environment,
//! configures MCP server entries with per-client `--context` profiles across
//! Claude Code, Codex, and OpenCode, and manages install receipts.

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
use crate::integrations::SwitchedOff;
use crate::platform;
use crate::runtime::PythonRuntime;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for Serena.
pub const SERENA_TOOL_ID: &str = "serena";

/// Default pinned version for Serena.
pub const DEFAULT_SERENA_VERSION: &str = "1.7.0";

/// Default pip package name for Serena.
pub const DEFAULT_SERENA_PACKAGE: &str = "serena-agent";

/// Default smoke test timeout in seconds (cold LSP import allowance).
pub const DEFAULT_SMOKE_TIMEOUT_SECS: u64 = 60;

/// Manages installation, updates, MCP configurations, and removal of Serena.
#[derive(Debug, Clone)]
pub struct SerenaIntegration {
    paths: KedvioPaths,
    python_runtime: PythonRuntime,
    version: String,
    package: String,
    switched_off: SwitchedOff,
}

impl SerenaIntegration {
    /// Creates a Serena integration manager with default pinned package and version.
    pub fn new(paths: KedvioPaths, python_runtime: PythonRuntime) -> Self {
        Self {
            paths,
            python_runtime,
            version: DEFAULT_SERENA_VERSION.to_string(),
            package: DEFAULT_SERENA_PACKAGE.to_string(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Creates a Serena integration manager with a specific version.
    pub fn with_version(
        paths: KedvioPaths,
        python_runtime: PythonRuntime,
        version: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            python_runtime,
            version: version.into(),
            package: DEFAULT_SERENA_PACKAGE.to_string(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Chooses what happens for clients where the user switched this server off.
    pub fn with_switched_off(mut self, switched_off: SwitchedOff) -> Self {
        self.switched_off = switched_off;
        self
    }

    /// Returns the root directory for Serena (`tools/serena`).
    pub fn tool_dir(&self) -> PathBuf {
        self.paths.tools.join(SERENA_TOOL_ID)
    }

    /// Returns the directory for this specific version (`tools/serena/versions/<version>`).
    pub fn version_dir(&self) -> PathBuf {
        self.tool_dir().join("versions").join(&self.version)
    }

    /// Returns the dedicated virtual environment directory for this specific version.
    pub fn venv_dir(&self) -> PathBuf {
        self.version_dir().join("venv")
    }

    /// Returns the path to the `current` symlink (`tools/serena/current`).
    pub fn current_symlink(&self) -> PathBuf {
        self.tool_dir().join("current")
    }

    /// Returns the path to the installed `serena` executable via `current`.
    pub fn serena_bin(&self) -> PathBuf {
        self.current_symlink()
            .join("venv")
            .join("bin")
            .join("serena")
    }

    /// Returns the client-specific `--context` parameter value.
    pub fn context_for_client(&self, client_id: &str) -> &'static str {
        match client_id {
            "claude" | "claude_code" | "opencode" => "claude-code",
            "codex" => "codex",
            _ => "default",
        }
    }

    /// Constructs the MCP server configuration entry tailored for a specific client.
    ///
    /// Configures `--project-from-cwd`, `--open-web-dashboard False` (to avoid unintended browser launch),
    /// and the per-client `--context` profile.
    pub fn mcp_entry_for_client(&self, client_id: &str) -> McpEntry {
        let context = self.context_for_client(client_id);
        McpEntry {
            command: self.serena_bin().to_string_lossy().to_string(),
            args: vec![
                "start-mcp-server".to_string(),
                "--project-from-cwd".to_string(),
                "--context".to_string(),
                context.to_string(),
                "--open-web-dashboard".to_string(),
                "False".to_string(),
            ],
            base_args: Vec::new(),
            env: BTreeMap::new(),
            env_var: None,
        }
    }

    /// Installs Serena into a dedicated virtual environment, registers MCP entries
    /// with supported clients, and records an install receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if runtime installation, virtualenv setup, pip install,
    /// symlink creation, or client configuration fails.
    pub async fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        info!(
            version = %self.version,
            "Ensuring managed Python runtime is installed"
        );
        self.python_runtime.ensure_installed().await?;

        let venv_dir = self.venv_dir();
        info!(
            venv = %venv_dir.display(),
            "Creating dedicated isolated virtual environment for Serena"
        );
        self.python_runtime.create_venv_at(&venv_dir)?;

        info!(
            package = %self.package,
            version = %self.version,
            venv = %venv_dir.display(),
            "Installing Serena via pip into virtual environment"
        );
        self.python_runtime
            .pip_install_in_venv(&venv_dir, &self.package, &self.version)?;

        let prev_symlink_target = fs::read_link(self.current_symlink()).ok();
        // Reinstalling the version in use: once its files pass the checks below, a later failure
        // must not delete them, or the tool that worked before would be gone.
        let already_in_use = fs::canonicalize(self.current_symlink()).is_ok_and(|current| {
            fs::canonicalize(self.version_dir()).is_ok_and(|new| new == current)
        });

        // 1. Validate version before activation
        let serena_version_bin = self.version_dir().join("venv/bin/serena");
        if !serena_version_bin.is_file() {
            let _ = fs::remove_dir_all(self.version_dir());
            return Err(KedvioError::Other(format!(
                "Serena binary not found at {}",
                serena_version_bin.display()
            )));
        }
        let test_output = Command::new(&serena_version_bin)
            .arg("--version")
            .output()?;
        let stdout = String::from_utf8_lossy(&test_output.stdout);
        let stderr = String::from_utf8_lossy(&test_output.stderr);
        if !test_output.status.success() && !stdout.contains("serena") && !stderr.contains("serena")
        {
            let _ = fs::remove_dir_all(self.version_dir());
            return Err(KedvioError::SmokeTestFailed {
                tool: SERENA_TOOL_ID.to_string(),
                detail: format!("Serena pre-activation verification failed: {stderr}"),
            });
        }

        // 2. Atomically create or swap the `current` symlink
        if let Err(e) = create_atomic_symlink(&self.version_dir(), &self.current_symlink()) {
            if !already_in_use {
                let _ = fs::remove_dir_all(self.version_dir());
            }
            return Err(e);
        }

        // 3. Post-activation health check
        if let Err(e) = self.health_check() {
            if let Some(ref prev) = prev_symlink_target {
                let _ = create_atomic_symlink(prev, &self.current_symlink());
            } else {
                let _ = fs::remove_file(self.current_symlink());
            }
            let _ = fs::remove_dir_all(self.version_dir());
            return Err(e);
        }

        let mut configured_adapters: Vec<(&dyn ClientAdapter, Option<McpEntry>)> = Vec::new();
        let mut client_changes = BTreeMap::new();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                let mcp = self.mcp_entry_for_client(adapter.id());
                info!(
                    client = adapter.id(),
                    context = self.context_for_client(adapter.id()),
                    "Registering Serena MCP entry with client"
                );
                let previous_entry = adapter.read_mcp_entry(SERENA_TOOL_ID)?;
                let registered = self.switched_off.register(*adapter, SERENA_TOOL_ID, &mcp);
                if let Err(e) = registered {
                    for (undo_adapter, previous) in configured_adapters.iter().rev() {
                        let _ = match previous {
                            Some(previous) => {
                                undo_adapter.write_mcp_entry(SERENA_TOOL_ID, previous)
                            }
                            None => undo_adapter.remove_mcp_entry(SERENA_TOOL_ID),
                        };
                    }
                    if let Some(ref prev) = prev_symlink_target {
                        let _ = create_atomic_symlink(prev, &self.current_symlink());
                    } else {
                        let _ = fs::remove_file(self.current_symlink());
                    }
                    if !already_in_use {
                        let _ = fs::remove_dir_all(self.version_dir());
                    }
                    return Err(e);
                }
                if matches!(registered, Ok(true)) {
                    configured_adapters.push((*adapter, previous_entry));
                }

                let entry_value = serde_json::to_value(&mcp)
                    .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "mcp".to_string(),
                        entry_name: SERENA_TOOL_ID.to_string(),
                        entry_content: entry_value,
                    },
                );
            }
        }

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: SERENA_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: format!("pip:{}=={}", self.package, self.version),
            installed_at: current_timestamp(),
            paths: vec![self.tool_dir()],
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        if let Err(e) = receipt
            .save(&self.paths.receipts)
            .map_err(|e| KedvioError::Other(format!("Failed to save install receipt: {e}")))
        {
            for (undo_adapter, previous) in configured_adapters.iter().rev() {
                let _ = match previous {
                    Some(previous) => undo_adapter.write_mcp_entry(SERENA_TOOL_ID, previous),
                    None => undo_adapter.remove_mcp_entry(SERENA_TOOL_ID),
                };
            }
            if let Some(ref prev) = prev_symlink_target {
                let _ = create_atomic_symlink(prev, &self.current_symlink());
            } else {
                let _ = fs::remove_file(self.current_symlink());
            }
            if !already_in_use {
                let _ = fs::remove_dir_all(self.version_dir());
            }
            return Err(e);
        }

        info!(
            tool = SERENA_TOOL_ID,
            version = %self.version,
            "Serena installation completed successfully"
        );

        Ok(receipt)
    }

    /// Uninstalls Serena: removes MCP entries matching the receipt ledger and deletes
    /// the tool version directory.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if client config updates or directory deletions fail.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        let receipt = match Receipt::load(&self.paths.receipts, SERENA_TOOL_ID, &self.version) {
            Ok(receipt) => Some(receipt),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                if let Some(r) = &receipt {
                    if let Some(change) = r.clients.get(adapter.id()) {
                        if change.entry_type == "mcp" {
                            info!(client = adapter.id(), "Removing Serena MCP entry");
                            adapter.remove_mcp_entry(SERENA_TOOL_ID)?;
                        }
                        continue;
                    }
                }
                adapter.remove_mcp_entry(SERENA_TOOL_ID)?;
            }
        }

        // Remove version directory
        let version_dir = self.version_dir();
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // Remove symlink and root dir if no other versions remain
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

        Receipt::remove(&self.paths.receipts, SERENA_TOOL_ID, &self.version)?;

        info!(
            tool = SERENA_TOOL_ID,
            version = %self.version,
            "Serena uninstalled successfully"
        );

        Ok(())
    }

    /// Performs a health check / smoke test on the Serena installation.
    ///
    /// Executes `serena --version` using the installed binary with a 60-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the binary is missing, times out, or fails.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        let symlink = self.current_symlink();
        if !symlink.exists() && fs::symlink_metadata(&symlink).is_err() {
            return Err(KedvioError::Other(format!(
                "Serena current symlink missing at {}",
                symlink.display()
            )));
        }

        let bin = self.serena_bin();
        if !bin.is_file() {
            return Err(KedvioError::Other(format!(
                "Serena binary not found at {}",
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
                        return Ok(format!("Serena responsive at {}", bin.display()));
                    }
                    return Err(KedvioError::Other(format!(
                        "Serena health check failed with exit code: {:?}",
                        status.code()
                    )));
                }
                None => {
                    if start.elapsed() > timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(KedvioError::Other(format!(
                            "Serena health check timed out after {DEFAULT_SMOKE_TIMEOUT_SECS} seconds"
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }

    /// Updates Serena to a new version: installs new package in parallel, verifies health,
    /// and atomically swaps the `current` symlink.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if installation or verification fails.
    pub async fn update(
        &self,
        new_version: &str,
        adapters: &[&dyn ClientAdapter],
    ) -> Result<Receipt, KedvioError> {
        super::check_switched_off_records(adapters, SERENA_TOOL_ID)?;
        let new_integration =
            Self::with_version(self.paths.clone(), self.python_runtime.clone(), new_version)
                .with_switched_off(SwitchedOff::Keep);

        let new_venv = new_integration.venv_dir();
        self.python_runtime.create_venv_at(&new_venv)?;
        self.python_runtime
            .pip_install_in_venv(&new_venv, &self.package, new_version)?;

        // Atomically swap the `current` symlink
        create_atomic_symlink(&new_integration.version_dir(), &self.current_symlink())?;

        // Verify functionality
        new_integration.health_check()?;

        // Install client configurations and receipt
        let new_receipt = new_integration.install(adapters).await?;

        if self.version != new_version {
            let _ = Receipt::remove(&self.paths.receipts, SERENA_TOOL_ID, &self.version);
        }

        info!(
            from = %self.version,
            to = %new_version,
            "Serena updated successfully"
        );

        Ok(new_receipt)
    }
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
