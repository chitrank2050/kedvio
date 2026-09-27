//! OpenCode adapter: reads/writes `~/.config/opencode/opencode.json` and `~/.config/opencode/AGENTS.md`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::detection::detect_opencode;
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::catalog::schema::McpEntry;
use crate::config::json;
use crate::core::error::KedvioError;

const MANAGED_BEGIN_PREFIX: &str = "<!-- BEGIN KEDVIO MANAGED";
const MANAGED_END_PREFIX: &str = "<!-- END KEDVIO MANAGED";
const MANAGED_BEGIN: &str = "<!-- BEGIN KEDVIO MANAGED -->";
const MANAGED_END: &str = "<!-- END KEDVIO MANAGED -->";

/// Default JavaScript source code for the OpenCode output optimizer plugin.
pub const OPENCODE_OPTIMIZER_PLUGIN_JS: &str = r#"// Kedvio OpenCode Output Optimizer Plugin
// Automatically folds consecutive repetitive output lines and stores artifacts for reversible retrieval.

function foldRepeatedLines(text, toolName) {
  if (!text || typeof text !== "string" || text.includes("\r")) {
    return text;
  }
  const lines = text.split(/(?<=\n)/);
  if (lines.length <= 1) return text;

  let output = "";
  let totalFoldedLines = 0;
  const originalBytes = text.length;
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    let repeated = 1;
    while (i + 1 < lines.length && lines[i + 1] === line) {
      repeated++;
      i++;
    }
    const chunkBytes = line.length * repeated;
    if (repeated > 1) {
      const hasNewline = line.endsWith("\n");
      const content = hasNewline ? line.slice(0, -1) : line;
      const folded = `${content} [repeated ${repeated} times]${hasNewline ? "\n" : ""}`;
      if (folded.length < chunkBytes) {
        output += folded;
        totalFoldedLines += (repeated - 1);
      } else {
        output += line.repeat(repeated);
      }
    } else {
      output += line;
    }
    i++;
  }

  if (output.length < originalBytes && totalFoldedLines > 0) {
    const savedBytes = originalBytes - output.length;
    const savedKb = (savedBytes / 1024).toFixed(1);
    try {
      const fs = require("fs");
      const path = require("path");
      const os = require("os");
      const crypto = require("crypto");
      const id = crypto.createHash("sha256").update(text).digest("hex");
      const baseDir = process.env.KEDVIO_ROOT || path.join(os.homedir(), "Library", "Application Support", "Kedvio");
      const artifactsDir = path.join(baseDir, "artifacts");
      fs.mkdirSync(artifactsDir, { recursive: true });
      const logPath = path.join(artifactsDir, `${id}.log`);
      const metaPath = path.join(artifactsDir, `${id}.meta.json`);
      fs.writeFileSync(logPath, text, { mode: 0o600 });
      const meta = {
        id: id,
        byte_count: originalBytes,
        line_count: lines.length,
        created_at: new Date().toISOString(),
        client: "opencode",
        command: toolName || undefined
      };
      fs.writeFileSync(metaPath, JSON.stringify(meta, null, 2), { mode: 0o600 });
      const shortId = id.slice(0, 12);
      const breadcrumb = `\n\n[Kedvio: Folded ${totalFoldedLines} lines (saved ${savedKb} KB). Retrieve full output with 'kedvio expand ${shortId}' or inspect ${logPath}]`;
      if (output.length + breadcrumb.length < originalBytes) {
        output += breadcrumb;
      }
    } catch (_) {
      // Fail-open: if artifact storage is unavailable, return folded text
    }
  }

  return output;
}

export const KedvioOutputOptimizer = async () => {
  return {
    name: "kedvio-output-optimizer",
    "tool.execute.after": async (input, output) => {
      if (!output) return;
      const toolName = input?.tool || input?.name;
      if (typeof output.output === "string") {
        output.output = foldRepeatedLines(output.output, toolName);
      }
      if (typeof output.stdout === "string") {
        output.stdout = foldRepeatedLines(output.stdout, toolName);
      }
    },
  };
};

export default KedvioOutputOptimizer;
"#;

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

/// Adapter for the OpenCode AI coding client.
#[derive(Debug, Clone)]
pub struct OpenCodeAdapter {
    home: PathBuf,
    receipts_dir: PathBuf,
}

