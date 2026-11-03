//! Applies only validated reviewed intent and retains truthful operation receipts.

use super::{
    error::Error,
    plan::{self, ManagementRequest, Record},
    storage::Store,
};
use crate::core::{error::KedvioError, paths::KedvioPaths};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Content-free progress and completion of one reviewed operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationResult {
    /// Management schema version.
    pub schema: u32,
    /// Reviewed plan/operation identifier.
    pub id: String,
    /// Running, completed, failed, cancelled or partial.
    pub status: String,
    /// Verified committed steps, not arbitrary command text.
    pub committed: Vec<String>,
    /// Controlled failure/recovery explanation.
    pub message: Option<String>,
}

/// Applies exactly the selected private plan, with idempotent receipt replay.
///
/// # Errors
/// Rejects stale, expired, tampered, foreign or unsupported plans before mutation.
pub fn apply(paths: &KedvioPaths, home: &Path, id: &str) -> Result<OperationResult, KedvioError> {
    apply_inner(paths, home, id).map_err(Into::into)
}
fn apply_inner(paths: &KedvioPaths, home: &Path, id: &str) -> Result<OperationResult, Error> {
    let store = Store::open(paths)?;
    let _lock = store.lock()?;
    let record: Record = store.read("plans", id)?.ok_or(Error::InvalidPlan)?;
    if record.schema != 1
        || record.id != id
        || home.canonicalize().map_err(|_| Error::UnsafePath)? != record.home
        || paths.root.canonicalize().map_err(|_| Error::UnsafePath)? != record.root
    {
        return Err(Error::StalePlan);
    }
    if let Some(result) = store.read::<OperationResult>("operations", id)? {
        if result.status == "running" {
            return Err(Error::Recovery);
        }
        return Ok(result);
    }
    let now = plan::now()?;
    if now > record.expires
        || record.issued.checked_add(900) != Some(record.expires)
        || now < record.issued
    {
        return Err(Error::ExpiredPlan);
    }
    let engine = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|_| Error::Storage)?;
    if engine != record.engine
        || plan::engine_hash(&engine)? != record.engine_sha256
        || plan::fingerprints_for(paths, &record.home, &record.request)? != record.fingerprints
    {
        return Err(Error::StalePlan);
    }
    let mut result = OperationResult {
        schema: 1,
        id: id.into(),
        status: "running".into(),
        committed: vec![],
        message: None,
    };
    store.write("operations", id, &result)?;
    if store.read::<bool>("cancellations", id)?.unwrap_or(false) {
        result.status = "cancelled".into();
        store.write("operations", id, &result)?;
        return Ok(result);
    }
    let terminal_link = matches!(record.request, ManagementRequest::LinkTerminal { .. });
    let installed_core = matches!(record.request, ManagementRequest::InstallCore { .. });
    let setup_client = matches!(record.request, ManagementRequest::SetupClient { .. });
    let scoped_mcp = matches!(
        record.request,
        ManagementRequest::ConnectMcp { .. } | ManagementRequest::DisconnectMcp { .. }
    );
    let outcome = match record.request {
        ManagementRequest::SetupClient {
            client,
            client_executable,
        } => super::setup::apply(
            paths,
            &record.home,
            client,
            client_executable.as_deref(),
            &mut result,
        )
        .map_err(Into::<KedvioError>::into),
        request @ (ManagementRequest::ConnectMcp { .. }
        | ManagementRequest::DisconnectMcp { .. }) => {
            super::mcp::apply(paths, &record.home, &request, id).map_err(Into::<KedvioError>::into)
        }
        ManagementRequest::LinkTerminal { destination } => {
            super::bootstrap::link(paths, &record.home, &destination)
                .map_err(Into::<KedvioError>::into)
        }
        ManagementRequest::InstallCore {
            seed,
            expected_sha256,
        } => super::bootstrap::install(paths, &seed, &expected_sha256)
            .map_err(Into::<KedvioError>::into),
        ManagementRequest::EnableOptimizer { client } => {
            super::optimizer::enable_locked(paths, &record.home, client.id())
        }
        ManagementRequest::DisableOptimizer { client } => {
            super::optimizer::disable_locked(paths, &record.home, client.id())
        }
    };
    if matches!(&outcome, Err(KedvioError::Management(Error::Cancelled))) {
        result.status = if result.committed.is_empty() {
            "cancelled"
        } else {
            "partial"
        }
        .into();
        result.message =
            Some("Pending steps cancelled; any recorded committed steps remain applied".into());
    } else if outcome.is_ok() {
        result.status = "completed".into();
        result.committed.push(
            if setup_client {
                "client_setup"
            } else if scoped_mcp {
                "scoped_mcp_configuration"
            } else if terminal_link {
                "terminal_link"
            } else if installed_core {
                "durable_core"
            } else {
                "selected_optimizer_configuration"
            }
            .into(),
        );
    } else {
        result.status = "partial".into();
        result.message = Some(
            "Operation could not be verified; inspect configuration before further changes".into(),
        );
    }
    store.write("operations", id, &result)?;
    Ok(result)
}

