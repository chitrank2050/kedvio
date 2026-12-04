//! Command hooks in the nested matcher schema shared by Claude Code and Codex.
//!
//! Both clients read `{"hooks": {"<Event>": [{"matcher": "...", "hooks": [{"type": "command",
//! "command": "..."}]}]}}`. Kedvio adds or removes one entry per hook, keeps a receipt of the
//! exact entry it wrote, backs the file up before writing and re-reads it after. An entry that
//! no longer matches its receipt was changed by the user and is left alone.

use crate::clients::HookSpec;
use crate::config::json;
use crate::core::error::KedvioError;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// The file a client reads hooks from, and where Kedvio keeps its receipt and backup.
pub struct HookFile<'a> {
    /// Client identifier used in errors.
    pub client: &'a str,
    /// Hooks file, e.g. `~/.claude/settings.json` or `~/.codex/hooks.json`.
    pub path: PathBuf,
    /// Receipt recording the exact entry Kedvio wrote.
    pub receipt: PathBuf,
    /// Backup written before each change.
    pub backup: PathBuf,
    /// Hook events this client accepts.
    pub events: &'a [&'a str],
}

/// Installs (`install`) or removes Kedvio's entry for `hook` in `file`.
///
/// # Errors
/// Fails for an unsupported event, a hooks file of the wrong shape, an I/O error, or a file
/// that keeps changing underneath three attempts.
pub fn mutate(file: &HookFile<'_>, hook: &HookSpec, install: bool) -> Result<(), KedvioError> {
    if !file.events.contains(&hook.event.as_str()) {
        return Err(KedvioError::InvalidConfig(format!(
            "unsupported {} hook event '{}'",
            file.client, hook.event
        )));
    }
    let receipt = json::read_json(&file.receipt)?.map(|(value, _)| {
        if value.get("entry").is_some() {
            (
                value["event"].as_str().unwrap_or("PreToolUse").to_string(),
                value["entry"].clone(),
            )
        } else {
            ("PreToolUse".to_string(), value)
        }
    });
    if !install && !file.path.exists() {
        if file.receipt.exists() {
            std::fs::remove_file(&file.receipt)?;
        }
        return Ok(());
    }
    let mut command_hook = json!({"type": "command", "command": hook.command});
    if let Some(timeout) = hook.timeout {
        command_hook["timeout"] = json!(timeout);
    }
    let desired = json!({"matcher": hook.matcher, "hooks": [command_hook]});
    for _ in 0..3 {
        let (mut settings, indent) = json::read_json(&file.path)?.unwrap_or((json!({}), 2));
        let obj = settings.as_object_mut().ok_or_else(|| {
            KedvioError::InvalidConfig(format!("{} hooks file must be an object", file.client))
        })?;
        if !install && receipt.is_none() {
            return Ok(());
        }
        let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
        let hooks = hooks.as_object_mut().ok_or_else(|| {
            KedvioError::InvalidConfig(format!("{} hooks must be an object", file.client))
        })?;
        if let Some((old_event, old_entry)) = &receipt {
            if !remove_entry(hooks, old_event, old_entry) {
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
                        "{} {} must be an array",
                        file.client, hook.event
                    ))
                })?;
            if !entries.contains(&desired) {
                entries.push(desired.clone());
            }
        }
        json::write_json(&file.path, &settings, indent, Some(&file.backup))?;
        if json::read_json(&file.path)?.map(|(value, _)| value) != Some(settings) {
            continue;
        }
        if install {
            json::write_json(
                &file.receipt,
                &json!({"event": hook.event, "entry": desired}),
                2,
                None,
            )?;
        } else if file.receipt.exists() {
            std::fs::remove_file(&file.receipt)?;
        }
        return Ok(());
    }
    Err(KedvioError::ConfigRace {
        client: file.client.into(),
    })
}

/// Whether `file` currently holds exactly the entry recorded in its receipt.
pub fn registered(file: &HookFile<'_>) -> bool {
    let Ok(Some((receipt, _))) = json::read_json(&file.receipt) else {
        return false;
    };
    let (Some(event), Some(entry)) = (receipt["event"].as_str(), receipt.get("entry")) else {
        return false;
    };
    let Ok(Some((settings, _))) = json::read_json(&file.path) else {
        return false;
    };
    settings
        .get("hooks")
        .and_then(|hooks| hooks.get(event))
        .and_then(Value::as_array)
        .is_some_and(|entries| entries.contains(entry))
}

fn remove_entry(hooks: &mut Map<String, Value>, event: &str, entry: &Value) -> bool {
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
