//! Drift classification and categorization for tools, runtimes, and client configurations.

use serde::{Deserialize, Serialize};

/// Category of detected configuration or file drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriftKind {
    /// Intact and matching expectations.
    Healthy,
    /// Component, file, or symlink is missing entirely.
    Missing,
    /// Installed version does not match receipt.
    VersionMismatch,
    /// Checksum does not match expected digest.
    ChecksumMismatch,
    /// Configuration was deleted or corrupted.
    ConfigDrift,
    /// Configuration was intentionally customized by the user; repair must not touch this.
    UserModified,
    /// Advisory: something could not be confirmed to work, such as recording on a client
    /// version outside the tested list, or a tool is older than the one this Kedvio uses.
    /// Nothing to repair.
    Unverified,
}

impl std::fmt::Display for DriftKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Healthy => "healthy",
            Self::Missing => "missing",
            Self::VersionMismatch => "version_mismatch",
            Self::ChecksumMismatch => "checksum_mismatch",
            Self::ConfigDrift => "config_drift",
            Self::UserModified => "user_modified",
            Self::Unverified => "unverified",
        };
        f.write_str(s)
    }
}

/// A diagnosed drift issue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftIssue {
    /// Affected tool or runtime ID.
    pub tool_id: String,
    /// Component or client name (e.g. `current_symlink`, `claude_mcp`, `hook_script`).
    pub component: String,
    /// Categorized drift kind.
    pub kind: DriftKind,
    /// Human-readable explanation.
    pub description: String,
    /// Whether this issue can be automatically resolved by `repair`.
    pub repairable: bool,
}

impl DriftIssue {
    /// Creates a new drift issue.
    pub fn new(
        tool_id: impl Into<String>,
        component: impl Into<String>,
        kind: DriftKind,
        description: impl Into<String>,
        repairable: bool,
    ) -> Self {
        Self {
            tool_id: tool_id.into(),
            component: component.into(),
            kind,
            description: description.into(),
            repairable,
        }
    }
}
