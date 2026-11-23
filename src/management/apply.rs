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
    /// Optional content-free preparation or commit stage; absent for legacy operations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Verified committed steps, not arbitrary command text.
    pub committed: Vec<String>,
    /// Controlled failure/recovery explanation.
    pub message: Option<String>,
    /// Per-tool outcomes for a batch update.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<super::update_all::UpdateRow>,
}

/// Applies exactly the selected private plan, with idempotent receipt replay.
///
/// # Errors
/// Rejects stale, expired, tampered, foreign or unsupported plans before mutation.
pub fn apply(paths: &KedvioPaths, home: &Path, id: &str) -> Result<OperationResult, KedvioError> {
    let prepared = super::release_install::prepare(paths, home, id)?;
    apply_prepared(paths, home, id, prepared.as_ref()).map_err(Into::into)
}

pub(super) fn apply_prepared(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    prepared: Option<&super::release_install::PreparedRelease>,
) -> Result<OperationResult, Error> {
    let result = apply_inner(paths, home, id, prepared);
    if result.is_err() && prepared.is_some() {
        super::release_install::record_failure(paths, id, false)?;
    }
    result
}
fn apply_inner(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    prepared: Option<&super::release_install::PreparedRelease>,
) -> Result<OperationResult, Error> {
    let store = Store::open(paths)?;
    let _lock = store.lock()?;
    let record: Record = store.read("plans", id)?.ok_or(Error::InvalidPlan)?;
    validate_identity(paths, home, id, &record)?;
    if let Some(result) = store.read::<OperationResult>("operations", id)? {
        if result.status == "running" {
            if prepared.is_none() {
                return Err(Error::Recovery);
            }
        } else {
            return Ok(result);
        }
    }
    validate_pending(paths, home, id, &record)?;
    let mut result = OperationResult {
        schema: 1,
        id: id.into(),
        status: "running".into(),
        phase: if matches!(record.request, ManagementRequest::InstallRelease { .. }) {
            Some("prepare".into())
        } else {
            None
        },
        committed: vec![],
        message: None,
        tools: vec![],
    };
    store.write("operations", id, &result)?;
    if store.read::<bool>("cancellations", id)?.unwrap_or(false) {
        result.status = "cancelled".into();
        result.tools = record
            .batch
            .into_iter()
            .map(|item| {
                let mut row = item.row;
                if row.status == "ready" {
                    row.status = "skipped".into();
                    row.reason = Some("Cancelled before this tool".into());
                }
                row
            })
            .collect();
        store.write("operations", id, &result)?;
        return Ok(result);
    }
    if result.phase.is_some() {
        result.phase = Some("commit".into());
        store.write("operations", id, &result)?;
    }
    let terminal_link = matches!(record.request, ManagementRequest::LinkTerminal { .. });
    let installed_core = matches!(
        record.request,
        ManagementRequest::InstallCore { .. } | ManagementRequest::InstallRelease { .. }
    );
    let setup_client = matches!(record.request, ManagementRequest::SetupClient { .. });
    let scoped_mcp = matches!(
        record.request,
        ManagementRequest::ConnectMcp { .. } | ManagementRequest::DisconnectMcp { .. }
    );
    let learned_operation = matches!(record.request, ManagementRequest::ApplyLearnedRules { .. });
    let artifact_operation = matches!(record.request, ManagementRequest::PruneArtifacts { .. });
    let measurement_operation = super::measurement_settings::handles(&record.request);
    let tool_operation = super::tool_plan::intent(&record.request).is_some()
        || matches!(record.request, ManagementRequest::RemoveAllManaged { .. });
    let batch_operation = matches!(record.request, ManagementRequest::UpdateAll);
    let outcome = match record.request {
        ManagementRequest::UpdateAll => {
            super::update_all::apply(paths, &record.home, record.batch, &mut result)
                .map_err(Into::into)
        }
        ManagementRequest::ApplyLearnedRules {
            snapshot_id,
            rule_ids,
        } => super::workspace::apply(paths, &record.home, &snapshot_id, &rule_ids, &record.id)
            .map_err(Into::<KedvioError>::into),
        ManagementRequest::PruneArtifacts { days, max_mb } => {
            super::artifact_actions::apply(paths, days, max_mb, &record.fingerprints, &mut result)
                .map_err(Into::<KedvioError>::into)
        }
        request @ (ManagementRequest::SetOutputRecording { .. }
        | ManagementRequest::EnableTranscriptAccounting { .. }
        | ManagementRequest::DisableTranscriptAccounting { .. }
        | ManagementRequest::RefreshTranscriptAccounting { .. }
        | ManagementRequest::ResetMeasurements { .. }
        | ManagementRequest::PruneMeasurements { .. }) => {
            super::measurement_settings::apply(paths, &record.home, &request, &record.fingerprints)
                .map_err(Into::<KedvioError>::into)
        }
        ManagementRequest::RemoveAllManaged { clients } => {
            super::remove_all::apply(paths, &record.home, &clients, &mut result)
                .map_err(Into::<KedvioError>::into)
        }
        request @ (ManagementRequest::InstallTool { .. }
        | ManagementRequest::UpdateTool { .. }
        | ManagementRequest::RepairTool { .. }
        | ManagementRequest::RollbackTool { .. }
        | ManagementRequest::RemoveTool { .. }) => {
            super::tool_apply::apply(paths, &record.home, &request, &mut result)
                .map_err(Into::<KedvioError>::into)
        }
        ManagementRequest::InstallRelease { selection_id } => prepared
            .ok_or(Error::InvalidPlan)
            .and_then(|prepared| {
                super::release_install::commit(paths, &record.home, &selection_id, prepared)
            })
            .map_err(Into::<KedvioError>::into),
        ManagementRequest::SetupClient {
            client,
            tools,
            preset,
            client_executable,
        } => super::setup::apply(
            paths,
            &record.home,
            client,
            client_executable.as_deref(),
            &mut result,
            (&tools, preset.as_deref()),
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
    } else if outcome.is_ok() && batch_operation {
        result.status = "completed".into();
    } else if outcome.is_ok() {
        result.status = "completed".into();
        result.committed.push(
            if learned_operation {
                "selected_learned_rules"
            } else if artifact_operation {
                "reviewed_artifact_cleanup"
            } else if measurement_operation {
                "selected_measurement_control"
            } else if tool_operation {
                "selected_tool_lifecycle"
            } else if setup_client {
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
        phase: None,
        committed: vec![],
        message: None,
        tools: vec![],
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
            if after.status == "pending"
                || (after.status == "running" && after.phase.as_deref() == Some("prepare"))
            {
                after.status = "cancelled".into();
                after.message = Some("Cancelled before the next commit".into());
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

// Shared validation also reserves release operations before network work outside the state lock.
pub(super) fn validate_identity(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    record: &Record,
) -> Result<(), Error> {
    if record.schema != 1
        || record.id != id
        || home.canonicalize().map_err(|_| Error::UnsafePath)? != record.home
        || paths.root.canonicalize().map_err(|_| Error::UnsafePath)? != record.root
    {
        return Err(Error::StalePlan);
    }
    Ok(())
}

pub(super) fn validate_pending(
    paths: &KedvioPaths,
    home: &Path,
    id: &str,
    record: &Record,
) -> Result<(), Error> {
    validate_identity(paths, home, id, record)?;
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
        || (!matches!(record.request, ManagementRequest::UpdateAll)
            && plan::fingerprints_for(paths, &record.home, &record.request)? != record.fingerprints)
    {
        return Err(Error::StalePlan);
    }
    Ok(())
}
