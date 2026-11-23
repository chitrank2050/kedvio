//! A reviewed batch of independently eligible catalogue updates.

use super::{
    apply::OperationResult,
    error::Error,
    plan::{Effect, Fingerprint, ManagedClient, ManagementRequest},
    storage::Store,
    tool_apply, tool_plan, tools,
};
use crate::core::paths::KedvioPaths;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

/// Status of one catalogue entry in a batch preview or operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRow {
    /// Catalogue tool identity.
    pub tool_id: String,
    /// Active managed version seen at review time.
    pub current_version: Option<String>,
    /// Exact embedded catalogue pin.
    pub target_version: String,
    /// Ready, updated, skipped or failed.
    pub status: String,
    /// Controlled explanation when the tool is skipped or fails.
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Item {
    pub row: UpdateRow,
    request: Option<ManagementRequest>,
    fingerprints: Vec<Fingerprint>,
}

pub(super) fn review(paths: &KedvioPaths, home: &Path) -> Result<(Vec<Item>, Vec<Effect>), Error> {
    let mut items = vec![];
    let mut effects = vec![];
    for snapshot in tools::snapshot(paths, home)?.tools {
        let mut row = UpdateRow {
            tool_id: snapshot.id.clone(),
            current_version: snapshot.current_version.clone(),
            target_version: snapshot.catalog_version.clone(),
            status: "skipped".into(),
            reason: None,
        };
        let request = (|| {
            if !snapshot
                .supported_actions
                .iter()
                .any(|a| a == "update-tool")
            {
                return Err(snapshot
                    .unavailable_actions
                    .get("update-tool")
                    .cloned()
                    .unwrap_or_else(|| "No eligible managed update".into()));
            }
            let version = |value: &str| semver::Version::parse(value.trim_start_matches('v')).ok();
            if snapshot
                .current_version
                .as_deref()
                .and_then(version)
                .zip(version(&snapshot.catalog_version))
                .is_none_or(|(current, target)| current >= target)
            {
                return Err("Catalogue pin is not a verified newer version".into());
            }
            // Only existing receipt-backed registrations are candidates. In
            // particular, a missing or disabled registration must stay that way.
            let receipts = tools::owned_receipts(paths, &snapshot).map_err(|e| e.to_string())?;
            let clients: Vec<_> = [
                ManagedClient::Claude,
                ManagedClient::Codex,
                ManagedClient::Opencode,
            ]
            .into_iter()
            .filter(|c| {
                receipts.iter().any(|r| {
                    r.clients
                        .keys()
                        .any(|id| crate::clients::matches_client(id, c.id()))
                })
            })
            .collect();
            if clients.is_empty()
                || clients.iter().any(|c| {
                    !snapshot
                        .clients
                        .iter()
                        .any(|s| s.client == c.id() && s.status == "configured")
                })
            {
                return Err(
                    "Existing registrations are missing, disabled or need inspection".into(),
                );
            }
            let entry = tool_plan::entry(&snapshot.id).map_err(|e| e.to_string())?;
            if entry.integration == "mcp"
                && clients
                    .iter()
                    .any(|client| !mcp_enabled(home, *client, &snapshot.id).unwrap_or(false))
            {
                return Err("An existing MCP registration is disabled or unavailable".into());
            }
            let request = ManagementRequest::UpdateTool {
                tool_id: snapshot.id.clone(),
                clients,
                client_executable: None,
            };
            let fingerprints =
                tool_plan::preflight(paths, home, &request).map_err(|e| e.to_string())?;
            let changes = tool_plan::effects(paths, home, &request).map_err(|e| e.to_string())?;
            Ok((request, fingerprints, changes))
        })();
        let (request, fingerprints) = match request {
            Ok((request, fingerprints, changes)) => {
                row.status = "ready".into();
                effects.extend(changes);
                (Some(request), fingerprints)
            }
            Err(reason) => {
                row.reason = Some(reason);
                (None, vec![])
            }
        };
        items.push(Item {
            row,
            request,
            fingerprints,
        });
    }
    Ok((items, effects))
}

pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    items: Vec<Item>,
    result: &mut OperationResult,
) -> Result<(), Error> {
    let store = Store::open(paths)?;
    let mut failed = false;
    let mut cancelled = false;
    let mut accepted = Fingerprints::new();
    let unchanged: Vec<_> = items
        .iter()
        .map(|item| {
            item.request.as_ref().is_some_and(|request| {
                tool_plan::preflight(paths, home, request)
                    .is_ok_and(|current| current == item.fingerprints)
            })
        })
        .collect();
    for (item, unchanged) in items.into_iter().zip(unchanged) {
        let mut row = item.row;
        if let Some(request) = item.request {
            cancelled |= store
                .read::<bool>("cancellations", &result.id)?
                .unwrap_or(false);
            let expected = fingerprint_map(item.fingerprints);
            let current = tool_plan::preflight(paths, home, &request);
            if cancelled {
                row.status = "skipped".into();
                row.reason = Some("Cancelled before this tool".into());
            } else if !unchanged
                || !current.as_ref().is_ok_and(|now| {
                    let mut expected = expected;
                    for (key, value) in &accepted {
                        if now.iter().any(|f| f.root == key.0 && f.path == key.1) {
                            expected.insert(key.clone(), value.clone());
                        }
                    }
                    fingerprint_map(now.clone()) == expected
                })
            {
                row.status = "skipped".into();
                row.reason = Some("Installation or configuration changed after review".into());
            } else {
                match tool_apply::apply(paths, home, &request, result) {
                    Ok(()) => {
                        row.status = "updated".into();
                        // Only the exact receipt produced by this verified update
                        // may extend the next tool's reviewed baseline.
                        let path =
                            Path::new("receipts").join(crate::state::receipt::receipt_file_name(
                                &row.tool_id,
                                &row.target_version,
                            ));
                        if let Ok(Some(bytes)) = super::read::bounded(&paths.root, &path) {
                            use sha2::{Digest, Sha256};
                            accepted.insert((true, path), Some(hex::encode(Sha256::digest(bytes))));
                        }
                    }
                    Err(e) => {
                        failed = true;
                        cancelled |= matches!(e, Error::Cancelled);
                        row.status = "failed".into();
                        row.reason = Some(e.to_string());
                    }
                }
            }
        }
        result.tools.push(row);
        store.write("operations", &result.id, result)?;
    }
    if cancelled {
        Err(Error::Cancelled)
    } else if failed {
        Err(Error::Recovery)
    } else {
        Ok(())
    }
}

type Fingerprints = BTreeMap<(bool, std::path::PathBuf), Option<String>>;

fn fingerprint_map(entries: Vec<Fingerprint>) -> Fingerprints {
    entries
        .into_iter()
        .map(|f| ((f.root, f.path), f.sha256))
        .collect()
}

fn mcp_enabled(home: &Path, client: ManagedClient, id: &str) -> Result<bool, Error> {
    let path = match client {
        ManagedClient::Claude => ".claude.json",
        ManagedClient::Codex => ".codex/config.toml",
        ManagedClient::Opencode => ".config/opencode/opencode.json",
        _ => return Err(Error::Unsupported),
    };
    let bytes = super::read::bounded(home, Path::new(path))
        .map_err(|_| Error::UnsafePath)?
        .ok_or(Error::Storage)?;
    if client == ManagedClient::Codex {
        let text = std::str::from_utf8(&bytes).map_err(|_| Error::Storage)?;
        let doc: toml_edit::DocumentMut = text.parse().map_err(|_| Error::Storage)?;
        let entry = doc
            .get("mcp_servers")
            .and_then(|t| t.get(id))
            .ok_or(Error::Storage)?;
        return match entry.get("enabled") {
            None => Ok(true),
            Some(value) => value.as_bool().ok_or(Error::Storage),
        };
    }
    let doc: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| Error::Storage)?;
    let section = if client == ManagedClient::Claude {
        "mcpServers"
    } else {
        "mcp"
    };
    let raw = doc
        .get(section)
        .and_then(|entries| entries.get(id))
        .ok_or(Error::Storage)?;
    let entry = if client == ManagedClient::Claude {
        crate::clients::claude_code::normalize_mcp_entry(raw, id).map_err(|_| Error::Storage)?
    } else {
        raw.clone()
    };
    let entry = entry.as_object().ok_or(Error::Storage)?;
    let enabled = match entry.get("enabled") {
        None => true,
        Some(value) => value.as_bool().ok_or(Error::Storage)?,
    };
    let disabled = client == ManagedClient::Claude
        && ["disabledMcpServers", "disabledMcpjsonServers"]
            .iter()
            .any(|key| {
                doc[key]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|v| v.as_str() == Some(id)))
            });
    Ok(enabled && !disabled)
}
