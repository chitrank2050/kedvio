//! Scoped optimizer operations shared by CLI and native management.

use super::models::ConfigurationStatus;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, HookState, OpenCodeAdapter};
use crate::commands::optimize::{opencode_optimizer_plugin_addon_for, optimizer_hook_spec_for};
use crate::core::{error::KedvioError, paths::KedvioPaths};
#[cfg(not(unix))]
use crate::state::lock::StateLock;
use std::path::Path;

/// Disables only the selected verified owned mechanism, preserving other clients.
///
/// # Errors
/// Fails on unknown clients, lock contention, drift, unsafe inspection or removal failure.
pub fn disable_client(paths: &KedvioPaths, home: &Path, client: &str) -> Result<(), KedvioError> {
    #[cfg(unix)]
    let _lock = super::storage::Store::open(paths).and_then(|store| store.lock())?;
    #[cfg(not(unix))]
    let _lock = StateLock::acquire(&paths.lock)?;
    disable_locked(paths, home, client)
}

/// Enables one supported mechanism through the same core path as native management.
///
/// # Errors
/// Rejects unsupported clients, drift, unavailable files and failed verification.
pub fn enable_client(paths: &KedvioPaths, home: &Path, client: &str) -> Result<(), KedvioError> {
    #[cfg(unix)]
    let _lock = super::storage::Store::open(paths).and_then(|store| store.lock())?;
    #[cfg(not(unix))]
    let _lock = StateLock::acquire(&paths.lock)?;
    enable_locked(paths, home, client)
}

pub(super) fn enable_locked(
    paths: &KedvioPaths,
    home: &Path,
    client: &str,
) -> Result<(), KedvioError> {
    let client = match client {
        "claude-code" => "claude",
        value => value,
    };
    let report = super::inspect::inspect(paths, home)?;
    let item = report
        .integrations
        .iter()
        .find(|item| item.client == client)
        .ok_or_else(|| KedvioError::Other("unsupported optimizer client".into()))?;
    if item.status == ConfigurationStatus::Unavailable
        || (item.status == ConfigurationStatus::Drifted && !item.reconfigurable)
    {
        return Err(KedvioError::Other(
            "configuration differs or is unavailable; inspect before enabling it".into(),
        ));
    }
    backup(paths, home, client)?;
    match client {
        "codex" => crate::commands::optimize::enable_codex_with(
            paths,
            &CodexAdapter::new(home.to_path_buf(), paths.receipts.clone()),
        )?,
        "opencode" => crate::commands::optimize::enable_opencode_with(
            paths,
            &OpenCodeAdapter::new(home.to_path_buf(), paths.receipts.clone()),
            &opencode_optimizer_plugin_addon_for(paths)?,
        )?,
        "claude" => crate::commands::optimize::enable_with(
            paths,
            &ClaudeCodeAdapter::new(home.to_path_buf(), paths.receipts.clone()),
            &optimizer_hook_spec_for(paths)?,
        )?,
        _ => return Err(KedvioError::Other("unsupported optimizer client".into())),
    }
    let report = super::inspect::inspect(paths, home)?;
    if !report.integrations.iter().any(|item| {
        item.client == client
            && item.status == ConfigurationStatus::Configured
            && item.enabled == Some(true)
    }) {
        return Err(KedvioError::Other(
            "selected optimizer enablement could not be verified".into(),
        ));
    }
    Ok(())
}

pub(super) fn disable_locked(
    paths: &KedvioPaths,
    home: &Path,
    client: &str,
) -> Result<(), KedvioError> {
    let client = match client {
        "claude-code" => "claude",
        value => value,
    };
    let report = super::inspect::inspect(paths, home)?;
    let item = report
        .integrations
        .iter()
        .find(|item| item.client == client)
        .ok_or_else(|| KedvioError::Other("unsupported optimizer client".into()))?;
    // Something the user already deleted only leaves a record to clear.
    let gone = item.status == ConfigurationStatus::Drifted && already_gone(paths, home, client)?;
    match item.status {
        ConfigurationStatus::Unavailable | ConfigurationStatus::Drifted
            if !item.reconfigurable && !gone =>
        {
            return Err(KedvioError::Other(
                "configuration differs or is unavailable; inspect before removing it".into(),
            ));
        }
        ConfigurationStatus::Unavailable => {
            return Err(KedvioError::Other(
                "configuration inspection is unavailable".into(),
            ));
        }
        ConfigurationStatus::NotConfigured => (),
        ConfigurationStatus::Configured | ConfigurationStatus::Drifted => {
            backup(paths, home, client)?;
            match client {
                "codex" => {
                    CodexAdapter::new(home.to_path_buf(), paths.receipts.clone())
                        .remove_tool_instructions(
                            "optimizer",
                            crate::commands::optimize::CODEX_OPTIMIZER_INSTRUCTIONS,
                        )?;
                }
                "opencode" => {
                    OpenCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
                        .remove_plugin(&opencode_optimizer_plugin_addon_for(paths)?)?;
                }
                "claude" => {
                    ClaudeCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
                        .remove_hook(&optimizer_hook_spec_for(paths)?)?;
                }
                _ => return Err(KedvioError::Other("unsupported optimizer client".into())),
            }
        }
    }
    let after = super::inspect::inspect(paths, home)?;
    if after
        .integrations
        .iter()
        .find(|item| item.client == client)
        .is_none_or(|item| item.status != ConfigurationStatus::NotConfigured)
    {
        return Err(KedvioError::Other(
            "selected optimizer removal could not be verified".into(),
        ));
    }
    if after
        .integrations
        .iter()
        .filter(|item| item.mechanism != "scoped_mcp")
        .all(|item| item.status == ConfigurationStatus::NotConfigured)
    {
        match std::fs::remove_file(&paths.optimizer_enabled) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Whether the client holds nothing of the optimizer although Kedvio recorded adding it.
fn already_gone(paths: &KedvioPaths, home: &Path, client: &str) -> Result<bool, KedvioError> {
    Ok(match client {
        "claude" => {
            ClaudeCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
                .hook_state(&optimizer_hook_spec_for(paths)?)?
                == HookState::Missing
        }
        "opencode" => !OpenCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
            .plugin_path("kedvio-output-optimizer")
            .exists(),
        _ => false,
    })
}

fn backup(paths: &KedvioPaths, home: &Path, client: &str) -> Result<(), KedvioError> {
    let relative = match client {
        "codex" => ".codex/AGENTS.md",
        "claude" => ".claude/settings.json",
        "opencode" => ".config/opencode/plugins/kedvio-output-optimizer.js",
        _ => return Err(KedvioError::Other("unsupported optimizer client".into())),
    };
    #[cfg(unix)]
    if let Some(bytes) = super::read::bounded(home, Path::new(relative))? {
        let store = super::storage::Store::open(paths)?;
        store.bytes(
            "backups",
            &format!("{}-{client}.backup", super::storage::random_id()?),
            &bytes,
        )?;
    }
    #[cfg(not(unix))]
    crate::state::backup::BackupManager::new(paths.backups.clone()).backup(&home.join(relative))?;
    Ok(())
}
