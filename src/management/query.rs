//! Bounded passive reports for native clients, separate from reviewed mutations.

use crate::core::{error::KedvioError, paths::KedvioPaths};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Explicit report/task requests never install tools or enable collection.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryRequest {
    /// Lexical outline of an explicit file.
    Outline {
        /// Explicit absolute source file.
        path: PathBuf,
    },
    /// Conservative module import map of an explicit workspace.
    Map {
        /// Explicit absolute source workspace.
        workspace: PathBuf,
        /// Positive estimated digest-token budget.
        max_tokens: usize,
    },
    /// Generated rules and an authenticated snapshot; no instruction write.
    LearnPreview {
        /// Explicit absolute source workspace.
        workspace: PathBuf,
        /// Markdown instruction file within the selected workspace.
        target: PathBuf,
        /// Number of recent subjects, at most 200.
        commit_count: usize,
    },
    /// Offline synthetic performance report.
    Benchmark,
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

/// Produces bounded task results and passive reports for an explicit request.
/// Passive reports never create state; learned-rule preview retains an authenticated
/// generated snapshot, and benchmark uses isolated synthetic temporary state.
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
        QueryRequest::Outline { path } => (
            "outline",
            serde_json::to_value(super::workspace::outline(&path)?)?,
        ),
        QueryRequest::Map {
            workspace,
            max_tokens,
        } => (
            "map",
            serde_json::to_value(super::workspace::map(&workspace, max_tokens)?)?,
        ),
        QueryRequest::LearnPreview {
            workspace,
            target,
            commit_count,
        } => (
            "learn-preview",
            super::workspace::learn_preview(paths, home, &workspace, &target, commit_count)?,
        ),
        QueryRequest::Benchmark => ("benchmark", crate::commands::benchmark::structured()?),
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
