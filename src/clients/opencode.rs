//! OpenCode adapter: reads/writes `~/.config/opencode/opencode.json` and `~/.config/opencode/AGENTS.md`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::detection::detect_opencode;
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::catalog::schema::McpEntry;
use crate::config::json;
use crate::core::error::KedvioError;

/// Default JavaScript source code for the OpenCode output optimizer plugin.
pub const OPENCODE_OPTIMIZER_PLUGIN_JS: &str = r#"// Kedvio OpenCode Output Optimizer Plugin
// Automatically compacts uniform JSON arrays into TOON tabular format and folds repeated lines.

function tryToonEncode(text) {
  if (typeof text !== "string" || text.length < 30 || text.length > 256 * 1024) return null;
  const trimmed = text.trimStart();
  if (!trimmed.startsWith("[") && !trimmed.startsWith("{")) return null;
  if (typeof KEDVIO_MANAGED_BIN !== "string") return null;
  try {
    const { spawnSync } = require("child_process");
    const result = spawnSync(KEDVIO_MANAGED_BIN, ["encode-toon"], {
      input: text, encoding: "utf8", timeout: 250, maxBuffer: 512 * 1024,
      stdio: ["pipe", "pipe", "ignore"],
    });
    if (result.error || result.status !== 0 || !result.stdout) return null;
    const encoded = JSON.parse(result.stdout);
    if (typeof encoded.formatted !== "string" || !Number.isSafeInteger(encoded.record_count)) return null;
    return { formatted: encoded.formatted, count: encoded.record_count };
  } catch (_) {
    return null;
  }
}

function foldRepeatedLines(text) {
  if (!text || typeof text !== "string" || text.includes("\r")) {
    return { text, count: 0 };
  }
  const lines = text.split(/(?<=\n)/);
  if (lines.length <= 1) return { text, count: 0 };

  let output = "";
  let totalFoldedLines = 0;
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
  return { text: output, count: totalFoldedLines };
}

function optimizeOutput(text, toolName) {
  // About the Claude Code hook's limit: larger output is passed on, never copied to disk.
  if (!text || typeof text !== "string" || text.length > 256 * 1024) return text;
  const toon = tryToonEncode(text);
  let candidate = null;
  let isToon = false;
  let recordCount = 0;
  let foldedLines = 0;

  if (toon && toon.formatted.length < text.length) {
    candidate = toon.formatted;
    isToon = true;
    recordCount = toon.count;
  } else {
    const folded = foldRepeatedLines(text);
    if (folded.text.length < text.length && folded.count > 0) {
      candidate = folded.text;
      foldedLines = folded.count;
    }
  }

  if (!candidate || candidate.length >= text.length) {
    return text;
  }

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
      byte_count: text.length,
      line_count: text.split("\n").length,
      created_at: new Date().toISOString(),
      client: "opencode",
      command: toolName || undefined
    };
    fs.writeFileSync(metaPath, JSON.stringify(meta, null, 2), { mode: 0o600 });
    if (typeof KEDVIO_MANAGED_BIN === "string") {
      try {
        // Clears originals past Kedvio's limits at most hourly, as the Claude Code hook does.
        let sinceCleanup = Infinity;
        try { sinceCleanup = Date.now() - fs.statSync(path.join(baseDir, "artifacts.pruned")).mtimeMs; } catch (_) {}
        if (sinceCleanup < 0 || sinceCleanup >= 3600 * 1000) {
          require("child_process").spawn(KEDVIO_MANAGED_BIN, ["artifacts", "prune", "--if-due"], {
            detached: true, stdio: "ignore", env: { ...process.env, KEDVIO_ROOT: baseDir },
          }).on("error", () => {}).unref();
        }
      } catch (_) {}
    }
    const shortId = id.slice(0, 12);
    const savedBytes = text.length - candidate.length;
    const savedKb = (savedBytes / 1024).toFixed(1);
    const breadcrumb = isToon
      ? `\n\n[Kedvio: TOON-compacted ${recordCount} records (saved ${savedKb} KB). Retrieve full output with 'kedvio expand ${shortId}' or inspect ${logPath}]`
      : `\n\n[Kedvio: Folded ${foldedLines} lines (saved ${savedKb} KB). Retrieve full output with 'kedvio expand ${shortId}' or inspect ${logPath}]`;
    if (candidate.length + breadcrumb.length < text.length) {
      candidate += breadcrumb;
    }

    const metricsSetting = path.join(baseDir, "metrics.enabled");
    if (fs.existsSync(metricsSetting)) {
      try {
        const { spawn } = require("child_process");
        const category = isToon ? "toon" : "shell";
        const kedvioBin = process.env.KEDVIO_METRICS_BIN || "kedvio";
        const child = spawn(
          kedvioBin,
          [
            "metrics-record",
            "--source", "optimizer",
            "--tool", toolName || "opencode",
            "--client", "opencode",
            "--category", category,
            "--input-bytes", String(text.length),
            "--output-bytes", String(candidate.length),
          ],
          {
            detached: true,
            stdio: "ignore",
            env: { ...process.env, KEDVIO_ROOT: baseDir },
          }
        );
        child.unref();
      } catch (_) {}
    }

    return candidate;
  } catch (_) {
    return text;
  }
}

