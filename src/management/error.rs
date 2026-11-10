//! Controlled management failures never contain configuration contents.

/// Reviewed-operation failure categories.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Official release metadata or downloads cannot currently be reached.
    #[error(
        "release_unavailable: official release could not be retrieved; retry or choose an existing CLI"
    )]
    ReleaseUnavailable,
    /// Release metadata, checksum or archive failed the bounded validation contract.
    #[error("invalid_release: official release metadata or archive could not be verified")]
    InvalidRelease,
    /// Native plugin setup requires an explicitly selected installed client CLI.
    #[error(
        "missing_prerequisite: choose the trusted installed client CLI before reviewing plugin setup"
    )]
    Prerequisite,
    /// A pending step was explicitly cancelled before its commit.
    #[error("cancelled: pending step was cancelled before commit")]
    Cancelled,
    /// Unknown, edited or invalid plan.
    #[error("invalid_plan: reviewed plan could not be validated")]
    InvalidPlan,
    /// Configuration, engine or selected root changed.
    #[error("stale_plan: state changed; review a new plan")]
    StalePlan,
    /// Plan outlived its review window.
    #[error("expired_plan: review a new plan")]
    ExpiredPlan,
    /// Another mutation owns the selected core lock.
    #[error("busy: another core operation is in progress")]
    Busy,
    /// Action is not advertised by this core.
    #[error("unsupported_action: this core does not support that action")]
    Unsupported,
    /// A link, ownership or path boundary failed.
    #[error("unsafe_path: management ownership or path could not be verified")]
    UnsafePath,
    /// Private state could not be stored or read.
    #[error("storage_unavailable: private management state could not be accessed")]
    Storage,
    /// Prior apply stopped without a verified terminal result.
    #[error("recovery_required: inspect the partial operation before applying again")]
    Recovery,
}

impl Error {
    /// Stable code for machine-readable operation failures.
    pub fn code(&self) -> &'static str {
        match self {
            Self::ReleaseUnavailable => "release_unavailable",
            Self::InvalidRelease => "invalid_release",
            Self::Prerequisite => "missing_prerequisite",
            Self::Cancelled => "cancelled",
            Self::InvalidPlan => "invalid_plan",
            Self::StalePlan => "stale_plan",
            Self::ExpiredPlan => "expired_plan",
            Self::Busy => "busy",
            Self::Unsupported => "unsupported_action",
            Self::UnsafePath => "unsafe_path",
            Self::Storage => "storage_unavailable",
            Self::Recovery => "recovery_required",
        }
    }
}
