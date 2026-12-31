//! Codex adapter: reads/writes `~/.codex/config.toml` and `~/.codex/AGENTS.md`.

use std::path::PathBuf;

use toml_edit::DocumentMut;

use super::detection::detect_codex;
use super::{
    Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon, PluginState, native_plugin,
};
use crate::catalog::schema::McpEntry;
use crate::config::toml;
use crate::core::error::KedvioError;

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
        super::folders::path(&self.home, ".codex/config.toml")
    }

    fn instructions_path(&self) -> PathBuf {
        super::folders::path(&self.home, ".codex/AGENTS.md")
    }

    fn backup_path(&self, name: &str) -> PathBuf {
        self.receipts_dir
            .join("codex_backups")
            .join(format!("{name}.toml.bak"))
    }

    fn receipt_path(&self, name: &str) -> PathBuf {
        self.receipts_dir.join(format!("codex_{name}.json"))
    }

    /// Codex's user hooks file with Kedvio's receipt and backup for `hook`.
    pub(crate) fn hook_file(&self, hook: &HookSpec) -> crate::config::hooks::HookFile<'static> {
        crate::config::hooks::HookFile {
            client: "codex",
            path: super::folders::path(&self.home, ".codex/hooks.json"),
            receipt: self.receipt_path(&format!("hook_{}", hook.id)),
            backup: self
                .receipts_dir
                .join("codex_backups")
                .join(format!("hook_{}.json.bak", hook.id)),
            events: &["PreToolUse", "PostToolUse"],
        }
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

    fn replace_config(
        &self,
        server_id: &str,
        before: Option<&[u8]>,
        doc: &DocumentMut,
    ) -> Result<(), KedvioError> {
        crate::config::replace(
            "codex",
            &self.config_path(),
            before,
            doc.to_string().as_bytes(),
            &self.backup_path(server_id),
        )
    }

    fn write_once(&self, server_id: &str, entry: &McpEntry) -> Result<(), KedvioError> {
        let before = crate::config::contents(&self.config_path())?;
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

        // Switching a server off removes it; the copy made then has what the user had added.
        if live.is_none() && self.is_mcp_disabled(server_id)? {
            let before =
                toml::read_toml(&super::mcp_disabled::before(&self.backup_path(server_id)))
                    .ok()
                    .flatten();
            if let Some(before) = before {
                toml::copy_server(&before, &mut doc, server_id);
            }
        }
        toml::set_mcp_entry(&mut doc, server_id, entry);

        self.replace_config(server_id, before.as_deref(), &doc)?;

        let verify = self.read_mcp_entry(server_id)?;
        if verify.as_ref() != Some(entry) {
            return Err(KedvioError::ConfigRace {
                client: "codex".into(),
            });
        }

        self.save_receipt(server_id, entry)?;
        Ok(())
    }

    fn do_remove(&self, server_id: &str, before: Option<&[u8]>) -> Result<(), KedvioError> {
        let mut doc = self.read_config()?;
        toml::remove_mcp_entry(&mut doc, server_id);
        self.replace_config(server_id, before, &doc)
    }
}

impl ClientAdapter for CodexAdapter {
    fn compact_configuration(
        &self,
        receipts: &std::path::Path,
        compact: Option<bool>,
    ) -> Result<usize, KedvioError> {
        crate::config::compaction::run(&self.config_path(), receipts, self.id(), compact)
    }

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
                    client: "codex".into(),
                });
            }
            match self.write_once(server_id, entry) {
                Ok(()) => {
                    if let Err(error) = self.sync_mcp_guidance(server_id) {
                        // Restore only our own write; preserve an intervening user edit.
                        let before = crate::config::contents(&self.config_path())?;
                        if self.read_mcp_entry(server_id)?.as_ref() == Some(entry) {
                            let mut doc = self.read_config()?;
                            if let Some(old) = previous.as_ref() {
                                toml::set_mcp_entry(&mut doc, server_id, old);
                            } else {
                                toml::remove_mcp_entry(&mut doc, server_id);
                            }
                            self.replace_config(server_id, before.as_deref(), &doc)?;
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
                        tracing::info!("codex: config race detected, retrying");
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
        native_plugin::codex_state(&self.home, plugin_ref)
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

    /// Writes a command hook to `~/.codex/hooks.json`. Codex skips a new or changed hook until
    /// the user trusts it under `/hooks`. Codex does not advertise [`Capability::Hook`], so tool
    /// integrations keep using instructions; only callers that target Codex directly use this.
    fn install_hook(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        crate::config::hooks::mutate(&self.hook_file(hook), hook, true)
    }

    fn remove_hook(&self, hook: &HookSpec) -> Result<(), KedvioError> {
        crate::config::hooks::mutate(&self.hook_file(hook), hook, false)
    }

    fn hook_state(&self, hook: &HookSpec) -> Result<crate::config::hooks::HookState, KedvioError> {
        crate::config::hooks::state(&self.hook_file(hook))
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
