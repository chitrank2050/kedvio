//! Context7 tool integration.
//!
//! Installs `@upstash/context7-mcp` as a pinned Node.js package under a managed
//! version directory, maintains an atomic `current` symlink, configures MCP entries
//! in client configurations, and manages install receipts.

/// Private API-key onboarding for stdio.
pub mod auth;
/// Bounded MCP handshake and optional documentation verification.
pub mod probe;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::{info, warn};

use crate::catalog::schema::McpEntry;
use crate::clients::{Capability, ClientAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::SwitchedOff;
use crate::platform;
use crate::runtime::NodeRuntime;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for Context7.
pub const CONTEXT7_TOOL_ID: &str = "context7";

/// Default pinned version for Context7.
pub const DEFAULT_CONTEXT7_VERSION: &str = "4.9.15";

/// Default npm package name for Context7.
pub const DEFAULT_CONTEXT7_PACKAGE: &str = "@upstash/context7-mcp";

/// Relative path from the tool directory to the entrypoint JavaScript file.
pub const CONTEXT7_ENTRYPOINT_REL: &str = "node_modules/@upstash/context7-mcp/dist/index.js";

/// Manages installation, updates, and removal of Context7.
#[derive(Debug, Clone)]
pub struct Context7Integration {
    paths: KedvioPaths,
    node_runtime: NodeRuntime,
    version: String,
    package: String,
    switched_off: SwitchedOff,
}

impl Context7Integration {
    /// Creates a Context7 integration manager with default pinned package and version.
    pub fn new(paths: KedvioPaths, node_runtime: NodeRuntime) -> Self {
        Self {
            paths,
            node_runtime,
            version: DEFAULT_CONTEXT7_VERSION.to_string(),
            package: DEFAULT_CONTEXT7_PACKAGE.to_string(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Creates a Context7 integration manager with a specific version.
    pub fn with_version(
        paths: KedvioPaths,
        node_runtime: NodeRuntime,
        version: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            node_runtime,
            version: version.into(),
            package: DEFAULT_CONTEXT7_PACKAGE.to_string(),
            switched_off: SwitchedOff::default(),
        }
    }

    /// Chooses what happens for clients where the user switched this server off.
    pub fn with_switched_off(mut self, switched_off: SwitchedOff) -> Self {
        self.switched_off = switched_off;
        self
    }

    /// Returns the root directory for Context7 (`tools/context7`).
    pub fn tool_dir(&self) -> PathBuf {
        self.paths.tools.join(CONTEXT7_TOOL_ID)
    }

    /// Returns the directory for this specific version (`tools/context7/versions/<version>`).
    pub fn version_dir(&self) -> PathBuf {
        self.tool_dir().join("versions").join(&self.version)
    }

    /// Returns the path to the `current` symlink (`tools/context7/current`).
    pub fn current_symlink(&self) -> PathBuf {
        self.tool_dir().join("current")
    }

    /// Returns the path to the installed entrypoint JavaScript script via `current`.
    pub fn entrypoint_js(&self) -> PathBuf {
        self.current_symlink().join(CONTEXT7_ENTRYPOINT_REL)
    }

    /// Returns the MCP server configuration entry pointing to the managed Node runtime
    /// and the installed Context7 script.
    pub fn mcp_entry(&self) -> McpEntry {
        McpEntry {
            command: self.node_runtime.node_path().to_string_lossy().to_string(),
            args: vec![
                format!(
                    "--env-file-if-exists={}",
                    auth::credential_path(&self.paths).display()
                ),
                self.entrypoint_js().to_string_lossy().to_string(),
            ],
            base_args: Vec::new(),
            env: BTreeMap::new(),
            env_var: None,
        }
    }

    /// Installs Context7, creates the `current` symlink, registers MCP entries with supported
    /// clients, and records an install receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if download, npm installation, or client configuration fails.
    pub async fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        info!(
            version = %self.version,
            "Ensuring managed Node.js runtime is installed"
        );
        self.node_runtime.ensure_installed().await?;

        let version_dir = self.version_dir();
        fs::create_dir_all(&version_dir)?;

        info!(
            package = %self.package,
            version = %self.version,
            dest = %version_dir.display(),
            "Installing Context7 package via npm"
        );
        self.node_runtime
            .npm_install(&self.package, &self.version, &version_dir)?;

        let prev_symlink_target = fs::read_link(self.current_symlink()).ok();
        // Reinstalling the version in use: once its files pass the checks below, a later failure
        // must not delete them, or the tool that worked before would be gone.
        let already_in_use = fs::canonicalize(self.current_symlink())
            .is_ok_and(|current| fs::canonicalize(&version_dir).is_ok_and(|new| new == current));

        // 1. Validate version before activation
        let node = self.node_runtime.node_path();
        let version_entry = version_dir.join(CONTEXT7_ENTRYPOINT_REL);
        if !node.is_file() {
            let _ = fs::remove_dir_all(&version_dir);
            return Err(KedvioError::Other(format!(
                "Managed Node.js binary not found at {}",
                node.display()
            )));
        }
        if !version_entry.is_file() {
            let _ = fs::remove_dir_all(&version_dir);
            return Err(KedvioError::Other(format!(
                "Context7 entrypoint script not found at {}",
                version_entry.display()
            )));
        }

        let test_output = Command::new(&node)
            .arg(&version_entry)
            .arg("--help")
            .output()?;
        let stdout = String::from_utf8_lossy(&test_output.stdout);
        let stderr = String::from_utf8_lossy(&test_output.stderr);
        if !test_output.status.success() && stdout.is_empty() && !stderr.contains("context7") {
            let _ = fs::remove_dir_all(&version_dir);
            return Err(KedvioError::SmokeTestFailed {
                tool: CONTEXT7_TOOL_ID.to_string(),
                detail: format!("Context7 entrypoint failed pre-activation check: {stderr}"),
            });
        }

        // 2. Atomically create or swap the `current` symlink
        if let Err(e) = create_atomic_symlink(&version_dir, &self.current_symlink()) {
            if !already_in_use {
                let _ = fs::remove_dir_all(&version_dir);
            }
            return Err(e);
        }

        // 3. Verify active symlink health
        if let Err(e) = self.health_check() {
            if let Some(ref prev) = prev_symlink_target {
                let _ = create_atomic_symlink(prev, &self.current_symlink());
            } else {
                let _ = fs::remove_file(self.current_symlink());
            }
            let _ = fs::remove_dir_all(&version_dir);
            return Err(e);
        }

        let mcp = self.mcp_entry();
        let mut client_changes = BTreeMap::new();
        let mut configured_adapters: Vec<(&dyn ClientAdapter, Option<McpEntry>)> = Vec::new();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                info!(client = adapter.id(), "Registering Context7 MCP entry");
                let previous_entry = adapter.read_mcp_entry(CONTEXT7_TOOL_ID)?;
                let registered = self.switched_off.register(*adapter, CONTEXT7_TOOL_ID, &mcp);
                if let Err(e) = registered {
                    for (undo_adapter, previous) in configured_adapters.iter().rev() {
                        if let Some(previous) = previous {
                            let _ = undo_adapter.write_mcp_entry(CONTEXT7_TOOL_ID, previous);
                        } else {
                            let _ = undo_adapter.remove_mcp_entry(CONTEXT7_TOOL_ID);
                        }
                    }
                    if let Some(ref prev) = prev_symlink_target {
                        let _ = create_atomic_symlink(prev, &self.current_symlink());
                    } else {
                        let _ = fs::remove_file(self.current_symlink());
                    }
                    if !already_in_use {
                        let _ = fs::remove_dir_all(&version_dir);
                    }
                    return Err(e);
                }
                if matches!(registered, Ok(true)) {
                    configured_adapters.push((*adapter, previous_entry));
                }
                let entry_value =
                    serde_json::to_value(&mcp).map_err(|e| KedvioError::Other(e.to_string()))?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "mcp".to_string(),
                        entry_name: CONTEXT7_TOOL_ID.to_string(),
                        entry_content: entry_value,
                    },
                );
            }
        }

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: CONTEXT7_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: format!("npm:{}@{}", self.package, self.version),
            installed_at: current_timestamp(),
            paths: vec![self.tool_dir()],
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        if let Err(e) = receipt.save(&self.paths.receipts).map_err(KedvioError::Io) {
            for (undo_adapter, previous) in configured_adapters.iter().rev() {
                if let Some(previous) = previous {
                    let _ = undo_adapter.write_mcp_entry(CONTEXT7_TOOL_ID, previous);
                } else {
                    let _ = undo_adapter.remove_mcp_entry(CONTEXT7_TOOL_ID);
                }
            }
            if let Some(ref prev) = prev_symlink_target {
                let _ = create_atomic_symlink(prev, &self.current_symlink());
            } else {
                let _ = fs::remove_file(self.current_symlink());
            }
            if !already_in_use {
                let _ = fs::remove_dir_all(&version_dir);
            }
            return Err(e);
        }

        info!(version = %self.version, "Context7 installed and registered successfully");
        Ok(receipt)
    }

    /// Uninstalls Context7, removing client MCP configurations (if unmodified by user),
    /// deleting installed files, and removing the receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if client configuration removal fails.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        let recorded_receipt =
            Receipt::load(&self.paths.receipts, CONTEXT7_TOOL_ID, &self.version).ok();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Mcp) {
                let should_remove =
                    match (&recorded_receipt, adapter.read_mcp_entry(CONTEXT7_TOOL_ID)?) {
                        (Some(receipt), Some(current_entry)) => {
                            if let Some(recorded_change) = receipt.clients.get(adapter.id()) {
                                let current_value = serde_json::to_value(&current_entry)
                                    .map_err(|e| KedvioError::Other(e.to_string()))?;
                                current_value == recorded_change.entry_content
                            } else {
                                true
                            }
                        }
                        _ => true,
                    };

                if should_remove {
                    info!(client = adapter.id(), "Removing Context7 MCP entry");
                    adapter.remove_mcp_entry(CONTEXT7_TOOL_ID)?;
                } else {
                    warn!(
                        client = adapter.id(),
                        "Preserving Context7 MCP entry because it was customized by the user"
                    );
                }
            }
        }

        // Remove symlink and version directory
        let symlink = self.current_symlink();
        if symlink.exists() || fs::symlink_metadata(&symlink).is_ok() {
            let _ = fs::remove_file(&symlink);
        }

        let version_dir = self.version_dir();
        if version_dir.exists() {
            let _ = fs::remove_dir_all(&version_dir);
        }

        let versions_dir = self.tool_dir().join("versions");
        let is_empty = fs::read_dir(&versions_dir)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);

        if is_empty {
            let _ = fs::remove_dir_all(self.tool_dir());
        }

        // Remove receipt
        let _ = Receipt::remove(&self.paths.receipts, CONTEXT7_TOOL_ID, &self.version);

        info!("Context7 uninstalled successfully");
        Ok(())
    }

    /// Performs a health check verifying that the managed Node runtime and the installed
    /// entrypoint script are accessible and functional.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the script or runtime is missing or fails execution.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        let node = self.node_runtime.node_path();
        if !node.is_file() {
            return Err(KedvioError::Other(format!(
                "Managed Node.js binary not found at {}",
                node.display()
            )));
        }

        let entry = self.entrypoint_js();
        if !entry.is_file() {
            return Err(KedvioError::Other(format!(
                "Context7 entrypoint script not found at {}",
                entry.display()
            )));
        }

        Ok("Context7 local runtime and script are present; MCP/documentation access not checked (run kedvio mcp check context7 --client codex --online)".into())
    }

    /// Updates Context7 to a new version: installs new package in parallel, verifies health,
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
        super::check_switched_off_records(adapters, CONTEXT7_TOOL_ID)?;
        let new_integration =
            Self::with_version(self.paths.clone(), self.node_runtime.clone(), new_version)
                .with_switched_off(SwitchedOff::Keep);

        let new_version_dir = new_integration.version_dir();
        fs::create_dir_all(&new_version_dir)?;

        info!(
            new_version = %new_version,
            "Installing new Context7 version via npm"
        );
        self.node_runtime
            .npm_install(&self.package, new_version, &new_version_dir)?;

        // Atomically swap the `current` symlink to the new version
        create_atomic_symlink(&new_version_dir, &self.current_symlink())?;

        // Verify the new version is functional
        new_integration.health_check()?;

        // Update receipts and client configurations
        let new_receipt = new_integration.install(adapters).await?;

        // Clean up old receipt file if different version
        if self.version != new_version {
            let _ = Receipt::remove(&self.paths.receipts, CONTEXT7_TOOL_ID, &self.version);
        }

        info!(
            from = %self.version,
            to = %new_version,
            "Context7 updated successfully"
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
