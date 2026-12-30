//! Catalog discovery distinguishes install receipts from verified client configuration.

use super::{error::Error, plan::ManagedClient};
use crate::{
    catalog::schema::ToolEntry, clients::PluginState, core::paths::KedvioPaths,
    state::receipt::Receipt,
};
use serde::Serialize;
use std::{fs, path::Path};

/// One local catalog snapshot; no runtime health command is executed.
#[derive(Debug, Serialize)]
pub struct ToolsSnapshot {
    /// Catalog entries in stable identifier order.
    pub tools: Vec<ToolSnapshot>,
}

/// Installation and configuration evidence for a single tool.
#[derive(Debug, Serialize)]
pub struct ToolSnapshot {
    /// Embedded catalog identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Exact embedded catalog version.
    pub catalog_version: String,
    /// Runtime strategy.
    pub kind: String,
    /// Active version only when its link resolves inside the selected tool store.
    pub current_version: Option<String>,
    /// Local install-ledger recipe versions; native plugin releases remain client-owned.
    pub installed_versions: Vec<String>,
    /// Receipt-backed alternatives to the active version.
    pub retained_versions: Vec<String>,
    /// Missing, receipt-owned, unmanaged or unavailable evidence.
    pub ownership: String,
    /// Per-client evidence; registration never implies observed activity.
    pub clients: Vec<ToolClientSnapshot>,
    /// Eligible action tags; selection-specific prerequisites are checked during review.
    pub supported_actions: Vec<String>,
    /// Exact unavailable action tags and content-free explanations.
    pub unavailable_actions: std::collections::BTreeMap<String, String>,
    /// Native plugin lifecycle requires an explicitly selected client executable.
    pub requires_client_executable: bool,
}