impl OpenCodeAdapter {
    /// Creates an OpenCode adapter for the given home directory and receipts store.
    pub fn new(home: PathBuf, receipts_dir: PathBuf) -> Self {
        Self { home, receipts_dir }
    }

    fn config_path(&self) -> PathBuf {
        self.home.join(".config/opencode/opencode.json")
    }

    fn instructions_path(&self) -> PathBuf {
        self.home.join(".config/opencode/AGENTS.md")
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join("opencode_backups")
            .join(format!("{name}.json.bak"))
    }

    fn receipt_path(&self, name: &str) -> PathBuf {
        self.receipts_dir.join(format!("opencode_{name}.json"))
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
        crate::config::atomic_write(&path, text.as_bytes())?;
        Ok(())
    }

    fn delete_receipt(&self, name: &str) {
        let path = self.receipt_path(name);
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }

    /// Returns whether the MCP entry is active in `opencode.json`.
    pub fn is_mcp_enabled(&self, server_id: &str) -> Result<Option<bool>, KedvioError> {
        let (config, _) = self.read_config()?;
        let Some(servers) = config.get("mcp").and_then(|v| v.as_object()) else {
            return Ok(None);
        };
        let Some(raw) = servers.get(server_id) else {
            return Ok(None);
        };
        let enabled = raw.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
        Ok(Some(enabled))
    }

    /// Sets the `enabled` boolean on an existing MCP entry in `opencode.json`.
    pub fn set_mcp_enabled(&self, server_id: &str, enabled: bool) -> Result<bool, KedvioError> {
        let (mut config, indent) = self.read_config()?;
        let Some(obj) = config.as_object_mut() else {
            return Ok(false);
        };
        let Some(servers) = obj.get_mut("mcp").and_then(|v| v.as_object_mut()) else {
            return Ok(false);
        };
        let Some(entry_val) = servers.get_mut(server_id).and_then(|v| v.as_object_mut()) else {
            return Ok(false);
        };
        entry_val.insert("enabled".into(), Value::Bool(enabled));
        json::write_json(
            &self.config_path(),
            &config,
            indent,
            Some(&self.backup_path(server_id)),
        )?;
        Ok(true)
    }

    /// Returns the directory where OpenCode loads user plugins (`~/.config/opencode/plugins`).
    pub fn plugins_dir(&self) -> PathBuf {
        self.home.join(".config/opencode/plugins")
    }

    /// Returns the path to a plugin file (`~/.config/opencode/plugins/{id}.js`).
    pub fn plugin_path(&self, id: &str) -> PathBuf {
        self.plugins_dir().join(format!("{id}.js"))
    }

    fn plugin_receipt_path(&self, id: &str) -> PathBuf {
        self.receipts_dir.join(format!("opencode_plugin_{id}.json"))
    }

