//! Error classification and actionable diagnostic suggestions.

use std::fmt;
use std::io::ErrorKind;

use serde::{Deserialize, Serialize};

use crate::core::error::KedvioError;

/// High-level classification of errors encountered during Kedvio operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorClass {
    /// Network connection or HTTP transfer failure.
    Network,
    /// Insufficient filesystem or operating system permissions.
    Permission,
    /// No remaining storage space on the target device.
    DiskFull,
    /// A configuration or profile file contains non-UTF-8 characters.
    NonUtf8,
    /// Tool or receipt version mismatch or checksum collision.
    VersionConflict,
    /// macOS quarantine gatekeeper attribute could not be cleared.
    Quarantine,
    /// An expected AI coding client executable was not found.
    ClientMissing,
    /// Unclassified or generic error.
    Unknown,
}

impl fmt::Display for ErrorClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Network => "Network Error",
            Self::Permission => "Permission Denied",
            Self::DiskFull => "Disk Space Exhausted",
            Self::NonUtf8 => "Non-UTF-8 Encoding",
            Self::VersionConflict => "Version Conflict",
            Self::Quarantine => "macOS Quarantine Error",
            Self::ClientMissing => "Client Executable Missing",
            Self::Unknown => "Operational Error",
        };
        write!(f, "{name}")
    }
}

/// A user-facing diagnostic message containing a human-readable explanation and an actionable suggestion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticMessage {
    /// The high-level error classification.
    pub class: ErrorClass,
    /// User-friendly explanation of what occurred.
    pub user_message: String,
    /// Concrete, actionable suggestion for resolving the issue.
    pub suggestion: String,
}

impl fmt::Display for DiagnosticMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Error: {}\nSuggestion: {}",
            self.user_message, self.suggestion
        )
    }
}