/// A bounded content-free account of one client registration.
#[derive(Debug, Serialize)]
pub struct ToolClientSnapshot {
    /// Stable adapter identifier.
    pub client: String,
    /// Not configured, configured, drifted, recorded or unavailable.
    pub status: String,
    /// Whether the client loads this MCP server, as `kedvio mcp list` reports it: false for an
    /// entry the client keeps switched off (OpenCode's `"enabled": false`) and for a Kedvio-recorded
    /// registration that `kedvio mcp disable` removed. Absent for other integrations and for
    /// servers Kedvio never registered in this client. The status still describes whether the
    /// registration matches Kedvio's records.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

pub(super) fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub(super) fn receipt(
    paths: &KedvioPaths,
    tool: &str,
    version: &str,
) -> Result<Option<Receipt>, Error> {
    if !safe_component(tool) || !safe_component(version) {
        return Err(Error::UnsafePath);
    }
    let relative =
        Path::new("receipts").join(crate::state::receipt::receipt_file_name(tool, version));
    let Some(bytes) =
        super::read::bounded(&paths.root, &relative).map_err(|_| Error::UnsafePath)?
    else {
        return Ok(None);
    };
    let receipt: Receipt = serde_json::from_slice(&bytes).map_err(|_| Error::Storage)?;
    if receipt.schema_version != crate::state::receipt::RECEIPT_SCHEMA_VERSION
        || receipt.tool != tool
        || receipt.version != version
    {
        return Err(Error::Storage);
    }
    Ok(Some(receipt))
}

fn installed(
    paths: &KedvioPaths,
    entry: &ToolEntry,
) -> Result<(Option<String>, Vec<String>, String), Error> {
    if entry.integration == "plugin" {
        return Ok(if receipt(paths, &entry.id, &entry.version)?.is_some() {
            (None, vec![entry.version.clone()], "receipt-owned".into())
        } else {
            (None, vec![], "missing".into())
        });
    }
    let directory = paths.tools.join(&entry.id);
    if !directory.try_exists().map_err(|_| Error::Storage)? {
        return Ok((None, vec![], "missing".into()));
    }
    super::private::directory(&directory, false)?;
    let versions = directory.join("versions");
    let mut owned = vec![];
    let mut unmanaged = false;
    if versions.exists() {
        super::private::directory(&versions, false)?;
        for (index, item) in fs::read_dir(&versions)
            .map_err(|_| Error::Storage)?
            .enumerate()
        {
            if index >= 64 {
                return Err(Error::Storage);
            }
            let item = item.map_err(|_| Error::Storage)?;
            let name = item
                .file_name()
                .into_string()
                .map_err(|_| Error::UnsafePath)?;
            if !safe_component(&name) || !item.file_type().map_err(|_| Error::Storage)?.is_dir() {
                return Err(Error::UnsafePath);
            }
            if receipt(paths, &entry.id, &name)?.is_some() {
                owned.push(name);
            } else {
                unmanaged = true;
            }
        }
    }
    owned.sort_by(
        |a, b| match (semver::Version::parse(a), semver::Version::parse(b)) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            _ => a.cmp(b),
        },
    );
    let current = match fs::read_link(directory.join("current")) {
        Ok(target) => {
            let resolved = if target.is_absolute() {
                target
            } else {
                directory.join(target)
            };
            let resolved = resolved.canonicalize().map_err(|_| Error::UnsafePath)?;
            let name = resolved
                .file_name()
                .and_then(|s| s.to_str())
                .filter(|s| safe_component(s))
                .ok_or(Error::UnsafePath)?;
            if resolved
                != versions
                    .join(name)
                    .canonicalize()
                    .map_err(|_| Error::UnsafePath)?
            {
                return Err(Error::UnsafePath);
            }
            Some(name.to_owned())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(Error::UnsafePath),
    };
    let ownership = if !unmanaged
        && (current.as_ref().is_some_and(|value| owned.contains(value))
            || (current.is_none() && !owned.is_empty()))
    {
        "receipt-owned"
    } else {
        "unmanaged"
    };
    Ok((current, owned, ownership.into()))
}

/// Reads catalog and bounded local evidence without creating state.
///
/// # Errors
/// Returns catalog errors; unavailable individual installs are represented explicitly.
pub fn snapshot(paths: &KedvioPaths, home: &Path) -> Result<ToolsSnapshot, Error> {
    let catalog = crate::catalog::load_catalog().map_err(|_| Error::Storage)?;
    let mut entries: Vec<_> = catalog.tools.values().collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let mut tools = vec![];
    for entry in entries {
        let (current_version, installed_versions, mut ownership) =
            installed(paths, entry).unwrap_or((None, vec![], "unavailable".into()));
        let mut versions = installed_versions.clone();
        if !versions.contains(&entry.version) {
            versions.push(entry.version.clone());
        }
        if let Some(current) = &current_version {
            versions.retain(|version| version != current);
            versions.insert(0, current.clone());
        }
        let recorded = match records(paths, &entry.id, &versions) {
            Ok(records) => records,
            Err(_) => {
                ownership = "unavailable".into();
                vec![]
            }
        };
        if ownership == "missing" && !recorded.is_empty() {
            ownership = "receipt-owned".into();
        }
        let mut clients = vec![];
        for client in [
            ManagedClient::Claude,
            ManagedClient::Codex,
            ManagedClient::Opencode,
        ] {
            if !entry
                .supported_clients
                .iter()
                .any(|id| crate::clients::matches_client(id, client.id()))
            {
                continue;
            }
            let changes: Vec<_> = recorded
                .iter()
                .flat_map(|record| record.clients.iter())
                .filter(|(id, _)| crate::clients::matches_client(id, client.id()))
                .map(|(_, change)| change)
                .collect();
            let mut enabled = None;
            let status = if entry.integration == "mcp" {
                enabled = mcp_enabled(home, client, &entry.id, !changes.is_empty());
                match client_entry(home, client, &entry.id) {
                    Ok(None) => "not-configured",
                    Ok(Some(value)) => {
                        let value = serde_json::to_value(value).map_err(|_| Error::Storage)?;
                        if changes.iter().any(|change| change.entry_content == value) {
                            "configured"
                        } else if changes.is_empty() {
                            "unmanaged"
                        } else {
                            "drifted"
                        }
                    }
                    Err(_) => "unavailable",
                }
            } else if entry.integration == "plugin" {
                // A plugin the client dropped or switched off can be installed again.
                match super::setup::adapter(paths, home, client)?
                    .plugin_state(crate::integrations::ponytail::DEFAULT_PLUGIN_REF)
                {
                    _ if changes.is_empty() => "not-configured",
                    Ok(PluginState::Active) => "configured",
                    Ok(PluginState::Disabled | PluginState::Missing) => "not-configured",
                    Err(_) => "unavailable",
                }
            } else if changes.iter().any(|change| {
                registration_status(paths, home, client, &entry.id, Some(change)).ok()
                    == Some("configured")
            }) {
                "configured"
            } else {
                registration_status(paths, home, client, &entry.id, changes.first().copied())
                    .unwrap_or("unavailable")
            };
            clients.push(ToolClientSnapshot {
                client: client.id().into(),
                status: status.into(),
                enabled,
            });
        }
        let owned = ownership == "receipt-owned";
        let catalog_current = if entry.integration == "plugin" {
            installed_versions.contains(&entry.version)
        } else {
            current_version.as_deref() == Some(entry.version.as_str())
        };
        let eligible = clients
            .iter()
            .any(|client| matches!(client.status.as_str(), "configured" | "not-configured"));
        let mut supported_actions = vec![];
        let mut unavailable_actions = std::collections::BTreeMap::new();
        for (action, available, reason) in [
            (
                "install-tool",
                eligible
                    && (ownership == "missing" || (owned && catalog_current))
                    && clients
                        .iter()
                        .any(|client| client.status == "not-configured"),
                "Already configured, unsafe installation or existing version needs Update",
            ),
            (
                "update-tool",
                owned
                    && entry.integration != "plugin"
                    && current_version.is_some()
                    && !catalog_current
                    && eligible,
                if entry.integration == "plugin" {
                    "The coding client owns plugin versions; use Repair to review reinstallation instead"
                } else {
                    "No owned installation to update, or already at the catalog version"
                },
            ),
            (
                "repair-tool",
                owned && (catalog_current || current_version.is_none()) && eligible,
                "Repair requires an owned installation at the catalog version",
            ),
            (
                "rollback-tool",
                owned
                    && previous_version(&installed_versions, current_version.as_deref()).is_some()
                    && entry.integration != "plugin"
                    && eligible,
                "No receipt-backed previous version; native plugin versions are client-owned",
            ),
            (
                "remove-tool",
                owned && eligible,
                "No receipt-owned installation or configuration needs manual inspection",
            ),
        ] {
            if available {
                supported_actions.push(action.into());
            } else {
                unavailable_actions.insert(action.into(), reason.into());
            }
        }
        tools.push(ToolSnapshot {
            id: entry.id.clone(),
            name: entry.name.clone(),
            catalog_version: entry.version.clone(),
            kind: entry.r#type.to_string(),
            retained_versions: if entry.integration == "plugin" {
                vec![]
            } else {
                retained_versions(&installed_versions, &current_version)
            },
            installed_versions,
            current_version: current_version.clone(),
            ownership,
            clients,
            supported_actions,
            unavailable_actions,
            requires_client_executable: entry.integration == "plugin",
        });
    }
    Ok(ToolsSnapshot { tools })
}

/// Whether `client` loads the MCP server `tool`, using the rule `kedvio mcp list` uses.
///
/// A present entry is enabled unless OpenCode marks it `"enabled": false`. A missing entry counts
/// as disabled when Kedvio recorded a registration for this client, because Claude Code and Codex
/// disable a server by removing its entry. Unreadable configuration gives `None`.
fn mcp_enabled(home: &Path, client: ManagedClient, tool: &str, recorded: bool) -> Option<bool> {
    let present = client_entry(home, client, tool).ok()?.is_some();
    if !present {
        return recorded.then_some(false);
    }
    if client != ManagedClient::Opencode {
        return Some(true);
    }
    let bytes = super::read::bounded(home, Path::new(".config/opencode/opencode.json")).ok()??;
    let config = client_json(client, &bytes).ok()?;
    Some(
        config
            .get("mcp")
            .and_then(|servers| servers.get(tool))
            .and_then(|entry| entry.get("enabled"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true),
    )
}

/// A client's JSON settings. OpenCode's may hold comments, trailing commas or nothing at all.
pub(super) fn client_json(client: ManagedClient, bytes: &[u8]) -> Result<serde_json::Value, Error> {
    if client != ManagedClient::Opencode {
        return serde_json::from_slice(bytes).map_err(|_| Error::Storage);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Storage)?;
    let text = if text.trim().is_empty() { "{}" } else { text };
    crate::config::json::document::Document::parse(text)
        .and_then(|document| document.value())
        .map_err(|_| Error::Storage)
}

/// Decode a bounded snapshot using the same normalizers as the client adapters.
pub(super) fn client_entry(
    home: &Path,
    client: ManagedClient,
    tool: &str,
) -> Result<Option<crate::catalog::schema::McpEntry>, Error> {
    let relative = match client {
        ManagedClient::Claude => ".claude.json",
        ManagedClient::Codex => ".codex/config.toml",
        ManagedClient::Opencode => ".config/opencode/opencode.json",
        _ => return Err(Error::Unsupported),
    };
    let Some(bytes) =
        super::read::bounded(home, Path::new(relative)).map_err(|_| Error::UnsafePath)?
    else {
        return Ok(None);
    };
    if client == ManagedClient::Codex {
        let text = std::str::from_utf8(&bytes).map_err(|_| Error::Storage)?;
        let doc = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|_| Error::Storage)?;
        return crate::config::toml::get_mcp_entry(&doc, tool).map_err(|_| Error::Storage);
    }
    let config = client_json(client, &bytes)?;
    let section = if client == ManagedClient::Claude {
        "mcpServers"
    } else {
        "mcp"
    };
    let Some(raw) = config.get(section).and_then(|value| value.get(tool)) else {
        return Ok(None);
    };
    if client == ManagedClient::Claude {
        let normalized = crate::clients::claude_code::normalize_mcp_entry(raw, tool)
            .map_err(|_| Error::Storage)?;
        serde_json::from_value(normalized)
            .map(Some)
            .map_err(|_| Error::Storage)
    } else {
        crate::clients::OpenCodeAdapter::parse_opencode_entry(raw, tool)
            .map(Some)
            .map_err(|_| Error::Storage)
    }
}

pub(super) fn instructions(home: &Path, client: ManagedClient) -> Result<Option<String>, Error> {
    let path = match client {
        ManagedClient::Codex => ".codex/AGENTS.md",
        ManagedClient::Opencode => ".config/opencode/AGENTS.md",
        _ => return Err(Error::Unsupported),
    };
    let Some(bytes) = super::read::bounded(home, Path::new(path)).map_err(|_| Error::UnsafePath)?
    else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| Error::Storage)?;
    Ok(crate::clients::instructions::read_managed_instructions(
        text,
    ))
}

