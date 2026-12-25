//! Platform-specific filesystem operations.

#[cfg(target_os = "macos")]
pub mod macos;

/// Clears the macOS quarantine xattr on a path (recursively for directories).
///
/// On non-macOS platforms this is a no-op and always succeeds.
/// Failures are logged and never returned.
pub fn clear_quarantine(path: &std::path::Path) -> Result<(), crate::core::error::KedvioError> {
    #[cfg(target_os = "macos")]
    return macos::clear_quarantine(path);

    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Ok(())
    }
}
