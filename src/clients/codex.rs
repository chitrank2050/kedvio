//! Codex adapter: reads/writes `~/.codex/config.toml` and `~/.codex/AGENTS.md`.

use std::path::PathBuf;

use toml_edit::DocumentMut;

use super::detection::detect_codex;
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::catalog::schema::McpEntry;
use crate::config::toml;
use crate::core::error::KedvioError;

const MANAGED_BEGIN_PREFIX: &str = "<!-- BEGIN KEDVIO MANAGED";
const MANAGED_END_PREFIX: &str = "<!-- END KEDVIO MANAGED";
const MANAGED_BEGIN: &str = "<!-- BEGIN KEDVIO MANAGED -->";
const MANAGED_END: &str = "<!-- END KEDVIO MANAGED -->";

/// Adapter for the Codex client (CLI and App share the same configuration).
#[derive(Debug, Clone)]
pub struct CodexAdapter {
    home: PathBuf,
    receipts_dir: PathBuf,
}

impl CodexAdapter {
    /// Creates a Codex adapter for the given home directory and receipts store.
    pub fn new(home: PathBuf, receipts_dir: PathBuf) -> Self {
        Self { home, receipts_dir }
    }

    fn config_path(&self) -> PathBuf {
        self.home.join(".codex/config.toml")
    }

    fn instructions_path(&self) -> PathBuf {
        self.home.join(".codex/AGENTS.md")
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join("codex_backups")
            .join(format!("{name}.toml.bak"))
    }

    fn receipt_path(&self, name: &str) -> PathBuf {
        self.receipts_dir.join(format!("codex_{name}.json"))
    }

    fn read_config(&self) -> Result<DocumentMut, KedvioError> {
        let path = self.config_path();
        match toml::read_toml(&path)? {
            Some(doc) => Ok(doc),
            None => Ok(DocumentMut::new()),
        }
    }

    /// Loads the stored MCP receipt for a given server ID if present.
    pub fn load_receipt(&self, name: &str) -> Option<McpEntry> {
        let path = self.receipt_path(name);
        if !path.exists() {
            return None;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).ok(),
            Err(_) => None,
        }
    }

    fn save_receipt(&self, name: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let path = self.receipt_path(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string(entry)?;
        crate::config::atomic_write(&path, text.as_bytes())?;
        Ok(())
    }

    fn delete_receipt(&self, name: &str) {
        let path = self.receipt_path(name);
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }

    fn strip_managed_block(content: &str) -> String {
        let Some(start) = content.find(MANAGED_BEGIN_PREFIX) else {
            return content.to_string();
        };
        let Some(end_marker) = content.find(MANAGED_END_PREFIX) else {
            return content.to_string();
        };
        let Some(end_closing) = content[end_marker..].find("-->") else {
            return content.to_string();
        };
        let end = end_marker + end_closing + 3;

        let before = &content[..start];
        let after = &content[end..];
        let mut result = before.trim_end().to_string();
        if !after.trim().is_empty() {
            if !result.is_empty() {
                result.push('\n');
            }
            result.push_str(after.trim_start());
        }
        if !result.is_empty() {
            result.push('\n');
        }
        result
    }

    fn write_once(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let mut doc = self.read_config()?;

        let live = self.read_mcp_entry(server_id)?;
        let skip = match self.load_receipt(server_id) {
            Some(r) => live.is_some() && live.as_ref() != Some(&r),
            None => live.is_some(),
        };
        if skip {
            tracing::info!("{server_id}: entry exists and was not installed by kedvio, leaving it");
            return Ok(());
        }

        toml::set_mcp_entry(&mut doc, server_id, entry);

        toml::write_toml(
            &self.config_path(),
            &doc,
            Some(&self.backup_path(server_id)),
        )?;

        let verify = self.read_mcp_entry(server_id)?;
        if verify.as_ref() != Some(entry) {
            return Err(KedvioError::ConfigRace {
                client: "codex".into(),
            });
        }

        self.save_receipt(server_id, entry)?;
        Ok(())
    }

    fn do_remove(&self, server_id: &str) -> Result<(), KedvioError> {
        let mut doc = self.read_config()?;
        toml::remove_mcp_entry(&mut doc, server_id);
        toml::write_toml(
            &self.config_path(),
            &doc,
            Some(&self.backup_path(server_id)),
        )
    }
}

impl ClientAdapter for CodexAdapter {
    fn managed_files(&self) -> Vec<PathBuf> {
        vec![self.config_path(), self.instructions_path()]
    }

    fn id(&self) -> &str {
        "codex"
    }