fn registration_status(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    tool: &str,
    change: Option<&crate::state::receipt::ClientChange>,
) -> Result<&'static str, Error> {
    if client != ManagedClient::Claude {
        let expected = change
            .and_then(|change| change.entry_content.get("instructions"))
            .and_then(serde_json::Value::as_str);
        let selected = instructions(home, client)?.and_then(|body| {
            crate::clients::instructions::tool_instructions(&body, tool, expected)
        });
        return Ok(match (selected, change) {
            (None, _) => "not-configured",
            (Some(value), Some(change))
                if change
                    .entry_content
                    .get("instructions")
                    .and_then(|value| value.as_str())
                    .map(str::trim)
                    == Some(value.trim()) =>
            {
                "configured"
            }
            (Some(_), Some(_)) => "drifted",
            (Some(_), None) => "unmanaged",
        });
    }
    let Some(change) = change else {
        return Ok("not-configured");
    };
    let hook: crate::clients::HookSpec =
        serde_json::from_value(change.entry_content.clone()).map_err(|_| Error::Storage)?;
    if hook.id != tool {
        return Err(Error::Storage);
    }
    let Some(bytes) = super::read::bounded(home, Path::new(".claude/settings.json"))
        .map_err(|_| Error::UnsafePath)?
    else {
        return Ok("not-configured");
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| Error::Storage)?;
    let mut command = serde_json::json!({"type":"command", "command":hook.command});
    if let Some(timeout) = hook.timeout {
        command["timeout"] = serde_json::json!(timeout);
    }
    let expected = serde_json::json!({"matcher":hook.matcher,"hooks":[command]});
    let present = value
        .get("hooks")
        .and_then(|value| value.get(&hook.event))
        .and_then(serde_json::Value::as_array)
        .is_some_and(|entries| entries.contains(&expected));
    // Both the install ledger and adapter's own receipt are needed for owned hook mutation.
    let own = super::read::bounded(
        &paths.root,
        &Path::new("receipts").join(format!("claude_code_hook_{tool}.json")),
    )
    .map_err(|_| Error::UnsafePath)?;
    Ok(if present && own.is_some() {
        "configured"
    } else {
        "drifted"
    })
}

