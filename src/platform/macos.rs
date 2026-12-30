//! macOS-specific operations: clearing the App Gatekeeper quarantine attribute.

use std::path::Path;
use std::process::{Command, Stdio};

/// Removes the `com.apple.quarantine` extended attribute from `path`.
/// For directories, recurses into children with `-r`.
///
/// Best-effort: failures log a warning and return `Ok(())` so the download
/// pipeline is never aborted by non-critical attribute removal.
pub fn clear_quarantine(path: &Path) -> Result<(), crate::core::error::KedvioError> {
    let args: Vec<&str> = if path.is_dir() {
        vec!["-dr", "com.apple.quarantine"]
    } else {
        vec!["-d", "com.apple.quarantine"]
    };

    match Command::new("xattr")
        .args(&args)
        .arg(path)
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => Ok(()),
        // Files that never had the attribute fail too.
        Ok(_) => {
            tracing::debug!("quarantine clear failed for {}", path.display());
            Ok(())
        }
        Err(e) => {
            tracing::warn!("xattr not available or failed to launch: {e}");
            Ok(())
        }
    }
}
