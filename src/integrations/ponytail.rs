//! Ponytail plugin integration.
//!
//! Installs the `ponytail` plugin directly via client-native plugin CLI commands
//! across Claude Code and Codex, capturing diagnostics and recording install receipts.

#[path = "ponytail_payload.rs"]
mod payload;

use std::io::{Read, Write};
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
pub const DEFAULT_MARKETPLACE: &str = "https://github.com/DietrichGebert/ponytail.git";

/// Approved upstream source revision for the v1.0.0 catalogue entry.
pub const PONYTAIL_SOURCE_COMMIT: &str = "95ba2bafcb1fcff082ea9b330c73d930090b5a9f";

/// Native Claude marketplace tag; its resolved commit is independently checked.
pub const PONYTAIL_SOURCE_REF: &str = "v1.0.0";

/// Marketplace short name.
pub const DEFAULT_MARKETPLACE_NAME: &str = "ponytail";

/// Plugin reference within the marketplace.
pub const DEFAULT_PLUGIN_REF: &str = "ponytail@ponytail";

/// Checks whether recorded source provenance qualifies the selected receipt clients.
/// Shared-version receipts may retain older, unqualified clients after another client is repaired.
pub fn receipt_source_is_pinned(receipt: &Receipt, client: Option<&str>) -> bool {
    receipt
        .extra
        .get("source_commit")
        .and_then(serde_json::Value::as_str)
        == Some(PONYTAIL_SOURCE_COMMIT)
        && client.is_none_or(|target| {
            receipt
                .clients
                .keys()
                .any(|id| crate::clients::matches_client(id, target))
        })
        && receipt
            .clients
            .iter()
            .filter(|(id, _)| {
                client.is_none_or(|target| crate::clients::matches_client(id, target))
            })
            .all(|(_, change)| {
                change
                    .entry_content
                    .get("source_commit")
                    .and_then(serde_json::Value::as_str)
                    == Some(PONYTAIL_SOURCE_COMMIT)
            })
}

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
        self.run_cli_input(bin, args, None)
    }

    fn run_cli_input(
        &self,
        bin: &str,
        args: &[&str],
        input: Option<Vec<u8>>,
    ) -> Result<String, KedvioError> {
        if input.as_ref().is_some_and(|bytes| bytes.len() > 1_048_576) {
            return Err(KedvioError::Other(
                "Git input exceeded the supported payload limit".into(),
            ));
        }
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
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let home = self
            .home
            .clone()
            .or_else(|| std::env::var_os("HOME").map(Into::into));
        if let Some(home) = home {
            command.env("HOME", &home);
            for (variable, folder) in crate::clients::folders::plugin_variables(&home) {
                match folder {
                    Some(folder) => command.env(variable, folder),
                    None => command.env_remove(variable),
                };
            }
        }
        if bin == "git" {
            command
                .env("GIT_OPTIONAL_LOCKS", "0")
                .env("GIT_NO_REPLACE_OBJECTS", "1");
            for key in [
                "GIT_DIR",
                "GIT_WORK_TREE",
                "GIT_COMMON_DIR",
                "GIT_INDEX_FILE",
            ] {
                command.env_remove(key);
            }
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
        let input_writer = input.map(|bytes| {
            let stdin = child.stdin.take();
            std::thread::spawn(move || {
                stdin
                    .ok_or_else(|| std::io::Error::other("Git stdin unavailable"))
                    .and_then(|mut pipe| pipe.write_all(&bytes))
            })
        });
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
                Ok(Some(status))
                    if output_reader.is_finished()
                        && error_reader.is_finished()
                        && input_writer
                            .as_ref()
                            .is_none_or(std::thread::JoinHandle::is_finished) =>
                {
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
        if let Some(writer) = input_writer {
            writer
                .join()
                .map_err(|_| KedvioError::Other("Git stdin writer unavailable".into()))??;
        }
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

    fn client_root(&self, client: &str) -> Result<std::path::PathBuf, KedvioError> {
        let home = self
            .home
            .clone()
            .or_else(|| std::env::var_os("HOME").map(Into::into))
            .ok_or_else(|| KedvioError::Other("Native plugin home is unavailable".into()))?;
        Ok(crate::clients::folders::plugins(&home, client))
    }

    fn read_metadata(&self, path: &std::path::Path) -> Result<String, KedvioError> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(1_048_577)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 1_048_576 {
            return Err(KedvioError::Other(
                "Native plugin metadata exceeded the supported limit".into(),
            ));
        }
        String::from_utf8(bytes)
            .map_err(|_| KedvioError::Other("Native plugin metadata is not UTF-8".into()))
    }

    fn verify_installed_plugin(&self, client: &str) -> Result<(), KedvioError> {
        let root = self.client_root(client)?;
        let invalid = || {
            KedvioError::Other("Installed Ponytail cache does not establish the approved source commit; inspect native plugin state before retrying".into())
        };
        if client == "claude" {
            let text = self.read_metadata(&root.join("plugins/installed_plugins.json"))?;
            let document: serde_json::Value = serde_json::from_str(&text).map_err(|_| invalid())?;
            let records = document["plugins"][&self.plugin_ref]
                .as_array()
                .ok_or_else(invalid)?;
            let mut selected = records.iter().filter(|entry| entry["scope"] == "user");
            let entry = selected.next().ok_or_else(invalid)?;
            if selected.next().is_some() || entry["gitCommitSha"] != PONYTAIL_SOURCE_COMMIT {
                return Err(invalid());
            }
            let path = std::path::PathBuf::from(entry["installPath"].as_str().ok_or_else(invalid)?);
            let cache = root
                .join("plugins/cache")
                .join(&self.marketplace_name)
                .join("ponytail");
            if !path.is_dir() || !path.canonicalize()?.starts_with(cache.canonicalize()?) {
                return Err(invalid());
            }
            let (_, manifest) = self.pinned_checkout("claude")?.ok_or_else(invalid)?;
            self.verify_payload(&path, &manifest, false)?;
        } else {
            // Without a marketplace, Codex downloads its whole online catalogue first.
            let output = self.run_cli_cmd(
                &self.codex_bin,
                &["plugin", "list", "-m", &self.marketplace_name, "--json"],
            )?;
            let document: serde_json::Value =
                serde_json::from_str(&output).map_err(|_| invalid())?;
            let entry = document["installed"]
                .as_array()
                .and_then(|entries| {
                    entries
                        .iter()
                        .find(|entry| entry["pluginId"] == self.plugin_ref)
                })
                .ok_or_else(invalid)?;
            let version = entry["version"].as_str().ok_or_else(invalid)?;
            if version.is_empty()
                || version == "."
                || version == ".."
                || !version
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
                || entry["installed"] != true
                || entry["enabled"] != true
            {
                return Err(invalid());
            }
            self.verify_checkout(
                &root
                    .join("plugins/cache")
                    .join(&self.marketplace_name)
                    .join("ponytail")
                    .join(version),
            )?;
        }
        Ok(())
    }

    fn pinned_checkout(
        &self,
        client: &str,
    ) -> Result<Option<(std::path::PathBuf, payload::Manifest)>, KedvioError> {
        let root = self.client_root(client)?;
        let metadata = root.join(if client == "claude" {
            "plugins/known_marketplaces.json"
        } else {
            "config.toml"
        });
        if !metadata.exists() {
            return Ok(None);
        }
        let invalid = || {
            KedvioError::Other("Ponytail marketplace source differs from the approved pin; preserve it and review the native marketplace before retrying".into())
        };
        let text = self.read_metadata(&metadata)?;
        let checkout = if client == "claude" {
            let document: serde_json::Value = serde_json::from_str(&text).map_err(|_| invalid())?;
            let Some(entry) = document.get(&self.marketplace_name) else {
                return Ok(None);
            };
            if entry["source"]["source"] != "git"
                || entry["source"]["url"] != self.marketplace
                || entry["source"]["ref"] != PONYTAIL_SOURCE_REF
            {
                return Err(invalid());
            }
            std::path::PathBuf::from(entry["installLocation"].as_str().ok_or_else(invalid)?)
        } else {
            let document = text
                .parse::<toml_edit::DocumentMut>()
                .map_err(|_| invalid())?;
            let Some(entry) = document
                .get("marketplaces")
                .and_then(|item| item.get(&self.marketplace_name))
            else {
                return Ok(None);
            };
            if entry.get("source_type").and_then(toml_edit::Item::as_str) != Some("git")
                || entry.get("source").and_then(toml_edit::Item::as_str)
                    != Some(self.marketplace.as_str())
                || entry.get("ref").and_then(toml_edit::Item::as_str)
                    != Some(PONYTAIL_SOURCE_COMMIT)
            {
                return Err(invalid());
            }
            let output = self.run_cli_cmd(
                &self.codex_bin,
                &["plugin", "marketplace", "list", "--json"],
            )?;
            let listing: serde_json::Value =
                serde_json::from_str(&output).map_err(|_| invalid())?;
            let selected = listing["marketplaces"]
                .as_array()
                .and_then(|entries| {
                    entries
                        .iter()
                        .find(|entry| entry["name"] == self.marketplace_name)
                })
                .ok_or_else(invalid)?;
            if selected["marketplaceSource"]["sourceType"] != "git"
                || selected["marketplaceSource"]["source"] != self.marketplace
            {
                return Err(invalid());
            }
            std::path::PathBuf::from(selected["root"].as_str().ok_or_else(invalid)?)
        };
        let manifest = self.verify_checkout(&checkout)?;
        Ok(Some((checkout, manifest)))
    }

    fn verify_checkout(
        &self,
        checkout: &std::path::Path,
    ) -> Result<payload::Manifest, KedvioError> {
        self.verify_checkout_at(checkout, PONYTAIL_SOURCE_COMMIT)
    }

    fn verify_checkout_at(
        &self,
        checkout: &std::path::Path,
        expected_commit: &str,
    ) -> Result<payload::Manifest, KedvioError> {
        let invalid = || {
            KedvioError::Other("Ponytail checkout differs from the approved v1.0.0 commit or payload; no source-qualified success was recorded".into())
        };
        if !std::fs::symlink_metadata(checkout)?.is_dir()
            || !std::fs::symlink_metadata(checkout.join(".git"))?.is_dir()
        {
            return Err(invalid());
        }
        let path = checkout.to_str().ok_or_else(invalid)?;
        let git = |arguments: &[&str]| {
            let mut args = vec![
                "--no-optional-locks",
                "-C",
                path,
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.untrackedCache=false",
            ];
            args.extend_from_slice(arguments);
            self.run_cli_cmd("git", &args)
        };
        if git(&["rev-parse", "--verify", "HEAD"])? != expected_commit {
            return Err(invalid());
        }
        git(&[
            "diff-index",
            "--cached",
            "--quiet",
            "--no-ext-diff",
            "--no-textconv",
            expected_commit,
            "--",
        ])?;
        let listing = git(&["ls-tree", "-r", "-z", "--full-tree", expected_commit])?;
        let mut manifest = payload::Manifest::new();
        for item in listing.split('\0').filter(|item| !item.is_empty()) {
            if manifest.len() >= 128 {
                return Err(invalid());
            }
            let (header, name) = item.split_once('\t').ok_or_else(invalid)?;
            let fields: Vec<_> = header.split(' ').collect();
            if fields.len() != 3
                || fields[1] != "blob"
                || fields[2].len() != 40
                || !fields[2].bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(invalid());
            }
            let mode = match fields[0] {
                "100644" => 0o644,
                "100755" => 0o755,
                _ => return Err(invalid()),
            };
            let name = std::path::PathBuf::from(name);
            if name.as_os_str().is_empty()
                || name.as_os_str().len() > 512
                || name
                    .components()
                    .any(|component| !matches!(component, std::path::Component::Normal(_)))
                || name.starts_with(".git")
                || manifest
                    .insert(
                        name,
                        payload::FileIdentity {
                            mode,
                            blob: fields[2].into(),
                        },
                    )
                    .is_some()
            {
                return Err(invalid());
            }
        }
        if manifest.is_empty() {
            return Err(invalid());
        }
        self.verify_payload(checkout, &manifest, true)?;
        Ok(manifest)
    }

    fn verify_payload(
        &self,
        root: &std::path::Path,
        manifest: &payload::Manifest,
        repository: bool,
    ) -> Result<(), KedvioError> {
        payload::verify(root, manifest, repository, &mut |bytes| {
            self.run_cli_input(
                "git",
                &[
                    "--no-optional-locks",
                    "-c",
                    "core.fsmonitor=false",
                    "hash-object",
                    "--no-filters",
                    "--stdin",
                ],
                Some(bytes),
            )
        })
    }

    fn verify_existing_caches(&self, client: &str) -> Result<(), KedvioError> {
        let cache = self
            .client_root(client)?
            .join("plugins/cache")
            .join(&self.marketplace_name)
            .join("ponytail");
        let metadata = match std::fs::symlink_metadata(&cache) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let invalid = || {
            KedvioError::Other(
            "Existing Ponytail cache cannot be replaced without approved source identity; inspect native plugin state before retrying".into(),
        )
        };
        if !metadata.file_type().is_dir() {
            return Err(invalid());
        }
        let mut manifest = None;
        for (count, entry) in std::fs::read_dir(&cache)?.enumerate() {
            if count >= 128 {
                return Err(invalid());
            }
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                return Err(invalid());
            }
            if client == "codex" {
                self.verify_checkout(&entry.path())?;
            } else {
                if manifest.is_none() {
                    manifest = Some(self.pinned_checkout(client)?.ok_or_else(invalid)?.1);
                }
                self.verify_payload(&entry.path(), manifest.as_ref().ok_or_else(invalid)?, false)?;
            }
        }
        Ok(())
    }

    fn ensure_pinned_marketplace(&self, client: &str) -> Result<(), KedvioError> {
        if self.pinned_checkout(client)?.is_some() {
            return Ok(());
        }
        let root = self.client_root(client)?;
        let existing = root
            .join(if client == "claude" {
                "plugins/marketplaces"
            } else {
                ".tmp/marketplaces"
            })
            .join(&self.marketplace_name);
        if existing.exists() {
            self.verify_checkout(&existing)?;
        }
        if client == "claude" {
            let source = format!("{}#{}", self.marketplace, PONYTAIL_SOURCE_REF);
            self.run_cli_cmd(&self.claude_bin, &["plugin", "marketplace", "add", &source])?;
        } else {
            self.run_cli_cmd(
                &self.codex_bin,
                &[
                    "plugin",
                    "marketplace",
                    "add",
                    &self.marketplace,
                    "--ref",
                    PONYTAIL_SOURCE_COMMIT,
                ],
            )?;
        }
        self.pinned_checkout(client)?.ok_or_else(|| KedvioError::Other("Native client did not register the approved Ponytail marketplace; no plugin install was attempted".into()))?;
        Ok(())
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
        // Files Claude left behind can only be checked against a registered marketplace.
        self.ensure_pinned_marketplace("claude")?;
        self.verify_existing_caches("claude")?;

        info!(
            plugin = %self.plugin_ref,
            "Installing plugin in Claude Code"
        );
        self.run_cli_cmd(&self.claude_bin, &["plugin", "install", &self.plugin_ref])?;
        self.verify_installed_plugin("claude")?;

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
        self.verify_existing_caches("codex")?;
        self.ensure_pinned_marketplace("codex")?;
        self.run_cli_cmd(&self.codex_bin, &["plugin", "add", &self.plugin_ref])?;
        self.verify_installed_plugin("codex")?;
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
        if self
            .home
            .as_ref()
            .is_some_and(|home| crate::clients::folders::plugins_unclear(home, client))
        {
            return Err(KedvioError::Other(
                "Ponytail is in two settings folders, and Kedvio didn't record which one it installed"
                    .into(),
            ));
        }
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
        let previous = match Receipt::load(&self.paths.receipts, PONYTAIL_TOOL_ID, &self.version) {
            Ok(receipt) if receipt.schema_version == RECEIPT_SCHEMA_VERSION && receipt.tool == PONYTAIL_TOOL_ID && receipt.version == self.version => Some(receipt),
            Ok(_) => return Err(KedvioError::Other("Existing Ponytail receipt identity is incompatible; preserve it and review ownership before retrying".into())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let mut client_changes = previous
            .as_ref()
            .map(|receipt| receipt.clients.clone())
            .unwrap_or_default();
        let mut verified_client = false;

        for adapter in adapters {
            if adapter.capabilities().contains(&Capability::Plugin) {
                let id = adapter.id();
                match id {
                    "claude" | "claude_code" => {
                        info!("Installing Ponytail for Claude Code");
                        crate::clients::folders::remember_plugins(&self.paths, id)?;
                        self.install_claude()?;
                        verified_client = true;
                        client_changes
                            .retain(|recorded, _| !crate::clients::matches_client(recorded, id));
                        client_changes.insert(
                            id.to_string(),
                            ClientChange {
                                entry_type: "plugin".to_string(),
                                entry_name: PONYTAIL_TOOL_ID.to_string(),
                                entry_content: json!({
                                    "source_commit": PONYTAIL_SOURCE_COMMIT,
                                    "marketplace": self.marketplace,
                                    "plugin_ref": self.plugin_ref,
                                }),
                            },
                        );
                    }
                    "codex" => {
                        info!("Installing Ponytail for Codex");
                        crate::clients::folders::remember_plugins(&self.paths, id)?;
                        self.install_codex()?;
                        verified_client = true;
                        client_changes
                            .retain(|recorded, _| !crate::clients::matches_client(recorded, id));
                        client_changes.insert(
                            id.to_string(),
                            ClientChange {
                                entry_type: "plugin".to_string(),
                                entry_name: PONYTAIL_TOOL_ID.to_string(),
                                entry_content: json!({
                                    "source_commit": PONYTAIL_SOURCE_COMMIT,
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

        if !verified_client {
            return Err(KedvioError::Other(
                "Select a supported client before recording Ponytail source provenance".into(),
            ));
        }

        let mut extra = previous.map(|receipt| receipt.extra).unwrap_or_default();
        extra.extend([
            ("source_repository".into(), json!(self.marketplace)),
            ("source_ref".into(), json!(PONYTAIL_SOURCE_REF)),
            ("source_commit".into(), json!(PONYTAIL_SOURCE_COMMIT)),
        ]);

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: PONYTAIL_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: format!("source-git:{PONYTAIL_SOURCE_COMMIT}"),
            installed_at: current_timestamp(),
            paths: Vec::new(),
            clients: client_changes,
            extra,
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
        // Without a receipt, a Ponytail the client has is the user's own.
        let recorded = Receipt::all(&self.paths.receipts, PONYTAIL_TOOL_ID);
        if recorded.is_empty() {
            info!("Ponytail was not installed by Kedvio, leaving it");
            return Ok(());
        }
        let damaged = recorded.iter().any(Option::is_none);
        let kept = std::cell::Cell::new(false);

        super::remove_all(adapters.iter().map(|adapter| {
            let id = adapter.id();
            let ours = recorded
                .iter()
                .flatten()
                .any(|receipt| receipt.has_client(id));
            if !adapter.capabilities().contains(&Capability::Plugin) || !(ours || damaged) {
                return Ok(());
            }
            // The client's own files show below whether its command worked.
            let command = if id == "codex" { "remove" } else { "uninstall" };
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
            if home
                .as_ref()
                .is_some_and(|home| crate::clients::folders::plugins_unclear(home, id))
            {
                kept.set(true);
                println!(
                    "{}: Ponytail is in two settings folders, and Kedvio didn't record which one it installed, so both were kept. Remove the one you don't need with `{id} plugin {command} {}`.",
                    adapter.name(),
                    self.plugin_ref
                );
                return Ok(());
            }
            if ours {
                info!(client = id, "Uninstalling Ponytail");
                let _ = match id {
                    "codex" => self.uninstall_codex(),
                    _ => self.uninstall_claude(),
                };
            }
            if adapter.plugin_state(&self.plugin_ref)? != crate::clients::PluginState::Missing {
                kept.set(true);
                let why = if ours {
                    "could not be removed"
                } else {
                    "can't be checked, because Kedvio's record of it is damaged"
                };
                // The command has to reach the same folder from the user's terminal.
                let folder: String = home
                    .iter()
                    .flat_map(|home| crate::clients::folders::plugin_variables(home))
                    .filter(|(variable, _)| variable.to_lowercase().starts_with(id))
                    .filter_map(|(variable, folder)| match folder {
                        Some(folder) => Some(format!(
                            "{variable}={} ",
                            crate::commands::optimize::shell_quote(&folder.to_string_lossy())
                        )),
                        None => std::env::var_os(variable).map(|_| format!("env -u {variable} ")),
                    })
                    .collect();
                println!(
                    "{}: the Ponytail plugin {why}, so it was kept. Remove it with `{folder}{id} plugin {command} {}`.",
                    adapter.name(),
                    self.plugin_ref
                );
            } else {
                Receipt::forget_client(&self.paths.receipts, PONYTAIL_TOOL_ID, id)?;
            }
            Ok(())
        }))?;

        // If something was kept, a retry needs the receipt to name that again.
        if !kept.get() {
            Receipt::remove_all(&self.paths.receipts, PONYTAIL_TOOL_ID)?;
        }

        info!(
            tool = PONYTAIL_TOOL_ID,
            version = %self.version,
            "Ponytail plugin uninstalled successfully"
        );

        Ok(())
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
    crate::core::process_group::kill(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(all(test, unix))]
#[path = "ponytail_integrity_tests.rs"]
mod integrity_tests;