fn retained_versions(installed: &[String], current: &Option<String>) -> Vec<String> {
    installed
        .iter()
        .filter(|version| Some(*version) != current.as_ref())
        .cloned()
        .collect()
}

fn records(paths: &KedvioPaths, tool: &str, versions: &[String]) -> Result<Vec<Receipt>, Error> {
    if versions.len() > 65 {
        return Err(Error::Storage);
    }
    let mut result = vec![];
    for version in versions {
        if let Some(receipt) = receipt(paths, tool, version)? {
            result.push(receipt);
        }
    }
    Ok(result)
}

pub(super) fn owned_receipts(
    paths: &KedvioPaths,
    snapshot: &ToolSnapshot,
) -> Result<Vec<Receipt>, Error> {
    version_receipts(
        paths,
        &snapshot.id,
        snapshot.current_version.as_deref(),
        snapshot.installed_versions.clone(),
        &snapshot.catalog_version,
    )
}

/// Receipts of the active version and every retained one, or of the pinned version when no
/// version directory exists. Fails when any of them is unreadable.
fn version_receipts(
    paths: &KedvioPaths,
    tool: &str,
    current: Option<&str>,
    mut versions: Vec<String>,
    pinned: &str,
) -> Result<Vec<Receipt>, Error> {
    if let Some(current) = current {
        versions.retain(|version| version != current);
        versions.insert(0, current.to_owned());
    }
    if versions.is_empty() {
        versions.push(pinned.to_owned());
    }
    records(paths, tool, &versions)
}

