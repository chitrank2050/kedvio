//! Explicit managed-removal composition preserves data and unmanaged registrations.

use super::{
    apply::OperationResult,
    error::Error,
    plan::{Effect, Fingerprint, ManagedClient, ManagementRequest},
    storage::Store,
};
use crate::core::paths::KedvioPaths;
use std::path::Path;

fn requests(
    paths: &KedvioPaths,
    home: &Path,
    clients: &[ManagedClient],
) -> Result<Vec<ManagementRequest>, Error> {
    if clients.is_empty()
        || clients.len() > 5
        || clients
            .iter()
            .enumerate()
            .any(|(index, client)| clients[..index].contains(client))
    {
        return Err(Error::InvalidPlan);
    }
    let mut requests = vec![];
    for tool in super::tools::snapshot(paths, home)?.tools {
        if tool.ownership == "unavailable" {
            return Err(Error::StalePlan);
        }
        let receipts = super::tools::owned_receipts(paths, &tool)?;
        let selected: Vec<_> = clients
            .iter()
            .copied()
            .filter(|client| {
                receipts.iter().any(|receipt| {
                    receipt
                        .clients
                        .keys()
                        .any(|id| crate::clients::matches_client(id, client.id()))
                })
            })
            .collect();
        if selected.is_empty() {
            continue;
        }
        // Each native plugin needs its own selected client executable in an individual review.
        if tool.requires_client_executable {
            return Err(Error::NativeRemovalFirst);
        }
        requests.push(ManagementRequest::RemoveTool {
            tool_id: tool.id,
            clients: selected,
            client_executable: None,
        });
    }
    let inspection = super::inspect::inspect(paths, home).map_err(|_| Error::Storage)?;
    for client in clients {
        for integration in inspection
            .integrations
            .iter()
            .filter(|item| item.client == client.id())
        {
            if integration.status == super::models::ConfigurationStatus::Unavailable {
                return Err(Error::StalePlan);
            }
            if integration.status != super::models::ConfigurationStatus::Configured
                && !(integration.status == super::models::ConfigurationStatus::Drifted
                    && integration.reconfigurable)
            {
                continue;
            }
            if integration.mechanism == "scoped_mcp" {
                requests.push(ManagementRequest::DisconnectMcp { client: *client });
            } else {
                requests.push(ManagementRequest::DisableOptimizer { client: *client });
            }
        }
    }
    Ok(requests)
}

pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    clients: &[ManagedClient],
) -> Result<Vec<Fingerprint>, Error> {
    use sha2::{Digest, Sha256};
    let requests = requests(paths, home, clients)?;
    let mut result = vec![Fingerprint {
        root: true,
        path: "managed-removal-intent".into(),
        sha256: Some(hex::encode(Sha256::digest(
            serde_json::to_vec(&requests).map_err(|_| Error::Storage)?,
        ))),
    }];
    for request in requests {
        result.extend(super::plan::fingerprints_for(paths, home, &request)?);
    }
    Ok(result)
}

pub(super) fn effects(
    paths: &KedvioPaths,
    home: &Path,
    clients: &[ManagedClient],
) -> Result<Vec<Effect>, Error> {
    let mut effects = vec![Effect { path: paths.root.clone(), change: "Remove only verified managed registrations for the explicitly selected clients. Keep the CLI, shared runtimes, measurements, artifacts and manual configuration. Steps may complete independently; retain backups and report partial results".into(), network: false }];
    for request in requests(paths, home, clients)? {
        match &request {
            ManagementRequest::RemoveTool { .. } => {
                effects.extend(super::tool_plan::effects(paths, home, &request)?)
            }
            ManagementRequest::DisconnectMcp { .. } => {
                effects.extend(super::mcp::effects(paths, home, &request)?)
            }
            ManagementRequest::DisableOptimizer { client } => {
                for (root, path) in super::plan::targets(*client) {
                    effects.push(Effect { path: if root { paths.root.join(path) } else { home.join(path) }, change: "Remove only the selected receipt-verified optimizer mechanism; preserve independent collection choices and other clients".into(), network: false });
                }
            }
            _ => return Err(Error::InvalidPlan),
        }
    }
    Ok(effects)
}

pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    clients: &[ManagedClient],
    result: &mut OperationResult,
) -> Result<(), Error> {
    for request in requests(paths, home, clients)? {
        if Store::open(paths)?
            .read::<bool>("cancellations", &result.id)?
            .unwrap_or(false)
        {
            return Err(Error::Cancelled);
        }
        match &request {
            ManagementRequest::RemoveTool { .. } => {
                super::tool_apply::apply(paths, home, &request, result)?
            }
            ManagementRequest::DisconnectMcp { client } => {
                super::mcp::apply(paths, home, &request, &result.id)?;
                result
                    .committed
                    .push(format!("disconnect-mcp:{}", client.id()));
            }
            ManagementRequest::DisableOptimizer { client } => {
                super::optimizer::disable_locked(paths, home, client.id())
                    .map_err(|_| Error::Recovery)?;
                result
                    .committed
                    .push(format!("disable-optimizer:{}", client.id()));
            }
            _ => return Err(Error::InvalidPlan),
        }
        Store::open(paths)?.write("operations", &result.id, result)?;
    }
    Ok(())
}
