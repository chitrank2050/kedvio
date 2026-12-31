//! Explicit editor MCP adapters with syntax preservation and raw receipt authority.
use super::{Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon};
use crate::{
    catalog::schema::McpEntry,
    config::{self, json::document::Document as JsonDocument, mcp::Document},
    core::error::KedvioError,
    state::lock::StateLock,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// Configuration dialect; Windsurf denotes the legacy Cascade configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKind {
    /// Claude Desktop local configuration.
    ClaudeDesktop,
    /// Claude Code user-level configuration.
    ClaudeCode,
    /// Codex TOML configuration.
    Codex,
    /// OpenCode local MCP dialect.
    OpenCode,
    /// Cursor user-level MCP configuration.
    Cursor,
    /// Legacy Windsurf Cascade MCP configuration (not Devin Local).
    Windsurf,
    /// Devin Local current native MCP configuration (not the legacy Windsurf path).
    Devin,
    /// Antigravity IDE current global MCP configuration.
    Antigravity,
    /// VS Code default local user-profile MCP configuration.
    VsCode,
}
/// MCP-only editor adapter; does not install extensions or grant editor trust.
pub struct EditorAdapter {
    home: PathBuf,
    receipts: PathBuf,
    kind: EditorKind,
}
impl EditorAdapter {
    /// Creates an adapter rooted at an explicit home and receipt directory.
    pub fn new(home: PathBuf, receipts: PathBuf, kind: EditorKind) -> Self {
        Self {
            home,
            receipts,
            kind,
        }
    }
    fn path(&self) -> PathBuf {
        let relative = match self.kind {
            EditorKind::ClaudeDesktop => {
                "Library/Application Support/Claude/claude_desktop_config.json"
            }
            EditorKind::ClaudeCode => ".claude.json",
            EditorKind::Codex => ".codex/config.toml",
            EditorKind::OpenCode => ".config/opencode/opencode.json",
            EditorKind::Cursor => ".cursor/mcp.json",
            EditorKind::Windsurf => ".codeium/windsurf/mcp_config.json",
            EditorKind::Devin => ".config/devin/mcp_config.json",
            EditorKind::Antigravity => ".gemini/config/mcp_config.json",
            #[cfg(target_os = "macos")]
            EditorKind::VsCode => "Library/Application Support/Code/User/mcp.json",
            #[cfg(not(target_os = "macos"))]
            EditorKind::VsCode => ".config/Code/User/mcp.json",
        };
        super::folders::path(&self.home, relative)
    }
    fn section(&self) -> &str {
        match self.kind {
            EditorKind::VsCode => "servers",
            EditorKind::Codex => "mcp_servers",
            EditorKind::OpenCode => "mcp",
            _ => "mcpServers",
        }
    }
    fn read(&self) -> Result<(String, Document), KedvioError> {
        Document::read(&self.path(), self.kind == EditorKind::Codex)
    }
    fn receipt(&self, id: &str) -> Result<PathBuf, KedvioError> {
        if id.is_empty()
            || id.len() > 80
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return Err(conflict());
        }
        Ok(self
            .receipts
            .join(format!("{}_editor_{id}.json", self.id())))
    }
    fn raw(&self, id: &str) -> Result<Option<Value>, KedvioError> {
        self.read()?.1.get(self.section(), id)
    }
    fn owned(&self, id: &str) -> Result<Option<Value>, KedvioError> {
        let path = self.receipt(id)?;
        if !path.try_exists()? {
            return Ok(None);
        }
        // Receipt files are private JSON written by this adapter, with the same bounded reader.
        // An empty one is damaged, not an empty record.
        let (text, document) = JsonDocument::read(&path)?;
        if text.trim().is_empty() {
            return Err(conflict());
        }
        document.get("entry", "value")
    }
    fn encoded(&self, entry: &McpEntry) -> Result<Value, KedvioError> {
        if !entry.base_args.is_empty() || entry.env_var.is_some() {
            return Err(conflict());
        }
        if self.kind == EditorKind::OpenCode {
            let mut command = vec![entry.command.clone()];
            command.extend(entry.args.clone());
            let mut value = json!({"type":"local","command":command,"enabled":true});
            if !entry.env.is_empty() {
                value["environment"] = json!(entry.env);
            }
            return Ok(value);
        }
        let mut value = json!({"command":entry.command,"args":entry.args});
        if self.kind != EditorKind::Codex || !entry.env.is_empty() {
            value["env"] = json!(entry.env);
        }
        if matches!(self.kind, EditorKind::VsCode | EditorKind::Cursor) {
            value["type"] = json!("stdio");
        }

        Ok(value)
    }
    /// Why the client's configuration file cannot be read, if it cannot.
    pub fn unreadable(&self) -> Option<&'static str> {
        match self.read() {
            Ok(_) => None,
            Err(_) if std::fs::metadata(self.path()).is_ok_and(|m| m.len() > 1024 * 1024) => {
                Some("is larger than Kedvio reads (1 MiB)")
            }
            Err(_) => Some("cannot be read or is not valid"),
        }
    }
    /// Whether Kedvio recorded writing entry `id` to this client.
    pub fn owns(&self, id: &str) -> bool {
        self.receipt(id)
            .and_then(|path| Ok(path.try_exists()?))
            .unwrap_or(false)
    }
    /// Kedvio's record of entry `id`, if it is damaged.
    pub(crate) fn damaged_record(&self, id: &str) -> Option<PathBuf> {
        let entry = self.owned(id).and_then(|value| {
            let value = value.ok_or_else(conflict)?;
            self.decode(value)
        });
        if self.owns(id) && entry.is_err() {
            self.receipt(id).ok()
        } else {
            None
        }
    }
    /// Returns the exact receipt-matched snapshot, without re-reading an executable afterward.
    pub fn verified_entry(&self, id: &str) -> Result<McpEntry, KedvioError> {
        self.receipt(id)?;
        match (self.raw(id)?, self.owned(id)?) {
            (Some(live), Some(owned)) if live == owned => self.decode(live),
            _ => Err(conflict()),
        }
    }
    fn decode(&self, mut value: Value) -> Result<McpEntry, KedvioError> {
        if self.kind == EditorKind::OpenCode {
            let command = value
                .get("command")
                .and_then(Value::as_array)
                .ok_or_else(conflict)?;
            let executable = command
                .first()
                .and_then(Value::as_str)
                .ok_or_else(conflict)?;
            value = json!({"command":executable,"args":&command[1..],"env":value.get("environment").cloned().unwrap_or_else(||json!({}))});
        }
        serde_json::from_value(value).map_err(|_| conflict())
    }
    fn change(&self, id: &str, replacement: Option<Value>) -> Result<(), KedvioError> {
        let receipt = self.receipt(id)?;
        let lock = self.receipts.join(format!("{}_editor.lock", self.id()));
        if let Some(root) = self.receipts.parent() {
            super::folders::remember(&crate::core::paths::KedvioPaths::from_root(root.into()))?;
        }
        let _lock = StateLock::acquire(&lock)?;
        for _ in 0..2 {
            let (before, mut document) = self.read()?;
            let live = document.get(self.section(), id)?;
            let owned = self.owned(id)?;
            if live.is_some() && live != owned {
                return Err(conflict());
            }
            if live == replacement && owned == replacement {
                return Ok(());
            }
            let after = document.edit(self.section(), id, replacement.as_ref())?;
            if after.len() > 1024 * 1024 {
                return Err(KedvioError::Other(format!(
                    "{} would grow past 1 MB, the most Kedvio can read back",
                    self.path().display()
                )));
            }
            // Compare the original document before writing; verify again afterward.
            if self.read()?.0 != before {
                continue;
            }
            let backup = self
                .receipts
                .join(format!("{}_editor_{id}.config.bak", self.id()));
            if self.path().try_exists()? {
                config::atomic_write(&backup, before.as_bytes())?;
            }
            config::atomic_write(&self.path(), after.as_bytes())?;
            if self.raw(id)? != replacement {
                continue;
            }
            let commit = match replacement.as_ref() {
                Some(raw) => config::atomic_write(
                    &receipt,
                    &serde_json::to_vec(&json!({"entry":{"value":raw}}))?,
                ),
                None => match std::fs::remove_file(&receipt) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    other => other,
                },
            };
            if let Err(error) = commit {
                // Preserve intervening edits; restore only our unchanged whole-document write.
                if self.read()?.0 == after {
                    config::atomic_write(&self.path(), before.as_bytes())?;
                }
                return Err(error.into());
            }
            return Ok(());
        }
        Err(KedvioError::ConfigRace {
            client: self.id().into(),
        })
    }
}
fn conflict() -> KedvioError {
    KedvioError::InvalidConfig(
        "MCP entry is invalid, external or customized; preserved without execution".into(),
    )
}
fn unsupported() -> KedvioError {
    KedvioError::Other("This editor adapter supports MCP configuration only".into())
}
impl ClientAdapter for EditorAdapter {
    fn managed_files(&self) -> Vec<PathBuf> {
        vec![self.path()]
    }
    fn id(&self) -> &str {
        match self.kind {
            EditorKind::ClaudeDesktop => "claude_desktop",
            EditorKind::ClaudeCode => "claude",
            EditorKind::Codex => "codex",
            EditorKind::OpenCode => "opencode",
            EditorKind::Cursor => "cursor",
            EditorKind::Windsurf => "windsurf",
            EditorKind::Devin => "devin",
            EditorKind::Antigravity => "antigravity",
            EditorKind::VsCode => "vscode",
        }
    }
    fn name(&self) -> &str {
        match self.kind {
            EditorKind::ClaudeDesktop => "Claude Desktop",
            EditorKind::ClaudeCode => "Claude Code",
            EditorKind::Codex => "Codex",
            EditorKind::OpenCode => "OpenCode",
            EditorKind::Cursor => "Cursor",
            EditorKind::Windsurf => "Windsurf Cascade (legacy)",
            EditorKind::Devin => "Devin Local",
            EditorKind::Antigravity => "Antigravity IDE",
            EditorKind::VsCode => "VS Code",
        }
    }
    fn detect(&self) -> Option<DetectedClient> {
        None
    }
    fn capabilities(&self) -> Vec<Capability> {
        vec![Capability::Mcp]
    }
    fn read_mcp_entry(&self, id: &str) -> Result<Option<McpEntry>, KedvioError> {
        self.receipt(id)?;
        self.raw(id)?.map(|value| self.decode(value)).transpose()
    }

    fn write_mcp_entry(&self, id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        self.change(id, Some(self.encoded(entry)?))
    }
    fn remove_mcp_entry(&self, id: &str) -> Result<(), KedvioError> {
        self.change(id, None)
    }
    fn verify_mcp_entry(&self, id: &str) -> Result<(), KedvioError> {
        self.verified_entry(id).map(|_| ())
    }

    fn install_plugin(&self, _: &PluginAddon) -> Result<(), KedvioError> {
        Err(unsupported())
    }
    fn remove_plugin(&self, _: &PluginAddon) -> Result<(), KedvioError> {
        Err(unsupported())
    }
    fn install_hook(&self, _: &HookSpec) -> Result<(), KedvioError> {
        Err(unsupported())
    }
    /// Editors have no hooks, so there is never one to remove.
    fn remove_hook(&self, _: &HookSpec) -> Result<(), KedvioError> {
        Ok(())
    }
    fn write_managed_instructions(&self, _: &str) -> Result<(), KedvioError> {
        Err(unsupported())
    }
    fn read_managed_instructions(&self) -> Option<String> {
        None
    }
    fn remove_managed_instructions(&self) -> Result<(), KedvioError> {
        Err(unsupported())
    }
}
