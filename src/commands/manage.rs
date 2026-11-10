//! Terminal entry points for shared reviewed core management.

use crate::{
    cli::{ManagementAction, ManagementCommand},
    core::{error::KedvioError, paths::KedvioPaths},
    management::{
        apply,
        plan::{self, ManagementRequest},
    },
};

/// Executes an explicit reviewed operation, printing only its public result.
///
/// # Errors
/// Returns controlled core errors for invalid, stale or unsafe operations.
pub fn run(paths: &KedvioPaths, command: ManagementCommand) -> Result<bool, KedvioError> {
    let json = match &command {
        ManagementCommand::Plan { json, .. }
        | ManagementCommand::Apply { json, .. }
        | ManagementCommand::Operation { json, .. }
        | ManagementCommand::Cancel { json, .. }
        | ManagementCommand::Release { json }
        | ManagementCommand::Query { json, .. } => *json,
    };
    match execute(paths, command) {
        Ok((value, success)) => {
            println!(
                "{}",
                if json {
                    serde_json::to_string(&value)?
                } else {
                    serde_json::to_string_pretty(&value)?
                }
            );
            Ok(success)
        }
        Err(error) if json => {
            let (code, message) = match &error {
                KedvioError::Management(error) => (error.code(), error.to_string()),
                _ => (
                    "operation_unavailable",
                    "The requested core operation is unavailable".into(),
                ),
            };
            println!(
                "{}",
                serde_json::json!({"schema":1,"error":{"code":code,"message":message}})
            );
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn execute(
    paths: &KedvioPaths,
    command: ManagementCommand,
) -> Result<(serde_json::Value, bool), KedvioError> {
    let home = directories::BaseDirs::new()
        .ok_or_else(|| KedvioError::Other("could not resolve user home directory".into()))?;
    let (value, success, json) = match command {
        ManagementCommand::Query { kind, json } => {
            let request = match kind {
                crate::cli::ManagementQueryKind::Tools => {
                    crate::management::query::QueryRequest::Tools
                }
            };
            (
                serde_json::to_value(crate::management::query::run(
                    paths,
                    home.home_dir(),
                    request,
                )?)?,
                true,
                json,
            )
        }
        ManagementCommand::Release { json } => (
            serde_json::to_value(crate::management::releases::resolve(
                paths,
                home.home_dir(),
            )?)?,
            true,
            json,
        ),
        ManagementCommand::Plan {
            action,
            tool_id,
            clients,
            client,
            client_executable,
            seed,
            expected_sha256,
            selection_id,
            destination,
            workspace_roots,
            artifact_ids,
            json,
        } => {
            let tool_action = matches!(
                action,
                ManagementAction::InstallTool
                    | ManagementAction::UpdateTool
                    | ManagementAction::RepairTool
                    | ManagementAction::RollbackTool
                    | ManagementAction::RemoveTool
            );
            let bulk = matches!(action, ManagementAction::RemoveAllManaged);
            if (bulk && client.is_some())
                || ((!tool_action && tool_id.is_some())
                    || (!tool_action && !bulk && !clients.is_empty()))
                || (tool_action
                    && (client.is_some()
                        || seed.is_some()
                        || expected_sha256.is_some()
                        || selection_id.is_some()
                        || destination.is_some()
                        || !workspace_roots.is_empty()
                        || !artifact_ids.is_empty()))
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let extra = (selection_id.is_some()
                && !matches!(action, ManagementAction::InstallRelease))
                || match &action {
                    ManagementAction::InstallRelease => {
                        client.is_some()
                            || destination.is_some()
                            || seed.is_some()
                            || expected_sha256.is_some()
                            || !workspace_roots.is_empty()
                            || !artifact_ids.is_empty()
                    }
                    ManagementAction::InstallCore => {
                        client.is_some()
                            || destination.is_some()
                            || !workspace_roots.is_empty()
                            || !artifact_ids.is_empty()
                    }
                    ManagementAction::LinkTerminal => {
                        client.is_some()
                            || seed.is_some()
                            || expected_sha256.is_some()
                            || !workspace_roots.is_empty()
                            || !artifact_ids.is_empty()
                    }
                    ManagementAction::ConnectMcp => {
                        seed.is_some() || expected_sha256.is_some() || destination.is_some()
                    }
                    _ => {
                        seed.is_some()
                            || expected_sha256.is_some()
                            || destination.is_some()
                            || !workspace_roots.is_empty()
                            || !artifact_ids.is_empty()
                    }
                };
            if extra
                || (client_executable.is_some()
                    && !tool_action
                    && !matches!(action, ManagementAction::SetupClient))
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let request = match action {
                ManagementAction::RemoveAllManaged => {
                    ManagementRequest::RemoveAllManaged { clients }
                }
                ManagementAction::InstallTool => ManagementRequest::InstallTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::UpdateTool => ManagementRequest::UpdateTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::RepairTool => ManagementRequest::RepairTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::RollbackTool => ManagementRequest::RollbackTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::RemoveTool => ManagementRequest::RemoveTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::InstallRelease => ManagementRequest::InstallRelease {
                    selection_id: selection_id
                        .ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::SetupClient => ManagementRequest::SetupClient {
                    client: client.ok_or(crate::management::error::Error::InvalidPlan)?,
                    client_executable,
                },
                ManagementAction::ConnectMcp => ManagementRequest::ConnectMcp {
                    client: client.ok_or(crate::management::error::Error::InvalidPlan)?,
                    workspace_roots,
                    artifact_ids,
                },
                ManagementAction::DisconnectMcp => ManagementRequest::DisconnectMcp {
                    client: client.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::LinkTerminal => ManagementRequest::LinkTerminal {
                    destination: destination.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::InstallCore => ManagementRequest::InstallCore {
                    seed: seed.ok_or(crate::management::error::Error::InvalidPlan)?,
                    expected_sha256: expected_sha256
                        .ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::EnableOptimizer => ManagementRequest::EnableOptimizer {
                    client: client.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::DisableOptimizer => ManagementRequest::DisableOptimizer {
                    client: client.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
            };
            (
                serde_json::to_value(plan::plan(paths, home.home_dir(), request)?)?,
                true,
                json,
            )
        }
        ManagementCommand::Apply { id, json } => {
            let result = apply::apply(paths, home.home_dir(), &id)?;
            let success = result.status == "completed" || result.status == "cancelled";
            (serde_json::to_value(result)?, success, json)
        }
        ManagementCommand::Operation { id, json } => (
            serde_json::to_value(apply::operation(paths, home.home_dir(), &id)?)?,
            true,
            json,
        ),
        ManagementCommand::Cancel { id, json } => (
            serde_json::to_value(apply::cancel(paths, home.home_dir(), &id)?)?,
            true,
            json,
        ),
    };
    let _ = json;
    Ok((value, success))
}