/// Reads authenticated progress without replaying or applying an operation.
///
/// # Errors
/// Rejects unknown identifiers, foreign home/root selections and edited state.
pub fn operation(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
) -> Result<OperationResult, KedvioError> {
    let store = Store::open(paths)?;
    let record: Record = store.read("plans", id)?.ok_or(Error::InvalidPlan)?;
    if home.canonicalize().map_err(|_| Error::UnsafePath)? != record.home
        || paths.root.canonicalize().map_err(|_| Error::UnsafePath)? != record.root
    {
        return Err(Error::StalePlan.into());
    }
    Ok(store.read("operations", id)?.unwrap_or(OperationResult {
        schema: 1,
        id: id.into(),
        status: "pending".into(),
        committed: vec![],
        message: None,
    }))
}

/// Requests cancellation before the operation starts its next commit.
///
/// # Errors
/// Rejects unknown, foreign or invalid operation identities.
pub fn cancel(paths: &KedvioPaths, home: &Path, id: &str) -> Result<OperationResult, KedvioError> {
    let result = operation(paths, home, id)?;
    if matches!(
        result.status.as_str(),
        "completed" | "partial" | "failed" | "cancelled"
    ) {
        return Ok(result);
    }
    let store = Store::open(paths)?;
    store.write("cancellations", id, &true)?;
    match store.lock() {
        Ok(_lock) => {
            let mut after = operation(paths, home, id)?;
            if after.status == "pending" {
                after.status = "cancelled".into();
                store.write("operations", id, &after)?;
            } else if after.status == "running" {
                after.status = "partial".into();
                after.message = Some(
                    "Previous operation stopped without verification; inspect before recovery"
                        .into(),
                );
                store.write("operations", id, &after)?;
            }
            return Ok(after);
        }
        Err(Error::Busy) => (),
        Err(error) => return Err(error.into()),
    }
    let mut after = operation(paths, home, id)?;
    if matches!(after.status.as_str(), "pending" | "running") {
        after.status = "cancellation_requested".into()
    }
    Ok(after)
}

/// Reads a bounded authenticated history without creating or modifying core state.
///
/// # Errors
/// Rejects unreadable, oversized or unauthenticated operation history.
pub fn recent(paths: &KedvioPaths, home: &Path) -> Result<Vec<OperationResult>, KedvioError> {
    if super::read::bounded(&paths.root, Path::new("management/key"))?.is_none() {
        return Ok(vec![]);
    }
    let store = Store::read_only(paths)?;
    let home = home.canonicalize().map_err(|_| Error::UnsafePath)?;
    let root = paths.root.canonicalize().map_err(|_| Error::UnsafePath)?;
    let mut results = Vec::new();
    for id in store.operation_ids()? {
        let record: Record = store.read("plans", &id)?.ok_or(Error::InvalidPlan)?;
        let operation: OperationResult =
            store.read("operations", &id)?.ok_or(Error::InvalidPlan)?;
        if record.home == home
            && record.root == root
            && record.id == id
            && operation.id == id
            && operation.schema == 1
        {
            results.push((record.issued, operation));
        }
    }
    results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.id.cmp(&a.1.id)));
    Ok(results
        .into_iter()
        .take(8)
        .map(|(_, result)| result)
        .collect())
}
