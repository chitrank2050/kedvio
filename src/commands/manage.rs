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
        | ManagementCommand::Cancel { json, .. } => *json,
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
        ManagementCommand::Plan {
            action,
            client,
            json,
        } => {
            let request = match action {
                ManagementAction::EnableOptimizer => ManagementRequest::EnableOptimizer { client },
                ManagementAction::DisableOptimizer => {
                    ManagementRequest::DisableOptimizer { client }
                }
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