    fn name(&self) -> &str {
        "Codex CLI"
    }

    fn detect(&self) -> Option<DetectedClient> {
        detect_codex()
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Instructions,
        ]
    }

    fn read_mcp_entry(&self, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
        let doc = self.read_config()?;
        toml::get_mcp_entry(&doc, server_id)
    }

    fn write_mcp_entry(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            if attempt > 2 {
                return Err(KedvioError::ConfigRace {
                    client: "codex".into(),
                });
            }
            match self.write_once(server_id, entry) {
                Ok(()) => return Ok(()),
                Err(e) => match e {
                    KedvioError::ConfigRace { .. } => {
                        tracing::info!("codex: config race detected, retrying");
                    }
                    other => return Err(other),
                },
            }
        }
    }

    fn remove_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError> {
        let live = self.read_mcp_entry(server_id)?;
        let receipt = self.load_receipt(server_id);
        match (live, receipt) {
            (Some(live_entry), Some(receipt_entry)) => {
                if live_entry == receipt_entry {
                    self.do_remove(server_id)?;
                    self.delete_receipt(server_id);
                } else {
                    tracing::info!("{server_id}: entry was user-modified, leaving it");
                }
            }
            (Some(_), None) => {
                tracing::info!("{server_id}: not installed by kedvio, leaving it");
            }
            (None, _) => {}
        }
        Ok(())
    }

    fn verify_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError> {
        let receipt = match self.load_receipt(server_id) {
            Some(r) => r,
            None => {
                return Err(KedvioError::Other(format!(
                    "{server_id}: no install receipt found"
                )));
            }
        };
        let live = self.read_mcp_entry(server_id)?;
        match live {
            Some(entry) if entry == receipt => Ok(()),
            Some(_) => Err(KedvioError::Other(format!(
                "{server_id}: live entry does not match receipt"
            ))),
            None => Err(KedvioError::Other(format!(
                "{server_id}: entry missing from config"
            ))),
        }
    }

    fn install_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError> {
        let marketplace = addon
            .marketplace()
            .ok_or_else(|| KedvioError::Other("addon missing marketplace".into()))?;
        let status = std::process::Command::new("codex")
            .args(["plugin", "add", marketplace])
            .status();
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(KedvioError::Other(format!(
                "codex plugin add failed: {}",
                addon.name
            ))),
            Err(e) => Err(KedvioError::Other(format!(
                "failed to run codex plugin add: {e}"
            ))),
        }
    }

    fn remove_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError> {
        let status = std::process::Command::new("codex")
            .args(["plugin", "remove", &addon.id])
            .status();
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(KedvioError::Other(format!(
                "codex plugin remove failed: {}",
                addon.name
            ))),
            Err(e) => Err(KedvioError::Other(format!(
                "failed to run codex plugin remove: {e}"
            ))),
        }
    }

    fn install_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Err(KedvioError::Other("Codex does not support hooks".into()))
    }

    fn remove_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Ok(())
    }

    fn write_managed_instructions(&self, body: &str) -> Result<(), KedvioError> {
        let path = self.instructions_path();
        let mut content = match std::fs::read_to_string(&path) {
            Ok(c) => Self::strip_managed_block(&c),
            Err(_) => String::new(),
        };

        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(MANAGED_BEGIN);
        content.push('\n');
        if !body.ends_with('\n') {
            content.push_str(body);
            content.push('\n');
        } else {
            content.push_str(body);
        }
        content.push_str(MANAGED_END);
        content.push('\n');

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::config::atomic_write(&path, content.as_bytes())?;
        Ok(())
    }

    fn read_managed_instructions(&self) -> Option<String> {
        let content = std::fs::read_to_string(self.instructions_path()).ok()?;
        let start_marker = content.find(MANAGED_BEGIN_PREFIX)?;
        let start_closing = content[start_marker..].find("-->")?;
        let body_start = start_marker + start_closing + 3;
        let end_marker = content[body_start..].find(MANAGED_END_PREFIX)?;
        let inner = &content[body_start..body_start + end_marker];
        Some(inner.trim().to_string())
    }

    fn remove_managed_instructions(&self) -> Result<(), KedvioError> {
        let path = self.instructions_path();
        if !path.exists() {
            return Ok(());
        }
        let content = std::fs::read_to_string(&path)?;
        let stripped = Self::strip_managed_block(&content);
        if stripped.trim().is_empty() {
            std::fs::remove_file(&path)?;
        } else {
            crate::config::atomic_write(&path, stripped.as_bytes())?;
        }
        Ok(())
    }
}
