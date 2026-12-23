//! Native plugin state and bounded removal behind the selected client adapter.

use super::{PluginAddon, PluginState};
use crate::{
    core::{error::KedvioError, paths::KedvioPaths},
    integrations::PonytailIntegration,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// The client's own folder. Its override variable applies only to the user's real home,
/// which is where the plugin install honours it too.
fn client_root(home: &Path, variable: &str, directory: &str) -> PathBuf {
    if std::env::var_os("HOME").is_some_and(|real| Path::new(&real) == home)
        && let Some(root) = std::env::var_os(variable).filter(|root| !root.is_empty())
    {
        return root.into();
    }
    home.join(directory)
}

/// Reads Claude Code's list of installed plugins and its on/off settings.
pub(super) fn claude_state(home: &Path, plugin_ref: &str) -> Result<PluginState, KedvioError> {
    let root = client_root(home, "CLAUDE_CONFIG_DIR", ".claude");
    let read = |file: &str| {
        crate::config::json::read_json(&root.join(file))
            .map(|found| found.map_or(serde_json::Value::Null, |(value, _)| value))
    };
    let installed = read("plugins/installed_plugins.json")?["plugins"][plugin_ref]
        .as_array()
        .is_some_and(|entries| {
            entries.iter().any(|entry| {
                entry["scope"] == "user"
                    && entry["installPath"]
                        .as_str()
                        .is_some_and(|path| Path::new(path).is_dir())
            })
        });
    if !installed {
        return Ok(PluginState::Missing);
    }
    Ok(
        if read("settings.json")?["enabledPlugins"][plugin_ref] == true {
            PluginState::Active
        } else {
            PluginState::Disabled
        },
    )
}

/// Reads Codex's plugin entry and looks for the files it loads.
pub(super) fn codex_state(home: &Path, plugin_ref: &str) -> Result<PluginState, KedvioError> {
    let root = client_root(home, "CODEX_HOME", ".codex");
    let config = crate::config::toml::read_toml(&root.join("config.toml"))?;
    let entry = config
        .as_ref()
        .and_then(|config| config.get("plugins"))
        .and_then(|plugins| plugins.get(plugin_ref));
    let (name, marketplace) = plugin_ref.split_once('@').unwrap_or((plugin_ref, ""));
    let has_files = std::fs::read_dir(root.join("plugins/cache").join(marketplace).join(name))
        .is_ok_and(|mut versions| versions.next().is_some());
    Ok(match entry {
        Some(entry) if has_files => {
            if entry.get("enabled").and_then(toml_edit::Item::as_bool) == Some(false) {
                PluginState::Disabled
            } else {
                PluginState::Active
            }
        }
        _ => PluginState::Missing,
    })
}

pub(super) fn remove(
    home: &Path,
    receipts: &Path,
    client: &str,
    addon: &PluginAddon,
    executable: &Path,
    stop: Arc<dyn Fn() -> bool + Send + Sync>,
) -> Result<(), KedvioError> {
    if addon.id != "ponytail"
        || addon.client != client
        || addon.plugin_ref.as_deref() != Some(crate::integrations::ponytail::DEFAULT_PLUGIN_REF)
        || !executable.is_absolute()
    {
        return Err(KedvioError::InvalidConfig(
            "Unsupported native plugin removal intent".into(),
        ));
    }
    let root = receipts
        .parent()
        .ok_or_else(|| KedvioError::InvalidConfig("Missing selected receipt root".into()))?;
    let executable = executable
        .to_str()
        .ok_or_else(|| KedvioError::InvalidConfig("Client executable must be UTF-8".into()))?;
    PonytailIntegration::with_binaries(
        KedvioPaths::from_root(root.to_path_buf()),
        executable,
        executable,
    )
    .with_home(home.to_path_buf())
    .with_execution_limits(Duration::from_secs(120), move || stop())
    .remove_selected_plugin(client)
}