/// Analyzes a [`KedvioError`] and produces a structured [`DiagnosticMessage`].
pub fn classify_error(err: &KedvioError) -> DiagnosticMessage {
    match err {
        #[cfg(unix)]
        KedvioError::Management(error) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: error.to_string(),
            suggestion: "Inspect current configuration and review a new plan; do not replay an unverified partial operation.".into(),
        },
        #[cfg(unix)]
        KedvioError::Transcript(error) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: error.to_string(),
            suggestion: "Check transcript consent and source availability; explicitly reset only if discarding transcript-derived state is intended.".to_string(),
        },
        KedvioError::Network(req_err) => DiagnosticMessage {
            class: ErrorClass::Network,
            user_message: format!("Network transfer failed: {req_err}"),
            suggestion: "Check your internet connection. Kedvio needs network access during install and updates.".to_string(),
        },
        KedvioError::PermissionDenied { path } => DiagnosticMessage {
            class: ErrorClass::Permission,
            user_message: format!("Cannot access or write to path: {}", path.display()),
            suggestion: format!("Check file permissions or ownership for '{}'.", path.display()),
        },
        KedvioError::DiskFull => DiagnosticMessage {
            class: ErrorClass::DiskFull,
            user_message: "Not enough disk space for this operation.".to_string(),
            suggestion: "Free up disk space before proceeding.".to_string(),
        },
        KedvioError::NonUtf8 { path } => DiagnosticMessage {
            class: ErrorClass::NonUtf8,
            user_message: format!("Skipped {}: file contains non-UTF-8 characters.", path.display()),
            suggestion: format!(
                "Fix the file encoding of '{}' to UTF-8 to enable integration.",
                path.display()
            ),
        },
        KedvioError::QuarantineFailed { path } => DiagnosticMessage {
            class: ErrorClass::Quarantine,
            user_message: format!("macOS quarantine attribute could not be cleared for {}", path.display()),
            suggestion: format!("Try running: xattr -d com.apple.quarantine '{}'", path.display()),
        },
        KedvioError::ChecksumMismatch { expected, actual } => DiagnosticMessage {
            class: ErrorClass::VersionConflict,
            user_message: format!("Checksum mismatch: expected {expected}, got {actual}."),
            suggestion: "The download may be corrupted and was not installed. Run the command again to download it afresh.".to_string(),
        },
        KedvioError::ConfigRace { client } => DiagnosticMessage {
            class: ErrorClass::VersionConflict,
            user_message: format!("{client} configuration was modified concurrently."),
            suggestion: "Retry the command once the other process completes.".to_string(),
        },
        KedvioError::SmokeTestFailed { tool, detail } => DiagnosticMessage {
            class: ErrorClass::VersionConflict,
            user_message: format!("Smoke test failed for {tool}: {detail}"),
            suggestion: format!("Verify system dependencies for {tool} or run `kedvio doctor` for diagnostics."),
        },
        KedvioError::Io(io_err) => match io_err.kind() {
            ErrorKind::PermissionDenied => DiagnosticMessage {
                class: ErrorClass::Permission,
                user_message: format!("Permission denied: {io_err}"),
                suggestion: "Check file permissions or try running with appropriate user privileges.".to_string(),
            },
            _ => {
                let msg = io_err.to_string();
                let lower = msg.to_lowercase();
                if lower.contains("space") || lower.contains("storage") || lower.contains("full") {
                    DiagnosticMessage {
                        class: ErrorClass::DiskFull,
                        user_message: format!("Disk storage failure: {msg}"),
                        suggestion: "Free up disk space on the target volume.".to_string(),
                    }
                } else if lower.contains("permission") || lower.contains("access denied") {
                    DiagnosticMessage {
                        class: ErrorClass::Permission,
                        user_message: format!("Permission denied: {msg}"),
                        suggestion: "Check file permissions or ownership.".to_string(),
                    }
                } else {
                    DiagnosticMessage {
                        class: ErrorClass::Unknown,
                        user_message: format!("Filesystem I/O error: {msg}"),
                        suggestion: "Inspect the path and verify disk and filesystem availability.".to_string(),
                    }
                }
            }
        },
        KedvioError::Other(msg) => {
            let lower = msg.to_lowercase();
            let user_message = msg.clone();
            if lower.contains("client") && (lower.contains("missing") || lower.contains("not found") || lower.contains("unknown client")) {
                DiagnosticMessage {
                    class: ErrorClass::ClientMissing,
                    user_message,
                    suggestion: "Verify that the AI coding client is installed and accessible in your PATH.".to_string(),
                }
            } else if lower.contains("network") || lower.contains("timeout") || lower.contains("dns") || lower.contains("connection") {
                DiagnosticMessage {
                    class: ErrorClass::Network,
                    user_message,
                    suggestion: "Check your internet connection and network settings.".to_string(),
                }
            } else if lower.contains("permission") {
                DiagnosticMessage {
                    class: ErrorClass::Permission,
                    user_message,
                    suggestion: "Verify user permissions on the affected directory or file.".to_string(),
                }
            } else if lower.contains("quarantine") {
                DiagnosticMessage {
                    class: ErrorClass::Quarantine,
                    user_message,
                    suggestion: "Use `xattr -d com.apple.quarantine <path>` to remove Gatekeeper quarantine.".to_string(),
                }
            } else {
                DiagnosticMessage {
                    class: ErrorClass::Unknown,
                    user_message,
                    suggestion: "Run `kedvio doctor` to diagnose environment configuration.".to_string(),
                }
            }
        }
        KedvioError::Json(json_err) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!("JSON parsing or serialization failure: {json_err}"),
            suggestion: "Check for syntax errors in your configuration or state files.".to_string(),
        },
        KedvioError::InvalidConfig(detail) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!("Invalid client configuration: {detail}"),
            suggestion: "Review the client config file for malformed JSON or TOML fields.".to_string(),
        },
        KedvioError::UnsupportedOperation { client, operation } => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!("{client} does not support {operation}."),
            suggestion: format!(
                "Use client-supported features or configure an alternative client for {operation}."
            ),
        },
        KedvioError::ArchiveUnsafe(detail) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!("Archive security violation: {detail}."),
            suggestion: "The download archive may be corrupted or unsafe and was not installed. Run the command again to download it afresh.".to_string(),
        },
        KedvioError::RuntimeSetup(detail) => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!("Runtime setup failed: {detail}."),
            suggestion: "Verify system dependencies and PATH configuration, or run `kedvio doctor`.".to_string(),
        },
        KedvioError::TokenBudgetExceeded { budget, estimated } => DiagnosticMessage {
            class: ErrorClass::Unknown,
            user_message: format!(
                "Token budget exceeded: estimated {estimated} tokens exceeds maximum limit of {budget}."
            ),
            suggestion: "Increase --max-tokens, add ignore rules in .kedvioignore, or exclude large directories.".to_string(),
        },
    }
}