/// Clients that `receipts` record a tool for.
pub(super) fn recorded_clients(receipts: &[Receipt]) -> Vec<ManagedClient> {
    [
        ManagedClient::Claude,
        ManagedClient::Codex,
        ManagedClient::Opencode,
    ]
    .into_iter()
    .filter(|client| {
        receipts
            .iter()
            .flat_map(|receipt| receipt.clients.keys())
            .any(|id| crate::clients::matches_client(id, client.id()))
    })
    .collect()
}

/// Clients that `tool` is set up for according to its receipts, whether or not it is switched
/// off there. Empty when no receipt lists a supported client.
pub(crate) fn chosen_clients(
    paths: &KedvioPaths,
    tool: &str,
    pinned: &str,
) -> Result<Vec<ManagedClient>, crate::core::error::KedvioError> {
    let current = crate::commands::rollback::current_version(paths, tool)?;
    let versions = crate::commands::rollback::list_versions(paths, tool)?;
    let receipts = version_receipts(paths, tool, current.as_deref(), versions, pinned)?;
    Ok(recorded_clients(&receipts))
}

pub(super) fn owned_change(
    paths: &KedvioPaths,
    home: &Path,
    snapshot: &ToolSnapshot,
    client: ManagedClient,
) -> Result<crate::state::receipt::ClientChange, Error> {
    let changes: Vec<_> = owned_receipts(paths, snapshot)?
        .into_iter()
        .flat_map(|receipt| receipt.clients)
        .filter(|(id, _)| crate::clients::matches_client(id, client.id()))
        .map(|(_, change)| change)
        .collect();
    for change in &changes {
        let matches = match change.entry_type.as_str() {
            "mcp" => {
                client_entry(home, client, &snapshot.id)?
                    .and_then(|entry| serde_json::to_value(entry).ok())
                    .as_ref()
                    == Some(&change.entry_content)
            }
            "plugin" => true,
            _ => {
                registration_status(paths, home, client, &snapshot.id, Some(change)).ok()
                    == Some("configured")
            }
        };
        if matches {
            return Ok(change.clone());
        }
    }
    changes.into_iter().next().ok_or(Error::ToolOwnership)
}

