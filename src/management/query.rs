//! Bounded passive reports for native clients, separate from reviewed mutations.

use crate::core::{error::KedvioError, paths::KedvioPaths};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Read-only requests never install tools, execute clients or enable collection.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryRequest {
    /// Explicit bounded artifact content.
    Artifact {
        /// Exact content ID or unambiguous supported prefix.
        id: String,
    },
    /// Independent consent and aggregate coverage, without source reads.
    MeasurementSettings,
    /// Bounded artifact counts and bytes, without contents.
    Storage,
    /// Embedded catalog, local installation evidence and client registrations.
    Tools,
}

/// Versioned response binds results to the explicitly selected core and state.
#[derive(Debug, Serialize)]
pub struct QueryEnvelope {
    /// Contract version.
    pub schema: u32,
    /// Requested report discriminator.
    pub kind: String,
    /// Selected state root.
    pub root: PathBuf,
    /// Executable that produced the report.
    pub executable: PathBuf,
    /// Typed report serialized at this process boundary.
    pub data: serde_json::Value,
}

/// Produces a bounded report without creating state or probing client commands.
///
/// # Errors
/// Rejects invalid state, catalog errors and responses larger than two MiB.
pub fn run(
    paths: &KedvioPaths,
    home: &Path,
    request: QueryRequest,
) -> Result<QueryEnvelope, KedvioError> {
    super::bootstrap::validate_root(&paths.root)?;
    let (kind, data) = match request {
        QueryRequest::Artifact { id } => {
            ("artifact", super::artifact_actions::artifact(paths, &id)?)
        }
        QueryRequest::MeasurementSettings => (
            "measurement-settings",
            super::measurement_settings::snapshot(paths, home)?,
        ),
        QueryRequest::Storage => ("storage", super::measurement_settings::storage(paths)?),
        QueryRequest::Tools => (
            "tools",
            serde_json::to_value(super::tools::snapshot(paths, home)?)?,
        ),
    };
    let report = QueryEnvelope {
        schema: 1,
        kind: kind.into(),
        root: paths.root.clone(),
        executable: std::env::current_exe()?,
        data,
    };
    if serde_json::to_vec(&report)?.len() > 2 * 1024 * 1024 {
        return Err(super::error::Error::Storage.into());
    }
    Ok(report)
}
