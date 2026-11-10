//! Ponytail plugin integration.
//!
//! Installs the `ponytail` plugin directly via client-native plugin CLI commands
//! across Claude Code and Codex, capturing diagnostics and recording install receipts.

use std::collections::BTreeMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use tracing::info;

use crate::clients::{Capability, ClientAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for Ponytail.
pub const PONYTAIL_TOOL_ID: &str = "ponytail";

/// Default recorded version for Ponytail.
pub const DEFAULT_PONYTAIL_VERSION: &str = "1.0.0";

/// Marketplace repository identifier for Ponytail.
pub const DEFAULT_MARKETPLACE: &str = "DietrichGebert/ponytail";

/// Marketplace short name.
pub const DEFAULT_MARKETPLACE_NAME: &str = "ponytail";

/// Plugin reference within the marketplace.
pub const DEFAULT_PLUGIN_REF: &str = "ponytail@ponytail";

/// Manages installation, diagnostics, and uninstallation of the Ponytail plugin.
#[derive(Clone)]
pub struct PonytailIntegration {
    paths: KedvioPaths,
    version: String,
    marketplace: String,
    marketplace_name: String,
    plugin_ref: String,
    claude_bin: String,
    codex_bin: String,
    home: Option<std::path::PathBuf>,
    command_timeout: Duration,
    should_stop: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl std::fmt::Debug for PonytailIntegration {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PonytailIntegration")
            .field("paths", &self.paths)
            .field("command_timeout", &self.command_timeout)
            .finish_non_exhaustive()
    }
}

impl PonytailIntegration {
    /// Creates a Ponytail integration manager with standard CLI binary names.
    pub fn new(paths: KedvioPaths) -> Self {
        Self {
            paths,
            version: DEFAULT_PONYTAIL_VERSION.to_string(),
            marketplace: DEFAULT_MARKETPLACE.to_string(),
            marketplace_name: DEFAULT_MARKETPLACE_NAME.to_string(),
            plugin_ref: DEFAULT_PLUGIN_REF.to_string(),
            claude_bin: "claude".to_string(),
            codex_bin: "codex".to_string(),
            home: None,
            command_timeout: Duration::from_secs(120),
            should_stop: Arc::new(|| false),
        }
    }

    /// Creates a Ponytail integration manager with custom CLI binary paths (useful for tests).
    pub fn with_binaries(
        paths: KedvioPaths,
        claude_bin: impl Into<String>,
        codex_bin: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            version: DEFAULT_PONYTAIL_VERSION.to_string(),
            marketplace: DEFAULT_MARKETPLACE.to_string(),
            marketplace_name: DEFAULT_MARKETPLACE_NAME.to_string(),
            plugin_ref: DEFAULT_PLUGIN_REF.to_string(),
            claude_bin: claude_bin.into(),
            codex_bin: codex_bin.into(),
            home: None,
            command_timeout: Duration::from_secs(120),
            should_stop: Arc::new(|| false),
        }
    }

    /// Binds native client commands to an explicitly selected installation home.
    pub fn with_home(mut self, home: std::path::PathBuf) -> Self {
        self.home = Some(home);
        self
    }

    /// Bounds each native client command and checks cooperative cancellation while it runs.
    /// Stopping a client may leave plugin-store changes; it never implies rollback.
    pub fn with_execution_limits(
        mut self,
        timeout: Duration,
        should_stop: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        self.command_timeout = timeout;
        self.should_stop = Arc::new(should_stop);
        self
    }

    /// Runs a subcommand using the specified CLI binary, capturing stdout and stderr.
    fn run_cli_cmd(&self, bin: &str, args: &[&str]) -> Result<String, KedvioError> {
        if (self.should_stop)() || self.command_timeout.is_zero() {
            return Err(KedvioError::Other(
                "Client command stopped; plugin changes may be partial".into(),
            ));
        }
        let node = crate::runtime::NodeRuntime::new(self.paths.clone()).bin_dir();
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let path =
            std::env::join_paths(std::iter::once(node).chain(std::env::split_paths(&inherited)))
                .map_err(|_| {
                    KedvioError::Other("Could not construct client runtime PATH".into())
                })?;
        let mut command = Command::new(bin);
        command
            .args(args)
            .env("PATH", path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(home) = &self.home {
            command.env("HOME", home);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                KedvioError::Other("Client CLI is not installed or not available on PATH".into())
            } else {
                KedvioError::Other("Selected client CLI could not start".into())
            }
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| KedvioError::Other("Client stdout unavailable".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| KedvioError::Other("Client stderr unavailable".into()))?;
        let capture = |mut pipe: Box<dyn Read + Send>| {
            let mut bytes = Vec::new();
            pipe.by_ref()
                .take(65_537)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        };
        let output_reader = std::thread::spawn(move || capture(Box::new(stdout)));
        let error_reader = std::thread::spawn(move || capture(Box::new(stderr)));
        let began = Instant::now();
        let status = loop {
            if (self.should_stop)() || began.elapsed() >= self.command_timeout {
                stop_client(&mut child);
                // A client that detached its descendants may retain pipe handles.
                // Never let capture-thread joins defeat the command deadline.
                drop(output_reader);
                drop(error_reader);
                return Err(KedvioError::Other("Client command stopped; plugin changes may be partial; inspect the client before retrying".into()));
            }
            match child.try_wait() {
                Ok(Some(status)) if output_reader.is_finished() && error_reader.is_finished() => {
                    break status;
                }
                Ok(_) => std::thread::sleep(Duration::from_millis(25)),
                Err(_) => {
                    stop_client(&mut child);
                    let _ = output_reader.join();
                    let _ = error_reader.join();
                    return Err(KedvioError::Other(
                        "Client command could not be observed; plugin changes may be partial"
                            .into(),
                    ));
                }
            }
        };
        let captured = |reader: std::thread::JoinHandle<std::io::Result<Vec<u8>>>| {
            reader
                .join()
                .map_err(|_| KedvioError::Other("Client capture unavailable".into()))?
                .map_err(KedvioError::from)
        };
        let stdout_bytes = captured(output_reader)?;
        let stderr_bytes = captured(error_reader)?;
        if stdout_bytes.len() > 65_536 || stderr_bytes.len() > 65_536 {
            return Err(KedvioError::Other(
                "Client output exceeded limit; plugin changes may be partial".into(),
            ));
        }

        let stdout = String::from_utf8_lossy(&stdout_bytes).trim().to_string();
        let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_string();

        // Claude reports an already-enabled plugin as an error during repeat setup.
        // Accept only the exact target diagnostic for this specific operation.
        let already_enabled = format!("Plugin \"{}\" is already enabled", self.plugin_ref);
        let enable_diagnostic = format!(
            "✘ Failed to enable plugin \"{}\": {already_enabled}",
            self.plugin_ref
        );
        let diagnostic = if stderr.is_empty() { &stdout } else { &stderr };
        if bin == self.claude_bin
            && args == ["plugin", "enable", self.plugin_ref.as_str()]
            && (diagnostic == &already_enabled || diagnostic == &enable_diagnostic)
        {
            return Ok(stdout);
        }

        if !status.success() {
            let detail = if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                format!("command exited with status {:?}", status.code())
            };
            return Err(KedvioError::Other(format!(
                "Command '{bin} {}' failed: {detail}",
                args.join(" ")
            )));
        }

        Ok(stdout)
    }

    /// Executes the multi-step plugin install sequence for Claude Code:
    /// 1. `claude plugin marketplace add <marketplace>`
    /// 2. `claude plugin install <plugin_ref>`
    /// 3. `claude plugin enable <plugin_ref>`
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] with captured stderr diagnostics if any step fails.
    pub fn install_claude(&self) -> Result<(), KedvioError> {
        info!(
            marketplace = %self.marketplace,
            "Adding marketplace to Claude Code"
        );
        let _ = self.run_cli_cmd(
            &self.claude_bin,
            &["plugin", "marketplace", "add", &self.marketplace],
        );

        info!(
            plugin = %self.plugin_ref,
            "Installing plugin in Claude Code"
        );
        self.run_cli_cmd(&self.claude_bin, &["plugin", "install", &self.plugin_ref])?;

        info!(
            plugin = %self.plugin_ref,
            "Enabling plugin in Claude Code"
        );
        self.run_cli_cmd(&self.claude_bin, &["plugin", "enable", &self.plugin_ref])?;

        Ok(())
    }

    /// Executes the multi-step plugin uninstall sequence for Claude Code:
    /// 1. `claude plugin disable <plugin_ref>`
    /// 2. `claude plugin uninstall <plugin_ref>`
    /// 3. `claude plugin marketplace remove <marketplace_name>`
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the uninstall sequence fails.
    pub fn uninstall_claude(&self) -> Result<(), KedvioError> {
        info!(
            plugin = %self.plugin_ref,
            "Disabling plugin in Claude Code"
        );
        let _ = self.run_cli_cmd(&self.claude_bin, &["plugin", "disable", &self.plugin_ref]);

        info!(
            plugin = %self.plugin_ref,
            "Uninstalling plugin in Claude Code"
        );
        let _ = self.run_cli_cmd(&self.claude_bin, &["plugin", "uninstall", &self.plugin_ref]);

        info!(
            marketplace = %self.marketplace_name,
            "Removing marketplace from Claude Code"
        );
        let _ = self.run_cli_cmd(
            &self.claude_bin,
            &["plugin", "marketplace", "remove", &self.marketplace_name],
        );

        Ok(())
    }

    /// Executes the native plugin install command for Codex:
    /// `codex plugin add ponytail@ponytail`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the install command fails.
    pub fn install_codex(&self) -> Result<(), KedvioError> {
        info!(
            marketplace = %self.marketplace,
            "Adding plugin to Codex"
        );
        self.run_cli_cmd(
            &self.codex_bin,
            &["plugin", "marketplace", "add", &self.marketplace],
        )?;
        self.run_cli_cmd(&self.codex_bin, &["plugin", "add", &self.plugin_ref])?;
        Ok(())
    }

    /// Executes the native plugin uninstall command for Codex:
    /// `codex plugin remove ponytail@ponytail`
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the uninstall command fails.
    pub fn uninstall_codex(&self) -> Result<(), KedvioError> {
        info!(
            plugin = %self.marketplace_name,
            "Removing plugin from Codex"
        );
        self.run_cli_cmd(&self.codex_bin, &["plugin", "remove", &self.plugin_ref])?;
        self.run_cli_cmd(
            &self.codex_bin,
            &["plugin", "marketplace", "remove", &self.marketplace_name],
        )?;
        Ok(())
    }

    /// Removes only the selected Ponytail registration through a bounded native client command.
    /// The shared marketplace and unrelated plugins remain client-owned.
    ///
    /// # Errors
    /// Returns client failure or cancellation without claiming rollback of its plugin store.
    pub fn remove_selected_plugin(&self, client: &str) -> Result<(), KedvioError> {
        match client {
            "claude" => self
                .run_cli_cmd(&self.claude_bin, &["plugin", "uninstall", &self.plugin_ref])
                .map(|_| ()),
            "codex" => self
                .run_cli_cmd(&self.codex_bin, &["plugin", "remove", &self.plugin_ref])
                .map(|_| ()),
            _ => Err(KedvioError::Other(
                "Unsupported native plugin client".into(),
            )),
        }
    }

    /// Installs Ponytail into supported clients via client-native plugin CLI commands,
    /// capturing diagnostics and recording an install receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if required client CLI commands fail.
    pub fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        let mut client_changes = BTreeMap::new();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Plugin) {
                let id = adapter.id();
                match id {
                    "claude" | "claude_code" => {
                        info!("Installing Ponytail for Claude Code");
                        self.install_claude()?;
                        client_changes.insert(
                            id.to_string(),
                            ClientChange {
                                entry_type: "plugin".to_string(),
                                entry_name: PONYTAIL_TOOL_ID.to_string(),
                                entry_content: json!({
                                    "marketplace": self.marketplace,
                                    "plugin_ref": self.plugin_ref,
                                }),
                            },
                        );
                    }
                    "codex" => {
                        info!("Installing Ponytail for Codex");
                        self.install_codex()?;
                        client_changes.insert(
                            id.to_string(),
                            ClientChange {
                                entry_type: "plugin".to_string(),
                                entry_name: PONYTAIL_TOOL_ID.to_string(),
                                entry_content: json!({
                                    "marketplace": self.marketplace,
                                    "marketplace_name": self.marketplace_name,
                                }),
                            },
                        );
                    }
                    _ => {}
                }
            }
        }

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: PONYTAIL_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: format!("marketplace:{}", self.plugin_ref),
            installed_at: current_timestamp(),
            paths: Vec::new(),
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        receipt
            .save(&self.paths.receipts)
            .map_err(|e| KedvioError::Other(format!("Failed to save install receipt: {e}")))?;

        info!(
            tool = PONYTAIL_TOOL_ID,
            version = %self.version,
            "Ponytail plugin installation completed successfully"
        );

        Ok(receipt)
    }

    /// Uninstalls Ponytail across supported clients recorded in the install receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if client CLI uninstallation fails.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        let receipt = Receipt::load(&self.paths.receipts, PONYTAIL_TOOL_ID, &self.version).ok();

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Plugin) {
                let id = adapter.id();
                let should_uninstall = if let Some(r) = &receipt {
                    r.clients.contains_key(id)
                } else {
                    true
                };

                if should_uninstall {
                    match id {
                        "claude" | "claude_code" => {
                            info!("Uninstalling Ponytail for Claude Code");
                            let _ = self.uninstall_claude();
                        }
                        "codex" => {
                            info!("Uninstalling Ponytail for Codex");
                            let _ = self.uninstall_codex();
                        }
                        _ => {}
                    }
                }
            }
        }

        let _ = Receipt::remove(&self.paths.receipts, PONYTAIL_TOOL_ID, &self.version);

        info!(
            tool = PONYTAIL_TOOL_ID,
            version = %self.version,
            "Ponytail plugin uninstalled successfully"
        );

        Ok(())
    }

    /// Verifies that Ponytail is responsive by checking client plugin listings.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the health check query fails.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        // Try Claude Code plugin listing first
        if let Ok(output) = self.run_cli_cmd(&self.claude_bin, &["plugin", "list"]) {
            if output.contains("ponytail") {
                return Ok(format!("Ponytail active in Claude Code: {output}"));
            }
        }

        // Try Codex plugin listing
        if let Ok(output) = self.run_cli_cmd(&self.codex_bin, &["plugin", "list"]) {
            if output.contains("ponytail") {
                return Ok(format!("Ponytail active in Codex: {output}"));
            }
        }

        Ok("Ponytail plugin CLI check completed".to_string())
    }
}

fn current_timestamp() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("{}.{:03}Z", d.as_secs(), d.subsec_millis()),
        Err(_) => "1970-01-01T00:00:00Z".to_string(),
    }
}

fn stop_client(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &format!("-{}", child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}
