//! Rollback command: reverts a tool's active `current` symlink to a retained previous version.

use std::fs;
use std::path::Path;

use tracing::info;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::receipt::Receipt;

/// Atomically swaps a symlink to target `dest`.
fn atomic_symlink_swap(dest: &Path, link_path: &Path) -> Result<(), KedvioError> {
    #[cfg(unix)]
    {
        let parent = link_path
            .parent()
            .ok_or_else(|| KedvioError::Other("Symlink has no parent directory".into()))?;
        fs::create_dir_all(parent)?;

        let temp_link = parent.join(format!(".tmp_symlink_{}", std::process::id()));
        if temp_link.exists()
            || temp_link
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false)
        {
            let _ = fs::remove_file(&temp_link);
        }

        std::os::unix::fs::symlink(dest, &temp_link)?;
        fs::rename(&temp_link, link_path)?;
    }

    #[cfg(not(unix))]
    {
        if link_path.exists() {
            fs::remove_file(link_path)?;
        }
        let _ = dest;
    }

    Ok(())
}

/// Sort key that orders versions numerically, so `0.1.10` follows `0.1.2`.
///
/// Names that are not semantic versions come first, in text order.
pub(crate) fn version_order(version: &str) -> (Option<semver::Version>, String) {
    (semver::Version::parse(version).ok(), version.to_string())
}

/// Discovers all installed version directories for a given tool, oldest first.
///
/// # Errors
///
/// Returns [`KedvioError`] if the versions directory cannot be read.
pub fn list_versions(paths: &KedvioPaths, tool: &str) -> Result<Vec<String>, KedvioError> {
    let versions_dir = paths.tools.join(tool).join("versions");
    if !versions_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut versions = Vec::new();
    for entry in fs::read_dir(&versions_dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            if let Some(name) = entry.file_name().to_str() {
                versions.push(name.to_string());
            }
        }
    }

    versions.sort_by_cached_key(|version| version_order(version));
    Ok(versions)
}

/// Returns the currently active version string for a given tool from its `current` symlink.
///
/// # Errors
///
/// Returns [`KedvioError`] on I/O failure other than `NotFound`.
pub fn current_version(paths: &KedvioPaths, tool: &str) -> Result<Option<String>, KedvioError> {
    let current_link = paths.tools.join(tool).join("current");
    match fs::read_link(&current_link) {
        Ok(target) => {
            let version = target
                .file_name()
                .and_then(|f| f.to_str())
                .map(ToString::to_string);
            Ok(version)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(KedvioError::Io(e)),
    }
}

/// Returns the receipt of the installed `tool`, even when it predates the catalogue's `pinned`
/// version because Kedvio itself was upgraded first.
///
/// The pinned version's receipt wins, then the active version's, then the newest retained one.
pub fn installed_receipt(paths: &KedvioPaths, tool: &str, pinned: &str) -> Option<Receipt> {
    let load = |version: &str| {
        Receipt::load(&paths.receipts, tool, version)
            .ok()
            .filter(|receipt| receipt.tool == tool && receipt.version == version)
    };
    load(pinned)
        .or_else(|| load(&current_version(paths, tool).ok()??))
        .or_else(|| {
            let versions = list_versions(paths, tool).ok()?;
            versions.iter().rev().find_map(|version| load(version))
        })
}

/// Whether an update to `pinned` switched `current` but failed before recording its receipt.
pub fn update_unfinished(paths: &KedvioPaths, tool: &str, pinned: &str) -> bool {
    let active = current_version(paths, tool).ok().flatten();
    active.as_deref() == Some(pinned)
        && installed_receipt(paths, tool, pinned).is_some_and(|receipt| receipt.version != pinned)
}

/// Whether `version` of `tool` has its folder but not the program that agents start, for example
/// after an interrupted npm install. Checked for Context7, the only tool npm installs in place.
pub fn program_missing(paths: &KedvioPaths, tool: &str, version: &str) -> bool {
    let folder = paths.tools.join(tool).join("versions").join(version);
    tool == "context7"
        && folder.exists()
        && !folder
            .join(crate::integrations::context7::CONTEXT7_ENTRYPOINT_REL)
            .is_file()
}

/// Swaps the `current` symlink of `tool` back to the previously retained version.
///
/// # Errors
///
/// Returns [`KedvioError`] if no previous version is available or symlink creation fails.
pub fn rollback_tool(paths: &KedvioPaths, tool: &str) -> Result<String, KedvioError> {
    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;
    let mut versions = list_versions(paths, tool)?;
    if versions.len() < 2 {
        return Err(KedvioError::Other(format!(
            "Cannot roll back tool '{tool}': no previous version directory found (found {} version)",
            versions.len()
        )));
    }

    let active = current_version(paths, tool)?;
    let target_version = match active {
        Some(ref curr) => {
            // Find a version that is NOT the currently active one.
            let others: Vec<_> = versions.iter().filter(|v| *v != curr).collect();
            if others.is_empty() {
                return Err(KedvioError::Other(format!(
                    "No alternative version available to roll back for tool '{tool}'"
                )));
            }
            // Pick the latest alternate version
            (*others.last().unwrap_or(&&versions[0])).to_string()
        }
        None => {
            // No current symlink; take the latest version
            versions.pop().ok_or_else(|| {
                KedvioError::Other(format!("No installed versions found for '{tool}'"))
            })?
        }
    };

    let target_dir = paths
        .tools
        .join(tool)
        .join("versions")
        .join(&target_version);
    let current_link = paths.tools.join(tool).join("current");

    atomic_symlink_swap(&target_dir, &current_link)?;

    info!(
        tool,
        from = ?active,
        to = %target_version,
        "Rolled back tool to previous version"
    );

    Ok(target_version)
}

/// Executes the `kedvio rollback` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if rollback fails or tool cannot be resolved.
pub fn run(paths: &KedvioPaths, tool: Option<&str>) -> Result<(), KedvioError> {
    let tool_name = match tool {
        Some(t) => t.to_string(),
        None => {
            let tools_dir = &paths.tools;
            if !tools_dir.is_dir() {
                return Err(KedvioError::Other("No tools directory found".into()));
            }

            let mut candidates = Vec::new();
            for entry in fs::read_dir(tools_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if list_versions(paths, &name).unwrap_or_default().len() >= 2 {
                        candidates.push(name);
                    }
                }
            }

            if candidates.is_empty() {
                return Err(KedvioError::Other(
                    "No tools with multiple retained versions found for rollback".into(),
                ));
            }

            if candidates.len() > 1 {
                candidates.sort();
                return Err(KedvioError::Other(format!(
                    "More than one tool can go back a version: {}. Nothing was changed; name one, as in `kedvio rollback {}`",
                    candidates.join(", "),
                    candidates[0]
                )));
            }
            candidates.remove(0)
        }
    };

    let previous = current_version(paths, &tool_name)?;
    let restored = rollback_tool(paths, &tool_name)?;

    match previous {
        Some(prev) => {
            println!("✓ Rolled back {tool_name} from v{prev} to v{restored}");
        }
        None => {
            println!("✓ Restored {tool_name} to v{restored}");
        }
    }

    Ok(())
}
