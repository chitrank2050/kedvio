//! Claude Code adapter: reads/writes `~/.claude.json` and `~/.claude/settings.json`.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::detection::detect_claude_code;
use super::{
    Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon, PluginState, native_plugin,
};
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
        super::folders::path(&self.home, ".claude.json")
    }

    fn settings_path(&self) -> PathBuf {
        super::folders::path(&self.home, ".claude/settings.json")
    }

    fn instructions_path(&self) -> PathBuf {
        super::folders::path(&self.home, ".claude/CLAUDE.md")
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
                        let before = crate::config::contents(&self.config_path())?;
                        if self.read_mcp_entry(server_id)?.as_ref() == Some(entry) {
                            if let Some(old) = previous.as_ref() {
                                self.write_once(server_id, old)?;
                            } else {
                                self.do_remove(server_id, before.as_deref())?;
                            }
                            if let Some(old) = previous_receipt.as_ref() {
                                self.save_receipt(server_id, old)?;
                            } else {
                                self.delete_receipt(server_id);
                            }
                        }
                        return Err(error);
                    }
                    self.clear_mcp_disablement(server_id)?;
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
        if server_id == "context7" {
            super::context7_guidance::remove(&self.home, &self.receipts_dir, self.id())?;
        }
        crate::config::retry_on_race(|| {
            let before = crate::config::contents(&self.config_path())?;
            if super::entry_is_ours(&self.receipt_path(server_id), || {
                self.read_mcp_entry(server_id)
            })? {
                self.do_remove(server_id, before.as_deref())?;
                self.delete_receipt(server_id);
            } else {
                tracing::info!("{server_id}: no unchanged entry of Kedvio's, leaving it");
            }
            Ok(())
        })
    }

    fn mcp_record(&self, server_id: &str) -> Option<PathBuf> {
        Some(self.receipt_path(server_id)).filter(|path| path.exists())
    }

    fn disable_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError> {
        let present = self.read_mcp_entry(server_id)?.is_some();
        self.remove_mcp_entry(server_id)?;
        if self.read_mcp_entry(server_id)?.is_none() {
            let backup = self.backup_path(server_id);
            super::mcp_disabled::record(
                &self.receipts_dir,
                self.id(),
                server_id,
                &backup,
                present,
            )?;
        }
        Ok(())
    }

    fn clear_mcp_disablement(&self, server_id: &str) -> Result<(), KedvioError> {
        super::mcp_disabled::clear(
            &self.receipts_dir,
            self.id(),
            server_id,
            &self.backup_path(server_id),
        )
    }

    fn is_mcp_disabled(&self, server_id: &str) -> Result<bool, KedvioError> {
        Ok(self.read_mcp_entry(server_id)?.is_none()
            && super::mcp_disabled::recorded(&self.receipts_dir, self.id(), server_id)?)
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

    fn plugin_state(&self, plugin_ref: &str) -> Result<PluginState, KedvioError> {
        native_plugin::claude_state(&self.home, plugin_ref)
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

    fn hook_state(&self, hook: &HookSpec) -> Result<crate::config::hooks::HookState, KedvioError> {
        crate::config::hooks::state(&self.hook_file(hook))
    }

    fn write_managed_instructions(&self, body: &str) -> Result<(), KedvioError> {
        super::instructions::write_managed_file(&self.instructions_path(), body)
    }

    fn read_managed_instructions(&self) -> Option<String> {
        let content = std::fs::read_to_string(self.instructions_path()).ok()?;
        super::instructions::read_managed_instructions(&content)
    }

    fn remove_managed_instructions(&self) -> Result<(), KedvioError> {
        super::instructions::remove_managed_file(&self.instructions_path())
    }
}

impl ClaudeCodeAdapter {
    fn write_once(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let before = crate::config::contents(&self.config_path())?;
        let (mut config, indent) = self.read_config()?;
        // Anything else there is the user's, and replacing it would lose it.
        let invalid = |what: &str| {
            KedvioError::InvalidConfig(format!(
                "{}: {what} must be an object",
                self.config_path().display()
            ))
        };
        let servers_map = config
            .as_object_mut()
            .ok_or_else(|| invalid("the file"))?
            .entry("mcpServers")
            .or_insert_with(|| json!({}));
        if !servers_map.is_object() {
            return Err(invalid("mcpServers"));
        }

        let live_exists = servers_map.get(server_id).is_some();
        let skip = match self.load_receipt(server_id) {
            Some(r) => live_exists && servers_map[server_id] != serde_json::to_value(&r)?,
            None => live_exists,
        };
        if skip {
            tracing::info!("{server_id}: entry exists and was not installed by kedvio, leaving it");
            return Ok(());
        }

        let mut entry_value = serde_json::to_value(entry)?;
        // Switching a server off removes it; the copy made then has what the user had added.
        if !live_exists && self.is_mcp_disabled(server_id)? {
            let before =
                json::read_json(&super::mcp_disabled::before(&self.backup_path(server_id)))
                    .ok()
                    .flatten();
            let before = before.map(|(config, _)| config["mcpServers"][server_id].clone());
            if let (Some(Value::Object(before)), Some(ours)) = (before, entry_value.as_object_mut())
            {
                for (key, value) in before {
                    if !["args", "base_args", "command", "env", "env_var"].contains(&key.as_str()) {
                        ours.insert(key, value);
                    }
                }
            }
        }
        ensure_object(servers_map).insert(server_id.to_string(), entry_value);

        crate::config::replace(
            "claude",
            &self.config_path(),
            before.as_deref(),
            json::render_change(before.as_deref(), &config, indent).as_bytes(),
            &self.backup_path(server_id),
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
    fn do_remove(&self, server_id: &str, before: Option<&[u8]>) -> Result<(), KedvioError> {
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
        crate::config::replace(
            "claude",
            &self.config_path(),
            before,
            json::render_change(before, &config, indent).as_bytes(),
            &self.backup_path(server_id),
        )
    }

    /// Register a command hook using Claude Code's nested matcher schema.
    fn write_hook_entry(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        self.mutate_hook(hook, true)
    }

    fn mutate_hook(&self, hook: &HookSpec, install: bool) -> Result<(), KedvioError> {
        crate::config::hooks::mutate(&self.hook_file(hook), hook, install)
    }

    /// Claude Code's settings file with Kedvio's receipt and backup for `hook`.
    pub(crate) fn hook_file(&self, hook: &HookSpec) -> crate::config::hooks::HookFile<'static> {
        crate::config::hooks::HookFile {
            client: "claude",
            path: self.settings_path(),
            receipt: self.receipt_path(&format!("hook_{}", hook.id)),
            backup: self.backup_path(&format!("hook_{}", hook.id)),
            events: &["PreToolUse", "PostToolUse", "PostToolUseFailure"],
        }
    }
}
