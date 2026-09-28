//! Claude Desktop adapter: reads/writes `~/Library/Application Support/Claude/claude_desktop_config.json`.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::detection::detect_claude_desktop;
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::catalog::schema::McpEntry;
use crate::config::json;
use crate::core::error::KedvioError;

/// Normalize a raw mcpServers value, handling legacy string-encoded JSON entries.
fn normalize_mcp_entry(raw: &Value, server_id: &str) -> Result<Value, KedvioError> {
    if let Some(s) = raw.as_str() {
        serde_json::from_str(s).map_err(|e| {
            KedvioError::InvalidConfig(format!(
                "mcpServers.{server_id}: legacy string entry is not valid JSON: {e}"
            ))
        })
    } else {
        Ok(raw.clone())
    }
}

/// Return a mutable reference to the object inside `value`, replacing it with an
/// empty object if the current value is not an object.
fn ensure_object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    value
        .as_object_mut()
        .unwrap_or_else(|| unreachable!("just made it an object"))
}

/// Adapter for the Claude Desktop client.
#[derive(Debug, Clone)]
pub struct ClaudeDesktopAdapter {
    home: PathBuf,
    receipts_dir: PathBuf,
}

impl ClaudeDesktopAdapter {
    /// Creates a Claude Desktop adapter for the given home directory and receipts store.
    pub fn new(home: PathBuf, receipts_dir: PathBuf) -> Self {
        Self { home, receipts_dir }
    }

    fn config_path(&self) -> PathBuf {
        self.home
            .join("Library/Application Support/Claude/claude_desktop_config.json")
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join("claude_desktop_backups")
            .join(format!("{name}.json.bak"))
    }

    fn receipt_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join(format!("claude_desktop_{name}.json"))
    }

    fn read_config(&self) -> Result<(Value, usize), KedvioError> {
        let path = self.config_path();
        match json::read_json(&path)? {
            Some((value, indent)) => Ok((value, indent)),
            None => Ok((json!({}), 2)),
        }
    }

    fn load_receipt(&self, name: &str) -> Option<McpEntry> {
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

    fn write_once(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let (mut config, indent) = self.read_config()?;

        if !config.is_object() {
            config = json!({});
        }
        let obj = ensure_object(&mut config);
        let servers_map = obj
            .entry("mcpServers")
            .or_insert_with(|| Value::Object(Map::new()));
        ensure_object(servers_map);

        let live_exists = servers_map.get(server_id).is_some();
        let skip = match self.load_receipt(server_id) {
            Some(r) => live_exists && servers_map[server_id] != serde_json::to_value(&r)?,
            None => live_exists,
        };
        if skip {
            tracing::info!("{server_id}: entry exists and was not installed by kedvio, leaving it");
            return Ok(());
        }

        let entry_value = serde_json::to_value(entry)?;
        ensure_object(servers_map).insert(server_id.to_string(), entry_value);

        json::write_json(
            &self.config_path(),
            &config,
            indent,
            Some(&self.backup_path(server_id)),
        )?;

        let verify = self.read_mcp_entry(server_id)?;
        if verify.as_ref() != Some(entry) {
            return Err(KedvioError::ConfigRace {
                client: "claude_desktop".into(),
            });
        }

        self.save_receipt(server_id, entry)?;
        Ok(())
    }

    fn do_remove(&self, server_id: &str) -> Result<(), KedvioError> {
        let (mut config, indent) = self.read_config()?;
        if !config.is_object() {
            return Ok(());
        }
        let obj = ensure_object(&mut config);
        if let Some(servers) = obj.get_mut("mcpServers").and_then(|v| v.as_object_mut()) {
            servers.remove(server_id);
            if servers.is_empty() {
                obj.remove("mcpServers");
            }
        }
        json::write_json(
            &self.config_path(),
            &config,
            indent,
            Some(&self.backup_path(server_id)),
        )
    }
}

impl ClientAdapter for ClaudeDesktopAdapter {
    fn managed_files(&self) -> Vec<PathBuf> {
        vec![self.config_path()]
    }

    fn id(&self) -> &str {
        "claude_desktop"
    }

    fn name(&self) -> &str {
        "Claude Desktop"
    }

    fn detect(&self) -> Option<DetectedClient> {
        detect_claude_desktop()
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::Mcp]
    }

    fn read_mcp_entry(&self, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
        let (config, _) = self.read_config()?;
        let Some(servers) = config.get("mcpServers").and_then(|v| v.as_object()) else {
            return Ok(None);
        };
        let Some(raw) = servers.get(server_id) else {
            return Ok(None);
        };
        let normalized = normalize_mcp_entry(raw, server_id)?;
        let entry = serde_json::from_value(normalized)
            .map_err(|e| KedvioError::InvalidConfig(format!("mcpServers.{server_id}: {e}")))?;
        Ok(Some(entry))
    }

    fn write_mcp_entry(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            if attempt > 2 {
                return Err(KedvioError::ConfigRace {
                    client: "claude_desktop".into(),
                });
            }
            match self.write_once(server_id, entry) {
                Ok(()) => return Ok(()),
                Err(e) => match e {
                    KedvioError::ConfigRace { .. } => {
                        tracing::info!("claude_desktop: config race detected, retrying");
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

    fn install_plugin(&self, _addon: &PluginAddon) -> Result<(), KedvioError> {
        Err(KedvioError::UnsupportedOperation {
            client: "Claude Desktop".into(),
            operation: "plugins".into(),
        })
    }

    fn remove_plugin(&self, _addon: &PluginAddon) -> Result<(), KedvioError> {
        Ok(())
    }

    fn install_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Err(KedvioError::UnsupportedOperation {
            client: "Claude Desktop".into(),
            operation: "hooks".into(),
        })
    }

    fn remove_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Ok(())
    }

    fn write_managed_instructions(&self, _body: &str) -> Result<(), KedvioError> {
        Err(KedvioError::UnsupportedOperation {
            client: "Claude Desktop".into(),
            operation: "instructions".into(),
        })
    }

    fn read_managed_instructions(&self) -> Option<String> {
        None
    }

    fn remove_managed_instructions(&self) -> Result<(), KedvioError> {
        Ok(())
    }
}
