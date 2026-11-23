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
        ManagementCommand::Plan(plan) => plan.json,
        ManagementCommand::Apply { json, .. }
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
        ManagementCommand::Query {
            kind,
            artifact_id,
            path,
            workspace,
            target,
            max_tokens,
            commit_count,
            json,
        } => {
            use crate::cli::ManagementQueryKind as Kind;
            use crate::management::query::QueryRequest as Request;
            if artifact_id.is_some() != matches!(kind, Kind::Artifact)
                || path.is_some() != matches!(kind, Kind::Outline)
                || workspace.is_some() != matches!(kind, Kind::Map | Kind::LearnPreview)
                || target.is_some() != matches!(kind, Kind::LearnPreview)
                || (max_tokens.is_some() && !matches!(kind, Kind::Map))
                || (commit_count.is_some() && !matches!(kind, Kind::LearnPreview))
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let invalid = crate::management::error::Error::InvalidPlan;
            let request = match kind {
                Kind::Tools => Request::Tools,
                Kind::MeasurementSettings => Request::MeasurementSettings,
                Kind::Storage => Request::Storage,
                Kind::Artifact => Request::Artifact {
                    id: artifact_id.ok_or(invalid)?,
                },
                Kind::Outline => Request::Outline {
                    path: path.ok_or(invalid)?,
                },
                Kind::Map => Request::Map {
                    workspace: workspace.ok_or(invalid)?,
                    max_tokens: max_tokens.unwrap_or(500),
                },
                Kind::LearnPreview => Request::LearnPreview {
                    workspace: workspace.ok_or(invalid)?,
                    target: target.ok_or(crate::management::error::Error::InvalidPlan)?,
                    commit_count: commit_count.unwrap_or(50),
                },
                Kind::Benchmark => Request::Benchmark,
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
        ManagementCommand::Plan(arguments) => {
            let crate::cli::ManagementPlanArgs {
                action,
                snapshot_id,
                rule_ids,
                enabled,
                source_root,
                history,
                target,
                include_rtk,
                before,
                days,
                max_mb,
                tool_id,
                tools,
                preset,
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
            } = *arguments;
            if (!tools.is_empty() || preset.is_some())
                && !matches!(action, ManagementAction::SetupClient)
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let learned = matches!(action, ManagementAction::ApplyLearnedRules);
            if snapshot_id.is_some() != learned
                || (!rule_ids.is_empty() && !learned)
                || (learned && rule_ids.is_empty())
                || (learned && client.is_some())
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let prune_artifacts = matches!(action, ManagementAction::PruneArtifacts);
            if days.is_some() != prune_artifacts
                || max_mb.is_some() != prune_artifacts
                || (prune_artifacts && client.is_some())
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let transcript_action = matches!(
                action,
                ManagementAction::EnableTranscriptAccounting
                    | ManagementAction::DisableTranscriptAccounting
                    | ManagementAction::RefreshTranscriptAccounting
            );
            let source_action = matches!(
                action,
                ManagementAction::EnableTranscriptAccounting
                    | ManagementAction::RefreshTranscriptAccounting
            );
            let measurement_action = transcript_action
                || matches!(
                    action,
                    ManagementAction::ResetMeasurements
                        | ManagementAction::PruneMeasurements
                        | ManagementAction::SetOutputRecording
                );
            if (source_root.is_some() != source_action)
                || (history.is_some()
                    != matches!(action, ManagementAction::EnableTranscriptAccounting))
                || (target.is_some() != matches!(action, ManagementAction::ResetMeasurements))
                || (before.is_some() != matches!(action, ManagementAction::PruneMeasurements))
                || (include_rtk && !matches!(action, ManagementAction::ResetMeasurements))
                || (measurement_action && !transcript_action && client.is_some())
                || (transcript_action
                    && !matches!(
                        client,
                        Some(
                            crate::management::plan::ManagedClient::Codex
                                | crate::management::plan::ManagedClient::Claude
                        )
                    ))
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let tool_action = matches!(
                action,
                ManagementAction::InstallTool
                    | ManagementAction::UpdateTool
                    | ManagementAction::RepairTool
                    | ManagementAction::RollbackTool
                    | ManagementAction::RemoveTool
            );
            if enabled.is_some() != matches!(action, ManagementAction::SetOutputRecording)
                || (matches!(action, ManagementAction::SetOutputRecording) && client.is_some())
            {
                return Err(crate::management::error::Error::InvalidPlan.into());
            }
            let bulk = matches!(action, ManagementAction::RemoveAllManaged);
            if ((bulk || matches!(action, ManagementAction::UpdateAll)) && client.is_some())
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
            let provider = || match client {
                Some(crate::management::plan::ManagedClient::Claude) => {
                    Ok(crate::metrics::transcripts::Client::Claude)
                }
                Some(crate::management::plan::ManagedClient::Codex) => {
                    Ok(crate::metrics::transcripts::Client::Codex)
                }
                _ => Err(crate::management::error::Error::InvalidPlan),
            };
            let request = match action {
                ManagementAction::ApplyLearnedRules => ManagementRequest::ApplyLearnedRules {
                    snapshot_id: snapshot_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    rule_ids,
                },
                ManagementAction::PruneArtifacts => ManagementRequest::PruneArtifacts {
                    days: days.ok_or(crate::management::error::Error::InvalidPlan)?,
                    max_mb: max_mb.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::EnableTranscriptAccounting => {
                    ManagementRequest::EnableTranscriptAccounting {
                        client: provider()?,
                        source_root: source_root
                            .ok_or(crate::management::error::Error::InvalidPlan)?,
                        history: history.ok_or(crate::management::error::Error::InvalidPlan)?,
                    }
                }
                ManagementAction::DisableTranscriptAccounting => {
                    ManagementRequest::DisableTranscriptAccounting {
                        client: provider()?,
                    }
                }
                ManagementAction::RefreshTranscriptAccounting => {
                    ManagementRequest::RefreshTranscriptAccounting {
                        client: provider()?,
                        source_root: source_root
                            .ok_or(crate::management::error::Error::InvalidPlan)?,
                    }
                }
                ManagementAction::ResetMeasurements => ManagementRequest::ResetMeasurements {
                    target: target.ok_or(crate::management::error::Error::InvalidPlan)?,
                    include_rtk,
                },
                ManagementAction::PruneMeasurements => ManagementRequest::PruneMeasurements {
                    before: before.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::SetOutputRecording => ManagementRequest::SetOutputRecording {
                    enabled: enabled.ok_or(crate::management::error::Error::InvalidPlan)?,
                },
                ManagementAction::RemoveAllManaged => {
                    ManagementRequest::RemoveAllManaged { clients }
                }
                ManagementAction::InstallTool => ManagementRequest::InstallTool {
                    tool_id: tool_id.ok_or(crate::management::error::Error::InvalidPlan)?,
                    clients,
                    client_executable,
                },
                ManagementAction::UpdateAll => ManagementRequest::UpdateAll,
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
                    tools,
                    preset,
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
