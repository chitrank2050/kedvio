//! Platform-specific filesystem operations.

#[cfg(target_os = "macos")]
pub mod macos;

/// Clears the macOS quarantine xattr on a path (recursively for directories).
///
/// On non-macOS platforms this is a no-op and always succeeds.
///
/// # Errors
///
/// Returns [`crate::core::error::KedvioError::QuarantineFailed`] if the `xattr` call fails on macOS.
pub fn clear_quarantine(path: &std::path::Path) -> Result<(), crate::core::error::KedvioError> {
    #[cfg(target_os = "macos")]
    return macos::clear_quarantine(path);

    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Ok(())
    }
}