/// A rollback target must precede the active version, never silently roll forward.
pub(super) fn previous_version<'a>(
    installed: &'a [String],
    current: Option<&str>,
) -> Option<&'a str> {
    let current = semver::Version::parse(current?).ok()?;
    installed
        .iter()
        .filter_map(|version| {
            semver::Version::parse(version)
                .ok()
                .filter(|parsed| parsed < &current)
                .map(|parsed| (parsed, version.as_str()))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, version)| version)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn opencode_home(entry: &str) -> tempfile::TempDir {
        let home = tempfile::tempdir().expect("tempdir");
        let dir = home.path().join(".config/opencode");
        std::fs::create_dir_all(&dir).expect("config directory");
        let config = format!(
            r#"{{"mcp":{{"context7":{{"type":"local","command":["node","index.js"]{entry}}}}}}}"#
        );
        std::fs::write(dir.join("opencode.json"), config).expect("config");
        home
    }

    #[test]
    fn opencode_entry_switched_off_is_not_enabled() {
        let home = opencode_home(r#","enabled":false"#);
        let path = home.path();
        assert_eq!(
            mcp_enabled(path, ManagedClient::Opencode, "context7", true),
            Some(false)
        );
        let home = opencode_home("");
        assert_eq!(
            mcp_enabled(home.path(), ManagedClient::Opencode, "context7", true),
            Some(true)
        );
    }

    #[test]
    fn opencode_settings_may_hold_comments_or_nothing() {
        let home = opencode_home("");
        let file = home.path().join(".config/opencode/opencode.json");
        std::fs::write(
            &file,
            "{\n  // mine\n  \"mcp\": {\"context7\": {\"type\": \"local\", \"command\": [\"node\"], \"enabled\": false,},},\n}\n",
        )
        .expect("config");
        let entry = |tool| client_entry(home.path(), ManagedClient::Opencode, tool);
        assert!(entry("context7").expect("readable").is_some());
        assert!(entry("serena").expect("readable").is_none());
        assert_eq!(
            mcp_enabled(home.path(), ManagedClient::Opencode, "context7", true),
            Some(false)
        );
        for empty in ["", "{}"] {
            std::fs::write(&file, empty).expect("config");
            assert!(entry("context7").expect("readable").is_none());
        }
        std::fs::write(&file, "{ broken").expect("config");
        assert!(entry("context7").is_err());
    }

    #[test]
    fn removed_registration_is_disabled_only_when_recorded() {
        let home = tempfile::tempdir().expect("tempdir");
        assert_eq!(
            mcp_enabled(home.path(), ManagedClient::Claude, "context7", true),
            Some(false)
        );
        assert_eq!(
            mcp_enabled(home.path(), ManagedClient::Claude, "context7", false),
            None
        );
    }
}