    fn save_plugin_receipt(&self, id: &str, addon: &PluginAddon) -> Result<(), KedvioError> {
        let path = self.plugin_receipt_path(id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string(addon)?;
        crate::config::atomic_write(&path, text.as_bytes())?;
        Ok(())
    }

    fn delete_plugin_receipt(&self, id: &str) {
        let path = self.plugin_receipt_path(id);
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

    fn serialize_opencode_entry(entry: &McpEntry) -> Value {
        let mut cmd_array = vec![Value::String(entry.command.clone())];
        for a in &entry.base_args {
            cmd_array.push(Value::String(a.clone()));
        }
        for a in &entry.args {
            cmd_array.push(Value::String(a.clone()));
        }

        let mut obj = Map::new();
        obj.insert("type".into(), Value::String("local".into()));
        obj.insert("command".into(), Value::Array(cmd_array));
        obj.insert("enabled".into(), Value::Bool(true));

        if !entry.env.is_empty() {
            let mut env_map = Map::new();
            for (k, v) in &entry.env {
                env_map.insert(k.clone(), Value::String(v.clone()));
            }
            obj.insert("environment".into(), Value::Object(env_map));
        }

        Value::Object(obj)
    }

    fn parse_opencode_entry(raw: &Value, server_id: &str) -> Result<McpEntry, KedvioError> {
        let obj = raw.as_object().ok_or_else(|| {
            KedvioError::InvalidConfig(format!("mcp.{server_id} is not an object"))
        })?;

        let (command, args) = if let Some(cmd_val) = obj.get("command") {
            if let Some(arr) = cmd_val.as_array() {
                if arr.is_empty() {
                    return Err(KedvioError::InvalidConfig(format!(
                        "mcp.{server_id} command array is empty"
                    )));
                }
                let cmd = arr[0].as_str().unwrap_or("").to_string();
                let rest = arr[1..]
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                (cmd, rest)
            } else if let Some(cmd_str) = cmd_val.as_str() {
                let rest = obj
                    .get("args")
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                (cmd_str.to_string(), rest)
            } else {
                return Err(KedvioError::InvalidConfig(format!(
                    "mcp.{server_id} has invalid command field"
                )));
            }
        } else {
            return Err(KedvioError::InvalidConfig(format!(
                "mcp.{server_id} missing command field"
            )));
        };

        let mut env = BTreeMap::new();
        let env_field = obj.get("environment").or_else(|| obj.get("env"));
        if let Some(env_val) = env_field.and_then(|v| v.as_object()) {
            for (k, v) in env_val {
                if let Some(s) = v.as_str() {
                    env.insert(k.clone(), s.to_string());
                }
            }
        }

        Ok(McpEntry {
            command,
            args,
            base_args: Vec::new(),
            env,
            env_var: None,
        })
    }

    fn write_once(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let (mut config, indent) = self.read_config()?;

        if !config.is_object() {
            config = json!({});
        }
        let obj = ensure_object(&mut config);
        let servers_map = obj
            .entry("mcp")
            .or_insert_with(|| Value::Object(Map::new()));
        ensure_object(servers_map);

        let live = self.read_mcp_entry(server_id)?;
        let skip = match self.load_receipt(server_id) {
            Some(r) => live.is_some() && live.as_ref() != Some(&r),
            None => live.is_some(),
        };
        if skip {
            tracing::info!("{server_id}: entry exists and was not installed by kedvio, leaving it");
            return Ok(());
        }

        let entry_value = Self::serialize_opencode_entry(entry);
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
                client: "opencode".into(),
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
        if let Some(servers) = obj.get_mut("mcp").and_then(|v| v.as_object_mut()) {
            servers.remove(server_id);
            if servers.is_empty() {
                obj.remove("mcp");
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

impl ClientAdapter for OpenCodeAdapter {
    fn managed_files(&self) -> Vec<PathBuf> {
        vec![
            self.config_path(),
            self.instructions_path(),
            self.plugins_dir(),
        ]
    }

    fn id(&self) -> &str {
        "opencode"
    }

    fn name(&self) -> &str {
        "OpenCode CLI"
    }

    fn detect(&self) -> Option<DetectedClient> {
        detect_opencode()
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Instructions,
        ]
    }

    fn read_mcp_entry(&self, server_id: &str) -> Result<Option<McpEntry>, KedvioError> {
        let (config, _) = self.read_config()?;
        let Some(servers) = config.get("mcp").and_then(|v| v.as_object()) else {
            return Ok(None);
        };
        let Some(raw) = servers.get(server_id) else {
            return Ok(None);
        };
        let entry = Self::parse_opencode_entry(raw, server_id)?;
        Ok(Some(entry))
    }

    fn write_mcp_entry(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            if attempt > 2 {
                return Err(KedvioError::ConfigRace {
                    client: "opencode".into(),
                });
            }
            match self.write_once(server_id, entry) {
                Ok(()) => return Ok(()),
                Err(e) => match e {
                    KedvioError::ConfigRace { .. } => {
                        tracing::info!("opencode: config race detected, retrying");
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
        let dir = self.plugins_dir();
        std::fs::create_dir_all(&dir)?;
        let plugin_file = self.plugin_path(&addon.id);
        let content = addon
            .plugin_ref
            .as_deref()
            .unwrap_or(OPENCODE_OPTIMIZER_PLUGIN_JS);
        crate::config::atomic_write(&plugin_file, content.as_bytes())?;
        self.save_plugin_receipt(&addon.id, addon)?;
        Ok(())
    }

    fn remove_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError> {
        let plugin_file = self.plugin_path(&addon.id);
        if plugin_file.exists() {
            let _ = std::fs::remove_file(&plugin_file);
        }
        self.delete_plugin_receipt(&addon.id);
        Ok(())
    }

    fn install_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Err(KedvioError::Other(
            "OpenCode does not support lifecycle hooks".into(),
        ))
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
