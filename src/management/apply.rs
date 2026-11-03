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
        || plan::fingerprints(paths, &record.home, record.request.client())? != record.fingerprints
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
    let outcome = match record.request {
        ManagementRequest::EnableOptimizer { client } => {
            super::optimizer::enable_locked(paths, &record.home, client.id())
        }
        ManagementRequest::DisableOptimizer { client } => {
            super::optimizer::disable_locked(paths, &record.home, client.id())
        }
    };
    if outcome.is_ok() {
        result.status = "completed".into();
        result
            .committed
            .push("selected_optimizer_configuration".into());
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
