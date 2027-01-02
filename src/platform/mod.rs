//! Platform checks and filesystem operations.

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

/// Reject managed downloads pinned to Apple silicon before changing state.
pub(crate) fn check_tool(id: &str) -> Result<(), crate::management::error::Error> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return Ok(());
    }
    let name = match id {
        "rtk" => "RTK",
        "codebase-memory" => "Codebase Memory",
        "markitdown" => "MarkItDown",
        "serena" => "Serena",
        "context7" => "Context7",
        _ => return Ok(()),
    };
    Err(crate::management::error::Error::AppleOnly(name))
}

/// Check installed tools before an update creates state or takes a lock.
pub(crate) fn check_installed_tools(
    paths: &crate::core::paths::KedvioPaths,
) -> Result<(), crate::management::error::Error> {
    for id in crate::commands::plan::SUPPORTED_TOOLS {
        if paths
            .tools
            .join(id)
            .join("current")
            .symlink_metadata()
            .is_ok()
        {
            check_tool(id)?;
        }
    }
    Ok(())
}
