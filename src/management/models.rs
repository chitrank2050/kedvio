//! Versioned content-free management reports.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Inspected configuration state, independent of execution or collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigurationStatus {
    /// No managed registration was found.
    NotConfigured,
    /// Expected managed configuration was verified.
    Configured,
    /// Managed evidence and actual configuration differ.
    Drifted,
    /// Safe inspection was not possible.
    Unavailable,
}

/// One client mechanism; its presence never proves execution.
#[derive(Debug, Serialize, Deserialize)]
pub struct Integration {
    /// Stable client identifier.
    pub client: String,
    /// Mechanism identifier, not an interchangeable optimization promise.
    pub mechanism: String,
    /// Verified configuration state.
    pub status: ConfigurationStatus,
    /// Shared optimizer enablement marker, independent of registration validity.
    pub enabled: Option<bool>,
    /// Actual registration still matches its receipt and can be explicitly rebound.
    #[serde(default)]
    pub reconfigurable: bool,
    /// Controlled explanation without configuration contents.
    pub reason: String,
    /// Qualified activity evidence, unavailable until an attributed source exists.
    pub activity: Option<String>,
    /// Reviewed management actions supported by this exact core.
    pub supported_actions: Vec<String>,
}

/// Collection choices remain independent of integration state.
#[derive(Debug, Serialize, Deserialize)]
pub struct Consent {
    /// Ordinary recording consent status.
    pub ordinary: String,
    /// Claude transcript collection status.
    pub claude: String,
    /// Codex transcript collection status.
    pub codex: String,
}

/// Machine contract and selected core identity.
#[derive(Debug, Serialize, Deserialize)]
pub struct Inspection {
    /// Inspection schema version.
    pub schema: u32,
    /// Compiled core version; capabilities are checked independently.
    pub core_version: String,
    /// Exact running executable.
    pub executable: PathBuf,
    /// Explicit selected state root.
    pub root: PathBuf,
    /// Reviewed management schema, absent until available.
    pub management_schema: Option<u32>,
    /// Globally available reviewed action tags; per-client controls remain separately scoped.
    #[serde(default)]
    pub management_actions: Vec<String>,
    /// Bounded authenticated operation history; null when safe inspection is unavailable.
    #[cfg(unix)]
    pub operations: Option<Vec<super::apply::OperationResult>>,
    /// Existing observed-cache report schema.
    pub cache_schema: u32,
    /// Separate client mechanisms.
    pub integrations: Vec<Integration>,
    /// Independently inspected collection choices.
    pub consent: Consent,
}
