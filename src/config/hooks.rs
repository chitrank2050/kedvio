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
    let receipt = match recorded(file) {
        Err(error) if !install => return remove_unrecorded(file, hook, error),
        other => other?,
    };
    if !install && receipt.is_none() {
        // Nothing of Kedvio's to remove, whatever state the user's file is in.
        return Ok(());
    }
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
        let before = super::contents(&file.path)?;
        let (mut settings, indent) = json::read_json(&file.path)?.unwrap_or((json!({}), 2));
        let found = receipt
            .as_ref()
            .map(|(event, entry)| compare(&settings, event, entry));
        let obj = settings.as_object_mut().ok_or_else(|| {
            KedvioError::InvalidConfig(format!("{} hooks file must be an object", file.client))
        })?;
        let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
        let hooks = hooks.as_object_mut().ok_or_else(|| {
            KedvioError::InvalidConfig(format!("{} hooks must be an object", file.client))
        })?;
        if let Some((old_event, old_entry)) = &receipt {
            if !remove_entry(hooks, old_event, old_entry) {
                if found == Some(HookState::Customized) {
                    // An edited entry belongs to the user.
                    return Ok(());
                }
                if !install {
                    std::fs::remove_file(&file.receipt)?;
                    return Ok(());
                }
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
        if !install && settings["hooks"] == json!({}) {
            settings.as_object_mut().map(|all| all.remove("hooks"));
        }
        let content = json::render_change(before.as_deref(), &settings, indent);
        match super::replace(
            file.client,
            &file.path,
            before.as_deref(),
            content.as_bytes(),
            &file.backup,
        ) {
            Err(KedvioError::ConfigRace { .. }) => continue,
            other => other?,
        }
        if !install && settings == json!({}) && !file.path.is_symlink() {
            std::fs::remove_file(&file.path)?;
        } else if json::read_json(&file.path)?.map(|(value, _)| value) != Some(settings) {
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

/// Finishes a removal whose record is `damaged`. Without the record nothing proves which entry is
/// Kedvio's, so a hook that runs its command is left for the user to remove.
fn remove_unrecorded(
    file: &HookFile<'_>,
    hook: &HookSpec,
    damaged: KedvioError,
) -> Result<(), KedvioError> {
    let settings = json::read_json(&file.path)?.map_or(Value::Null, |(value, _)| value);
    let ours = json!({"hooks": [{"command": hook.command}]});
    let left = settings["hooks"][&hook.event]
        .as_array()
        .is_some_and(|entries| entries.iter().any(|entry| is_edit(entry, &ours)));
    if left {
        return Err(KedvioError::InvalidConfig(format!(
            "{damaged}. Remove the {} hook from {} and run this again",
            hook.event,
            file.path.display()
        )));
    }
    std::fs::remove_file(&file.receipt)?;
    Ok(())
}

/// How a client's hooks file compares with the entry in Kedvio's receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookState {
    /// Kedvio has no receipt for the hook.
    NotInstalled,
    /// The file holds exactly the entry Kedvio wrote.
    Registered,
    /// The entry is gone.
    Missing,
    /// The user edited the entry.
    Customized,
}

/// Compares `file` with its receipt.
///
/// # Errors
/// Fails when either file cannot be read or parsed.
pub fn state(file: &HookFile<'_>) -> Result<HookState, KedvioError> {
    let Some((event, entry)) = recorded(file)? else {
        return Ok(HookState::NotInstalled);
    };
    let settings = json::read_json(&file.path)?.map_or(Value::Null, |(value, _)| value);
    Ok(compare(&settings, &event, &entry))
}

fn compare(settings: &Value, event: &str, entry: &Value) -> HookState {
    let entries = settings["hooks"][event]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    if entries.contains(entry) {
        HookState::Registered
    } else if entries.iter().any(|other| is_edit(other, entry)) {
        HookState::Customized
    } else {
        HookState::Missing
    }
}

/// Whether `file` currently holds exactly the entry recorded in its receipt.
pub fn registered(file: &HookFile<'_>) -> bool {
    matches!(state(file), Ok(HookState::Registered))
}

/// The event and entry in Kedvio's receipt. Older receipts hold only a `PreToolUse` entry.
fn recorded(file: &HookFile<'_>) -> Result<Option<(String, Value)>, KedvioError> {
    let damaged = || KedvioError::Other(format!("{} is damaged", file.receipt.display()));
    let record = match json::read_json(&file.receipt) {
        Err(KedvioError::Io(error)) => return Err(error.into()),
        other => other.map_err(|_| damaged())?,
    };
    let Some((value, _)) = record else {
        return Ok(None);
    };
    let (event, entry) = if value.get("entry").is_some() {
        (
            value["event"].as_str().unwrap_or("PreToolUse").to_string(),
            value["entry"].clone(),
        )
    } else {
        ("PreToolUse".to_string(), value)
    };
    if entry["hooks"][0]["command"]
        .as_str()
        .is_none_or(str::is_empty)
    {
        return Err(damaged());
    }
    Ok(Some((event, entry)))
}

/// What identifies each hook command Kedvio writes, whatever wraps it, and what it is for.
const COMMANDS: [(&str, &str); 4] = [
    (" optimize-hook", "output optimizer"),
    (" tool-call-hook", "tool-call recording"),
    ("/tools/rtk/hooks/rtk-bash-filter.sh", "RTK"),
    (
        "/tools/markitdown/hooks/markitdown-pretooluse.sh",
        "MarkItDown",
    ),
];

/// Every hook in `path` that runs a command of Kedvio's, as what it is for and its event. Users
/// move and copy entries, so no record tells about all of them.
pub(crate) fn left(path: &std::path::Path) -> Vec<(&'static str, String)> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let settings: Value = match serde_json::from_str(&text) {
        Ok(settings) => settings,
        // Unreadable settings are searched as one command.
        Err(_) => json!({"hooks": {"unknown": [{"hooks": [{"command": text}]}]}}),
    };
    let mut found = Vec::new();
    for (event, entries) in settings["hooks"].as_object().into_iter().flatten() {
        let commands: Vec<&str> = entries
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry["hooks"].as_array())
            .flatten()
            .filter_map(|hook| hook["command"].as_str())
            .collect();
        for (mark, name) in COMMANDS {
            if commands.iter().any(|command| runs(command, mark)) {
                found.push((name, event.clone()));
            }
        }
    }
    found
}

/// Whether `command` has `mark` as a word or path of its own. A subcommand is Kedvio's only when
/// the command names Kedvio, as its program or its data folder.
fn runs(command: &str, mark: &str) -> bool {
    let ends = |rest: &str| !rest.starts_with(|c: char| c.is_alphanumeric() || "-_.".contains(c));
    command
        .match_indices(mark)
        .any(|(at, _)| ends(&command[at + mark.len()..]))
        && (!mark.starts_with(' ') || command.to_lowercase().contains("kedvio"))
}

/// Whether `other` is Kedvio's `entry` after an edit, rather than a hook of the user's own.
fn is_edit(other: &Value, entry: &Value) -> bool {
    let ours = &entry["hooks"][0];
    let command = ours["command"].as_str().unwrap_or_default();
    let mark = COMMANDS
        .into_iter()
        .map(|(mark, _)| mark)
        .find(|mark| command.contains(mark))
        .unwrap_or(command);
    let hooks = other["hooks"].as_array().map_or(&[][..], Vec::as_slice);
    hooks
        .iter()
        .filter_map(|hook| hook["command"].as_str())
        .any(|command| runs(command, mark))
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
