//! Controlled management failures never contain configuration contents.

/// Reviewed-operation failure categories.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Setup requires an explicit valid catalogue selection.
    #[error(
        "tool_selection_required: select valid compatible tools with --tools <id,...> or --preset recommended"
    )]
    ToolSelection,
    /// Explicit task input or result exceeded its bounded native contract.
    #[error("result_too_large: selected task exceeds the bounded native input or result limit")]
    ResultTooLarge,
    /// A reviewed plan this large could be written but never read back to apply it.
    #[error(
        "plan_too_large: too many items to review in one plan; for saved outputs, run `kedvio artifacts prune`"
    )]
    PlanTooLarge,
    /// Artifact selection is absent, ambiguous or invalid.
    #[error("invalid_artifact: select one existing artifact by exact ID or unambiguous prefix")]
    InvalidArtifact,
    /// Native artifact results are deliberately bounded.
    #[error("artifact_too_large: artifact exceeds the one MiB native preview limit")]
    ArtifactTooLarge,

    /// Official release metadata or downloads cannot currently be reached.
    #[error(
        "release_unavailable: official release could not be retrieved; retry or choose an existing CLI"
    )]
    ReleaseUnavailable,
    /// Release metadata, checksum or archive failed the bounded validation contract.
    #[error("invalid_release: official release metadata or archive could not be verified")]
    InvalidRelease,
    /// The published release is older than the running core.
    #[error("older_release: the published release is older than this Kedvio, so it was not used")]
    OlderRelease,
    /// Native plugin setup requires an explicitly selected installed client CLI.
    #[error(
        "missing_prerequisite: choose the trusted installed client CLI before reviewing plugin setup"
    )]
    Prerequisite,
    /// No eligible install receipt establishes ownership for the selected tool/client.
    #[error(
        "tool_not_owned: no eligible owned installation or registration; inspect tool details before changing it"
    )]
    ToolOwnership,
    /// A retained owned version is required for rollback.
    #[error("rollback_unavailable: no receipt-backed previous version is available")]
    NoRetainedVersion,
    /// A global version change affects other recorded clients.
    #[error(
        "shared_installation: select every recorded client before changing the shared active tool version"
    )]
    SharedTool,
    /// Repair and install must not silently upgrade an existing active version.
    #[error("catalog_mismatch: use Update to review the embedded catalog version first")]
    CatalogMismatch,
    /// No upgrade exists relative to the embedded catalog.
    #[error(
        "already_current: the active tool is already at the catalogue's version or a newer one"
    )]
    AlreadyCurrent,
    /// Native plugin commands require their own executable-bound review before bulk removal.
    #[error(
        "native_plugin_review_required: remove native plugins individually with their selected client executable before reviewing bulk removal"
    )]
    NativeRemovalFirst,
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
    /// The pinned download requires Apple silicon.
    #[error("{0} can only be set up on Macs with Apple silicon.")]
    AppleOnly(&'static str),
    /// This host cannot replace the running CLI through managed updates.
    #[error("To update Kedvio, run the install command again.")]
    Reinstall,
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
            Self::ToolSelection => "tool_selection_required",
            Self::ResultTooLarge => "result_too_large",
            Self::PlanTooLarge => "plan_too_large",
            Self::InvalidArtifact => "invalid_artifact",
            Self::ArtifactTooLarge => "artifact_too_large",
            Self::ReleaseUnavailable => "release_unavailable",
            Self::InvalidRelease => "invalid_release",
            Self::OlderRelease => "older_release",
            Self::Prerequisite => "missing_prerequisite",
            Self::ToolOwnership => "tool_not_owned",
            Self::NoRetainedVersion => "rollback_unavailable",
            Self::SharedTool => "shared_installation",
            Self::CatalogMismatch => "catalog_mismatch",
            Self::AlreadyCurrent => "already_current",
            Self::NativeRemovalFirst => "native_plugin_review_required",
            Self::Cancelled => "cancelled",
            Self::InvalidPlan => "invalid_plan",
            Self::StalePlan => "stale_plan",
            Self::ExpiredPlan => "expired_plan",
            Self::Busy => "busy",
            Self::Unsupported | Self::AppleOnly(_) | Self::Reinstall => "unsupported_action",
            Self::UnsafePath => "unsafe_path",
            Self::Storage => "storage_unavailable",
            Self::Recovery => "recovery_required",
        }
    }
}