export const KedvioOutputOptimizer = async () => {
  return {
    name: "kedvio-output-optimizer",
    "tool.execute.after": async (input, output) => {
      if (!output) return;
      const toolName = input?.tool || input?.name;
      if (typeof output.output === "string") {
        output.output = optimizeOutput(output.output, toolName);
      }
      if (typeof output.stdout === "string") {
        output.stdout = optimizeOutput(output.stdout, toolName);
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

    pub(crate) fn parse_opencode_entry(
        raw: &Value,
        server_id: &str,
    ) -> Result<McpEntry, KedvioError> {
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

        let mut entry_value = Self::serialize_opencode_entry(entry);
        // Authentication and repair must not enable a user-disabled server.
        if servers_map
            .get(server_id)
            .and_then(|v| v.get("enabled"))
            .and_then(Value::as_bool)
            == Some(false)
        {
            entry_value["enabled"] = Value::Bool(false);
        }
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
                    client: "opencode".into(),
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
                        tracing::info!("opencode: config race detected, retrying");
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

    /// OpenCode keeps a switched-off server in its own config as `enabled: false`.
    fn mcp_switched_off(&self, server_id: &str) -> Result<bool, KedvioError> {
        Ok(self.is_mcp_disabled(server_id)? || self.is_mcp_enabled(server_id)? == Some(false))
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
        let recorded = std::fs::read(self.plugin_receipt_path(&addon.id))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PluginAddon>(&bytes).ok())
            .and_then(|written| written.plugin_ref);
        let ours = recorded
            .as_deref()
            .or(addon.plugin_ref.as_deref())
            .unwrap_or(OPENCODE_OPTIMIZER_PLUGIN_JS);
        match std::fs::read(&plugin_file) {
            // An edited plugin belongs to the user.
            Ok(source) if source != ours.as_bytes() => return Ok(()),
            Ok(_) => std::fs::remove_file(&plugin_file)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        self.delete_plugin_receipt(&addon.id);
        Ok(())
    }

    fn install_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Err(KedvioError::UnsupportedOperation {
            client: "OpenCode".into(),
            operation: "lifecycle hooks".into(),
        })
    }

    fn remove_hook(&self, _hook: &HookSpec) -> Result<(), KedvioError> {
        Ok(())
    }

    fn instructions_file_path(&self) -> Option<PathBuf> {
        Some(self.instructions_path())
    }

    fn write_tool_instructions(&self, tool: &str, body: &str) -> Result<(), KedvioError> {
        super::instructions::edit_tool_file(&self.instructions_path(), tool, body, false)
    }

    fn remove_tool_instructions(&self, tool: &str, expected: &str) -> Result<(), KedvioError> {
        super::instructions::edit_tool_file(&self.instructions_path(), tool, expected, true)
    }

    fn write_managed_instructions(&self, body: &str) -> Result<(), KedvioError> {
        let path = self.instructions_path();
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let content = super::instructions::insert_or_update_managed_instructions(&existing, body);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::config::atomic_write(&path, content.as_bytes())?;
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
            crate::config::atomic_write(&path, stripped.as_bytes())?;
        }
        Ok(())
    }
}
