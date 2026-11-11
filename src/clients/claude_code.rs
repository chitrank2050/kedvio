//! Claude Code adapter: reads/writes `~/.claude.json` and `~/.claude/settings.json`.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::detection::detect_claude_code;
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::catalog::schema::McpEntry;
use crate::config::json;
use crate::core::error::KedvioError;

/// Normalize a raw mcpServers value, handling the legacy string-encoded form.
pub(crate) fn normalize_mcp_entry(raw: &Value, server_id: &str) -> Result<Value, KedvioError> {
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

/// Adapter for the Claude Code client.
#[derive(Debug, Clone)]
pub struct ClaudeCodeAdapter {
    home: PathBuf,
    receipts_dir: PathBuf,
}

impl ClaudeCodeAdapter {
    /// Creates an adapter for the given home directory.
    pub fn new(home: PathBuf, receipts_dir: PathBuf) -> Self {
        Self { home, receipts_dir }
    }

    fn config_path(&self) -> PathBuf {
        self.home.join(".claude.json")
    }

    fn settings_path(&self) -> PathBuf {
        self.home.join(".claude/settings.json")
    }

    fn instructions_path(&self) -> PathBuf {
        self.home.join(".claude/CLAUDE.md")
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join("claude_code_backups")
            .join(format!("{name}.json.bak"))
    }

    fn receipt_path(&self, name: &str) -> PathBuf {
        self.receipts_dir.join(format!("claude_code_{name}.json"))
    }

    fn read_config(&self) -> Result<(Value, usize), KedvioError> {
        let path = self.config_path();
        match json::read_json(&path)? {
            Some((value, indent)) => Ok((value, indent)),
            None => Ok((json!({}), 2)),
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
        std::fs::write(&path, text)?;
        Ok(())
    }

    fn delete_receipt(&self, name: &str) {
        let path = self.receipt_path(name);
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

impl ClientAdapter for ClaudeCodeAdapter {
    fn compact_configuration(
        &self,
        receipts: &std::path::Path,
        compact: Option<bool>,
    ) -> Result<usize, KedvioError> {
        crate::config::compaction::run(&self.config_path(), receipts, self.id(), compact)
    }

    fn managed_files(&self) -> Vec<PathBuf> {
        vec![
            self.config_path(),
            self.settings_path(),
            self.instructions_path(),
        ]
    }

    fn id(&self) -> &str {
        "claude"
    }

    fn name(&self) -> &str {
        "Claude Code CLI"
    }

    fn detect(&self) -> Option<DetectedClient> {
        detect_claude_code()
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Hook,
            Capability::Instructions,
        ]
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
        if server_id == "context7" {
            super::context7_guidance::validate(&self.home, &self.receipts_dir, self.id())?;
        }
        let previous = self.read_mcp_entry(server_id)?;
        let previous_receipt = self.load_receipt(server_id);
        let mut attempt = 0;
        loop {
            attempt += 1;
            if attempt > 2 {
                return Err(KedvioError::ConfigRace {
                    client: "claude".into(),
                });
            }
            match self.write_once(server_id, entry) {
                Ok(()) => {
                    if let Err(error) = self.sync_mcp_guidance(server_id) {
                        if self.read_mcp_entry(server_id)?.as_ref() == Some(entry) {
                            if let Some(old) = previous.as_ref() {
                                self.write_once(server_id, old)?;
                            } else {
                                self.do_remove(server_id)?;
                            }
                            if let Some(old) = previous_receipt.as_ref() {
                                self.save_receipt(server_id, old)?;
                            } else {
                                self.delete_receipt(server_id);
                            }
                        }
                        return Err(error);
                    }
                    return Ok(());
                }
                Err(e) => match e {
                    KedvioError::ConfigRace { .. } => {
                        tracing::info!("claude: config race detected, retrying");
                    }
                    other => return Err(other),
                },
            }
        }
    }

    fn sync_mcp_guidance(&self, server_id: &str) -> Result<(), KedvioError> {
        if server_id == "context7" {
            super::context7_guidance::sync(&self.home, &self.receipts_dir, self.id())?;
        }
        Ok(())
    }

    fn verify_mcp_guidance(&self, server_id: &str) -> Result<bool, KedvioError> {
        if server_id == "context7" {
            super::context7_guidance::ready(&self.home, self.id())
        } else {
            Ok(true)
        }
    }

    fn remove_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError> {
        let live = self.read_mcp_entry(server_id)?;
        if server_id == "context7" {
            super::context7_guidance::remove(&self.home, &self.receipts_dir, self.id())?;
        }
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
        let plugin_ref = addon
            .plugin_ref()
            .ok_or_else(|| KedvioError::Other("addon missing plugin_ref".into()))?;
        let status = std::process::Command::new("claude")
            .args(["plugin", "install", marketplace, "--plugin-ref", plugin_ref])
            .status();
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(_) => Err(KedvioError::Other(format!(
                "claude plugin install failed: {}",
                addon.name
            ))),
            Err(e) => Err(KedvioError::Other(format!(
                "failed to run claude plugin install: {e}"
            ))),
        }
    }

    fn remove_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError> {
        let marketplace = addon
            .marketplace()
            .ok_or_else(|| KedvioError::Other(format!("{}: missing marketplace", addon.id)))?;
        let _ = std::process::Command::new("claude")
            .args(["plugin", "remove", marketplace])
            .status();
        Ok(())
    }

    fn remove_plugin_with_executable(
        &self,
        addon: &PluginAddon,
        executable: &std::path::Path,
        should_stop: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Result<(), KedvioError> {
        super::native_plugin::remove(
            &self.home,
            &self.receipts_dir,
            self.id(),
            addon,
            executable,
            should_stop,
        )
    }

    fn install_hook(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        self.write_hook_entry(hook)
    }

    fn remove_hook(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        self.mutate_hook(hook, false)
    }

    fn write_managed_instructions(&self, body: &str) -> Result<(), KedvioError> {
        let path = self.instructions_path();
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let content = super::instructions::insert_or_update_managed_instructions(&existing, body);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content)?;
        Ok(())
    }

    fn read_managed_instructions(&self) -> Option<String> {
        let content = std::fs::read_to_string(self.instructions_path()).ok()?;
        super::instructions::read_managed_instructions(&content)
    }

    fn remove_managed_instructions(&self) -> Result<(), KedvioError> {
        let path = self.instructions_path();
        if !path.exists() {
            return Ok(());
        }
        let content = std::fs::read_to_string(&path)?;
        let stripped = super::instructions::strip_managed_block(&content);
        if stripped.trim().is_empty() {
            std::fs::remove_file(&path)?;
        } else {
            std::fs::write(&path, stripped)?;
        }
        Ok(())
    }
}

impl ClaudeCodeAdapter {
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
                client: "claude".into(),
            });
        }

        self.save_receipt(server_id, entry)?;
        Ok(())
    }

    /// Internal: remove the mcpServers entry and rewrite config.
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

    /// Register a command hook using Claude Code's nested matcher schema.
    fn write_hook_entry(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        self.mutate_hook(hook, true)
    }

    fn mutate_hook(&self, hook: &HookSpec, install: bool) -> Result<(), KedvioError> {
        if !matches!(hook.event.as_str(), "PreToolUse" | "PostToolUse") {
            return Err(KedvioError::InvalidConfig(format!(
                "unsupported Claude hook event '{}'",
                hook.event
            )));
        }
        let path = self.settings_path();
        let receipt_path = self.receipt_path(&format!("hook_{}", hook.id));
        let receipt = json::read_json(&receipt_path)?.map(|(value, _)| {
            if value.get("entry").is_some() {
                (
                    value["event"].as_str().unwrap_or("PreToolUse").to_string(),
                    value["entry"].clone(),
                )
            } else {
                ("PreToolUse".to_string(), value)
            }
        });
        if !install && !path.exists() {
            if receipt_path.exists() {
                std::fs::remove_file(receipt_path)?;
            }
            return Ok(());
        }
        let mut command_hook = json!({"type": "command", "command": hook.command});
        if let Some(timeout) = hook.timeout {
            command_hook["timeout"] = json!(timeout);
        }
        let desired = json!({"matcher": hook.matcher, "hooks": [command_hook]});
        for _ in 0..3 {
            let (mut settings, indent) = json::read_json(&path)?.unwrap_or((json!({}), 2));
            let obj = settings.as_object_mut().ok_or_else(|| {
                KedvioError::InvalidConfig("Claude settings must be an object".into())
            })?;
            if !install && receipt.is_none() {
                return Ok(());
            }
            let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
            let hooks = hooks.as_object_mut().ok_or_else(|| {
                KedvioError::InvalidConfig("Claude hooks must be an object".into())
            })?;
            if let Some((old_event, old_entry)) = &receipt {
                if !remove_hook_entry(hooks, old_event, old_entry) {
                    // A removed or customized registration no longer belongs to us.
                    return Ok(());
                }
            }
            if install {
                let entries = hooks
                    .entry(&hook.event)
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .ok_or_else(|| {
                        KedvioError::InvalidConfig(format!(
                            "Claude {} must be an array",
                            hook.event
                        ))
                    })?;
                if !entries.contains(&desired) {
                    entries.push(desired.clone());
                }
            }
            json::write_json(
                &path,
                &settings,
                indent,
                Some(&self.backup_path(&format!("hook_{}", hook.id))),
            )?;
            if json::read_json(&path)?.map(|(value, _)| value) != Some(settings) {
                continue;
            }
            if install {
                json::write_json(
                    &receipt_path,
                    &json!({"event": hook.event, "entry": desired}),
                    2,
                    None,
                )?;
            } else if receipt_path.exists() {
                std::fs::remove_file(&receipt_path)?;
            }
            return Ok(());
        }
        Err(KedvioError::ConfigRace {
            client: "claude".into(),
        })
    }
}

fn remove_hook_entry(hooks: &mut Map<String, Value>, event: &str, entry: &Value) -> bool {
    let mut removed = false;
    let mut event_empty = false;
    if let Some(entries) = hooks.get_mut(event).and_then(Value::as_array_mut) {
        if let Some(index) = entries.iter().position(|candidate| candidate == entry) {
            entries.remove(index);
            removed = true;
            event_empty = entries.is_empty();
        }
    }
    if event_empty {
        hooks.remove(event);
    }
    removed
}
