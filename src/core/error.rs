//! Kedvio error types.

use std::path::PathBuf;

/// Errors returned by kedvio operations.
#[derive(thiserror::Error, Debug)]
pub enum KedvioError {
    /// Reviewed management failed without exposing configuration contents.
    #[cfg(unix)]
    #[error("{0}")]
    Management(#[from] crate::management::error::Error),
    /// Separately opted-in transcript ingestion failed without exposing source content.
    #[cfg(unix)]
    #[error("{0}")]
    Transcript(#[from] crate::metrics::transcripts::Error),
    /// Network operation failed.
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    /// Filesystem operation failed.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON parse/serialization failed.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Downloaded artifact failed checksum verification.
    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch {
        /// Expected checksum.
        expected: String,
        /// Actual checksum.
        actual: String,
    },
    /// Post-install smoke test failed.
    #[error("Smoke test failed for {tool}: {detail}")]
    SmokeTestFailed {
        /// Tool identifier.
        tool: String,
        /// Failure detail.
        detail: String,
    },
    /// Client config changed while kedvio was writing it.
    #[error("Client config race: {client} config was modified during write")]
    ConfigRace {
        /// Client identifier.
        client: String,
    },
    /// A stored config value could not be parsed as an MCP entry.
    #[error("Invalid client config value: {0}")]
    InvalidConfig(String),
    /// Operation requires a permission the user has not granted.
    #[error("Permission denied: {path}")]
    PermissionDenied {
        /// Path that could not be accessed.
        path: PathBuf,
    },
    /// No disk space remaining for the operation.
    #[error("Disk full")]
    DiskFull,
    /// A file was expected to be valid UTF-8 but is not.
    #[error("Non-UTF-8 file: {path}")]
    NonUtf8 {
        /// Path of the offending file.
        path: PathBuf,
    },
    /// Failed to clear macOS quarantine attribute.
    #[error("Quarantine removal failed: {path}")]
    QuarantineFailed {
        /// Path that could not be dequarantined.
        path: PathBuf,
    },
    /// Client does not support the requested operation.
    #[error("{client} does not support {operation}")]
    UnsupportedOperation {
        /// Client identifier or display name.
        client: String,
        /// Unsupported operation name.
        operation: String,
    },
    /// An archive contained unsafe paths or invalid entries.
    #[error("Archive security violation: {0}")]
    ArchiveUnsafe(String),
    /// Runtime setup, pipe, or process initialization failure.
    #[error("Runtime setup failure: {0}")]
    RuntimeSetup(String),
    /// Token budget constraint was exceeded.
    #[error(
        "Token budget exceeded: estimated {estimated} tokens exceeds maximum limit of {budget}"
    )]
    TokenBudgetExceeded {
        /// Maximum allowed token budget.
        budget: usize,
        /// Estimated token count of the document.
        estimated: usize,
    },
    /// Uncategorized error with a human-readable message.
    #[error("{0}")]
    Other(String),
}

impl KedvioError {
    /// Classifies this error into an [`ErrorClass`](crate::core::diagnostics::ErrorClass) and pairs it with an actionable suggestion.
    pub fn diagnose(&self) -> crate::core::diagnostics::DiagnosticMessage {
        crate::core::diagnostics::classify_error(self)
    }
}
